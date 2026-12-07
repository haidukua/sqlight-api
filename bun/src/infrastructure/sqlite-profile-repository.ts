import { type Database, SQLiteError, type Statement } from "bun:sqlite";
import { type ProfileRepository, UsernameTakenError } from "../application/profile-repository";
import { Profile, UserId, Username } from "../domain/profile";

interface ProfileRow {
  id: string;
  username: string;
}

export class SQLiteProfileRepository implements ProfileRepository {
  readonly #createWithSession: (profile: Profile, sessionToken: string) => void;
  readonly #selectProfile: Statement<ProfileRow, [string]>;
  readonly #updateUsername: Statement<unknown, [string, string]>;

  constructor(db: Database) {
    db.exec(`
      PRAGMA busy_timeout = 5000;
      PRAGMA foreign_keys = ON;

      CREATE TABLE IF NOT EXISTS profiles (
        id TEXT PRIMARY KEY,
        username TEXT NOT NULL COLLATE BINARY UNIQUE
      ) STRICT;

      CREATE TABLE IF NOT EXISTS sessions (
        token TEXT PRIMARY KEY,
        profile_id TEXT NOT NULL REFERENCES profiles(id)
      ) STRICT;
    `);

    const insertProfile = db.query("INSERT INTO profiles (id, username) VALUES (?, ?)");
    const insertSession = db.query("INSERT INTO sessions (token, profile_id) VALUES (?, ?)");
    this.#createWithSession = db.transaction((profile: Profile, sessionToken: string) => {
      this.#writeUsername(() => insertProfile.run(profile.id.value, profile.username.value));
      insertSession.run(sessionToken, profile.id.value);
    });

    this.#selectProfile = db.query<ProfileRow, [string]>(`
      SELECT profiles.id, profiles.username
      FROM sessions
      JOIN profiles ON profiles.id = sessions.profile_id
      WHERE sessions.token = ?
    `);
    this.#updateUsername = db.query<unknown, [string, string]>(
      "UPDATE profiles SET username = ? WHERE id = ?",
    );
  }

  createWithSession(profile: Profile, sessionToken: string): void {
    this.#createWithSession(profile, sessionToken);
  }

  findBySession(sessionToken: string): Profile | null {
    const row = this.#selectProfile.get(sessionToken);
    return row ? new Profile(new UserId(row.id), new Username(row.username)) : null;
  }

  saveUsername(profile: Profile): void {
    this.#writeUsername(() => this.#updateUsername.run(profile.username.value, profile.id.value));
  }

  #writeUsername(write: () => void): void {
    try {
      write();
    } catch (error) {
      if (error instanceof SQLiteError && error.code === "SQLITE_CONSTRAINT_UNIQUE") {
        throw new UsernameTakenError();
      }

      throw error;
    }
  }
}
