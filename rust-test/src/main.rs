mod domain;
mod routes;
mod session_id;
mod sqlite;
mod use_cases;
mod user_repository;

use actix_web::{web, App, HttpServer};
use std::{env, net::TcpListener};
use user_repository::UserRepository;

#[actix_web::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let database_path = env::var_os("DATABASE_PATH").unwrap_or_else(|| "app.sqlite".into());
    let pool = sqlite::connect(database_path).await?;
    let users = web::Data::new(UserRepository::new(pool));

    let listener = TcpListener::bind(address)?;
    let local_address = listener.local_addr()?;
    let server = HttpServer::new(move || {
        App::new()
            .wrap(routes::json_errors())
            .app_data(users.clone())
            .configure(routes::configure)
    })
    .listen(listener)?;
    println!("Listening on http://{local_address}");
    server.run().await?;

    Ok(())
}
