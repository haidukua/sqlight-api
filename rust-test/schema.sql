CREATE TABLE IF NOT EXISTS users (
    id BLOB NOT NULL PRIMARY KEY CHECK (length(id) = 16),
    username TEXT NOT NULL UNIQUE CHECK (length(username) BETWEEN 6 AND 30)
);

CREATE TABLE IF NOT EXISTS sessions (
    token_hash BLOB NOT NULL PRIMARY KEY,
    user_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at INTEGER
);
