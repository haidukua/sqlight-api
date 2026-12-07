import { randomBytes, randomUUID } from "node:crypto";
import { Profile, UserId, Username } from "../domain/profile";
import { type ProfileRepository, UsernameTakenError } from "./profile-repository";

export class InvalidSessionError extends Error {
  constructor() {
    super("A valid session is required");
  }
}

export function createGuest(repository: ProfileRepository): {
  profile: Profile;
  sessionToken: string;
} {
  const id = new UserId(randomUUID());
  const sessionToken = randomBytes(32).toString("hex");

  for (let attempt = 0; attempt < 5; attempt++) {
    const profile = new Profile(id, new Username(`guest_${randomBytes(10).toString("hex")}`));
    try {
      repository.createWithSession(profile, sessionToken);
      return { profile, sessionToken };
    } catch (error) {
      if (!(error instanceof UsernameTakenError)) {
        throw error;
      }
    }
  }

  throw new Error("Could not allocate a guest username");
}

export function getProfile(repository: ProfileRepository, sessionToken: string | null): Profile {
  const profile = sessionToken ? repository.findBySession(sessionToken) : null;
  if (!profile) {
    throw new InvalidSessionError();
  }

  return profile;
}

export function changeUsername(
  repository: ProfileRepository,
  sessionToken: string | null,
  value: string | null,
): Profile {
  const profile = getProfile(repository, sessionToken);
  profile.changeUsername(new Username(value ?? ""));
  repository.saveUsername(profile);
  return profile;
}
