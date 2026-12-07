use sea_query::{Expr, Iden, Query, SqliteQueryBuilder};
use sea_query_binder::SqlxBinder;
use sqlx::{sqlite::SqliteRow, FromRow, Row, SqliteConnection, SqlitePool};

use crate::domain::{user::User, user_id::UserId, username::Username};

#[derive(Iden)]
enum Users {
    Table,
    Id,
    Username,
}

#[derive(Iden)]
enum Sessions {
    Table,
    TokenHash,
    UserId,
    ExpiresAt,
}

impl FromRow<'_, SqliteRow> for User {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        let bytes: Vec<u8> = row.try_get("id")?;
        let bytes = bytes.try_into().map_err(|_| sqlx::Error::ColumnDecode {
            index: "id".into(),
            source: "expected a 16-byte UUID".into(),
        })?;
        let username = Username::parse(row.try_get("username")?).map_err(|error| {
            sqlx::Error::ColumnDecode {
                index: "username".into(),
                source: Box::new(error),
            }
        })?;
        Ok(Self::restore(UserId::from_bytes(bytes), username))
    }
}

async fn insert_user(connection: &mut SqliteConnection, user: &User) -> Result<(), sqlx::Error> {
    let (sql, values) = Query::insert()
        .into_table(Users::Table)
        .columns([Users::Id, Users::Username])
        .values_panic([
            user.id().as_bytes().to_vec().into(),
            user.username().as_str().into(),
        ])
        .build_sqlx(SqliteQueryBuilder);

    sqlx::query_with(&sql, values).execute(connection).await?;
    Ok(())
}

pub(crate) struct UserRepository {
    pool: SqlitePool,
}

impl UserRepository {
    pub(crate) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub(crate) async fn create(
        &self,
        user: &User,
        session_id_hash: Vec<u8>,
    ) -> Result<(), sqlx::Error> {
        let mut transaction = self.pool.begin().await?;
        insert_user(&mut transaction, user).await?;

        let (sql, values) = Query::insert()
            .into_table(Sessions::Table)
            .columns([Sessions::TokenHash, Sessions::UserId])
            .values_panic([session_id_hash.into(), user.id().as_bytes().to_vec().into()])
            .build_sqlx(SqliteQueryBuilder);
        sqlx::query_with(&sql, values)
            .execute(&mut *transaction)
            .await?;

        transaction.commit().await
    }

    pub(crate) async fn update_username(&self, user: &User) -> Result<bool, sqlx::Error> {
        let (sql, values) = Query::update()
            .table(Users::Table)
            .value(Users::Username, user.username().as_str())
            .and_where(Expr::col(Users::Id).eq(user.id().as_bytes().to_vec()))
            .build_sqlx(SqliteQueryBuilder);

        let result = sqlx::query_with(&sql, values).execute(&self.pool).await?;
        Ok(result.rows_affected() != 0)
    }

    pub(crate) async fn find_by_session_id_hash(
        &self,
        session_id_hash: Vec<u8>,
    ) -> Result<Option<User>, sqlx::Error> {
        let expires_at = || Expr::col((Sessions::Table, Sessions::ExpiresAt));
        let (sql, values) = Query::select()
            .columns([(Users::Table, Users::Id), (Users::Table, Users::Username)])
            .from(Sessions::Table)
            .inner_join(
                Users::Table,
                Expr::col((Users::Table, Users::Id)).equals((Sessions::Table, Sessions::UserId)),
            )
            .and_where(Expr::col((Sessions::Table, Sessions::TokenHash)).eq(session_id_hash))
            .and_where(
                expires_at()
                    .is_null()
                    .or(expires_at().gt(Expr::cust("unixepoch()"))),
            )
            .build_sqlx(SqliteQueryBuilder);

        sqlx::query_as_with(&sql, values)
            .fetch_optional(&self.pool)
            .await
    }
}
