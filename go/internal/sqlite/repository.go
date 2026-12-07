package sqlite

import (
	"context"
	"crypto/sha256"
	"database/sql"
	_ "embed"
	"errors"
	"fmt"
	"net/url"
	"path/filepath"

	"github.com/mattn/go-sqlite3"

	"sqlite-api/internal/profile"
)

//go:embed schema.sql
var schema string

type Repository struct {
	db *sql.DB
}

func Open(ctx context.Context, path string) (*Repository, error) {
	absolutePath, err := filepath.Abs(path)
	if err != nil {
		return nil, fmt.Errorf("resolve database path: %w", err)
	}
	dsn := url.URL{Scheme: "file", Path: filepath.ToSlash(absolutePath)}
	query := url.Values{"_busy_timeout": {"5000"}, "_foreign_keys": {"on"}}
	dsn.RawQuery = query.Encode()
	db, err := sql.Open("sqlite3", dsn.String())
	if err != nil {
		return nil, fmt.Errorf("open database: %w", err)
	}
	db.SetMaxOpenConns(1)
	if _, err := db.ExecContext(ctx, schema); err != nil {
		db.Close()
		return nil, fmt.Errorf("initialize schema: %w", err)
	}
	return &Repository{db: db}, nil
}

func (r *Repository) Close() error { return r.db.Close() }

func (r *Repository) CreateGuest(ctx context.Context, guest profile.Profile, session string) error {
	tx, err := r.db.BeginTx(ctx, nil)
	if err != nil {
		return fmt.Errorf("begin guest creation: %w", err)
	}
	defer tx.Rollback()

	_, err = tx.ExecContext(ctx, "INSERT INTO profiles (id, username) VALUES (?, ?)", guest.ID().String(), guest.Username().String())
	if err != nil {
		return profileWriteError("insert profile", err)
	}

	tokenHash := sha256.Sum256([]byte(session))
	_, err = tx.ExecContext(ctx, "INSERT INTO sessions (token_hash, profile_id) VALUES (?, ?)", tokenHash[:], guest.ID().String())
	if err != nil {
		return fmt.Errorf("insert session: %w", err)
	}
	if err := tx.Commit(); err != nil {
		return fmt.Errorf("commit guest creation: %w", err)
	}
	return nil
}

func (r *Repository) FindBySession(ctx context.Context, session string) (profile.Profile, error) {
	tokenHash := sha256.Sum256([]byte(session))
	var rawID, rawUsername string
	err := r.db.QueryRowContext(ctx, `
		SELECT profiles.id, profiles.username
		FROM sessions JOIN profiles ON profiles.id = sessions.profile_id
		WHERE sessions.token_hash = ?`, tokenHash[:]).Scan(&rawID, &rawUsername)
	if errors.Is(err, sql.ErrNoRows) {
		return profile.Profile{}, profile.ErrInvalidSession
	}
	if err != nil {
		return profile.Profile{}, fmt.Errorf("find profile by session: %w", err)
	}
	id, err := profile.ParseUserId(rawID)
	if err != nil {
		return profile.Profile{}, fmt.Errorf("invalid stored profile ID: %w", err)
	}
	username, err := profile.NewUsername(rawUsername)
	if err != nil {
		return profile.Profile{}, fmt.Errorf("invalid stored username: %v", err)
	}
	return profile.New(id, username)
}

func (r *Repository) Save(ctx context.Context, guest profile.Profile) error {
	result, err := r.db.ExecContext(ctx, "UPDATE profiles SET username = ? WHERE id = ?", guest.Username().String(), guest.ID().String())
	if err != nil {
		return profileWriteError("update profile", err)
	}
	updated, err := result.RowsAffected()
	if err != nil {
		return fmt.Errorf("read update result: %w", err)
	}
	if updated == 0 {
		return profile.ErrInvalidSession
	}
	return nil
}

func profileWriteError(operation string, err error) error {
	var sqliteErr sqlite3.Error
	if errors.As(err, &sqliteErr) && sqliteErr.ExtendedCode == sqlite3.ErrConstraintUnique {
		return profile.ErrUsernameTaken
	}
	return fmt.Errorf("%s: %w", operation, err)
}
