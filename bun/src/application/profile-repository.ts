import type { Profile } from "../domain/profile";

export interface ProfileRepository {
  createWithSession(profile: Profile, sessionToken: string): void;
  findBySession(sessionToken: string): Profile | null;
  saveUsername(profile: Profile): void;
}

export class UsernameTakenError extends Error {
  constructor() {
    super("Username is already taken");
  }
}
