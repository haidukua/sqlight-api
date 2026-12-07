CREATE TABLE profiles (
    id BLOB NOT NULL PRIMARY KEY CHECK (length(id) = 16),
    username TEXT NOT NULL COLLATE BINARY UNIQUE
        CHECK (
            length(username) BETWEEN 6 AND 30
            AND length(CAST(username AS BLOB)) = length(username)
            AND username NOT GLOB '*[^A-Za-z0-9._]*'
        )
) STRICT, WITHOUT ROWID;

CREATE TABLE sessions (
    token_digest BLOB NOT NULL PRIMARY KEY CHECK (length(token_digest) = 32),
    profile_id BLOB NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX sessions_by_profile ON sessions (profile_id);
