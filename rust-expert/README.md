# Guest Profiles

A Rust service implementing the guest profile API in [GUIDE.md](GUIDE.md). It uses Axum on Tokio and a bounded SQLx connection pool for SQLite.

## Run locally

Use Rust 1.94 or newer and a C compiler for bundled SQLite.

```sh
APP_COOKIE_SECURE=false cargo run --locked
```

In another terminal, pass the cookie jar between requests.

```sh
COOKIE_JAR=$(mktemp)
curl -sS -c "$COOKIE_JAR" http://127.0.0.1:3000/init
curl -sS -b "$COOKIE_JAR" http://127.0.0.1:3000/profile
curl -sS -b "$COOKIE_JAR" \
  'http://127.0.0.1:3000/profile/change-username?username=New.Name_123'
```

## HTTP contract

| Method and path | Success |
|---|---|
| `GET /init` | `201` with the new profile and a session cookie |
| `GET /profile` | `200` with the profile for the current session |
| `GET /profile/change-username?username=...` | `200` with the updated profile |

A profile body contains `id` (a UUID v7 string) and `username`. Names use 6–30 characters from `A–Z`, `a–z`, `0–9`, `.` and `_`. Uniqueness is case-sensitive. Each call to `/init` creates a new profile and replaces the browser's current cookie.

| Status | JSON `error` |
|---|---|
| 400 | `invalid_username` |
| 401 | `invalid_session` |
| 403 | `forbidden` |
| 404 | `not_found` |
| 405 | `method_not_allowed` |
| 409 | `username_taken` |
| 500 | `internal_error` |
| 503 | `service_unavailable` |

Sessions expire 30 days after creation. The profile persists, and expiration or loss of the cookie ends access to it. The database stores a SHA-256 digest of each 256-bit bearer token.

The two write routes use GET as specified by the guide. Call them deliberately and disable automatic retries for them at the proxy. The service sends `Cache-Control: no-store`, rejects HEAD on those routes, and rejects browser requests marked as foreign-origin or prefetch. Clients that omit Fetch Metadata headers can call the routes directly. [Fetch Metadata request headers](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Sec-Fetch-Site)

## Deployment

| Environment variable | Default | Purpose |
|---|---|---|
| `APP_BIND` | `127.0.0.1:3000` | HTTP listener address |
| `APP_DATABASE_PATH` | `guest-profiles.sqlite3` | Database file on a writable local volume |
| `APP_COOKIE_SECURE` | `true` | Issues a `Secure`, host-only `__Host-guest_session` cookie. Set to `false` for local HTTP on a loopback listener. |

Terminate HTTPS at a reverse proxy for browser deployments and keep the upstream listener private. Configure request limits there, especially for unauthenticated `/init`. Avoid recording cookie headers or username query strings in access logs.

The service applies embedded migrations before serving traffic. SQLite uses foreign keys, WAL, full commit synchronization, a 3-second lock wait, and up to four connections per process. Keep the database on a local filesystem. Use SQLite's online backup API or `.backup` for live backups, and test restores. WAL permits concurrent reads with one writer per database, so write throughput depends on how long transactions hold the write lock. [SQLite WAL](https://www.sqlite.org/wal.html) · [SQLite Online Backup API](https://www.sqlite.org/backup.html)

## Verification

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The domain owns profile state and username validation. The three application use cases depend on a repository trait with native Rust futures. The SQLite implementation commits profile and session creation together and enforces uniqueness at write time. The HTTP adapter translates status codes and cookies at the boundary.
