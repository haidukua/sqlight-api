import { type ProfileRepository, UsernameTakenError } from "./application/profile-repository";
import { changeUsername, createGuest, getProfile, InvalidSessionError } from "./application/profile-use-cases";
import { InvalidUsernameError, type Profile } from "./domain/profile";

const sessionCookie = "session";

function json(body: object, status: number, headers = new Headers()): Response {
  headers.set("Cache-Control", "no-store");
  return Response.json(body, { status, headers });
}

function profileBody(profile: Profile): { id: string; username: string } {
  return { id: profile.id.value, username: profile.username.value };
}

export function handleRequest(request: Request, repository: ProfileRepository): Response {
  const url = new URL(request.url);
  if (request.method !== "GET") {
    return json({ error: "Not found" }, 404);
  }

  try {
    switch (url.pathname) {
      case "/init": {
        const { profile, sessionToken } = createGuest(repository);
        const cookie = new Bun.Cookie(sessionCookie, sessionToken, {
          httpOnly: true,
          path: "/",
          sameSite: "strict",
          secure: url.protocol === "https:",
        });
        return json(profileBody(profile), 201, new Headers({ "Set-Cookie": cookie.serialize() }));
      }
      case "/profile": {
        const token = new Bun.CookieMap(request.headers.get("Cookie") ?? "").get(sessionCookie);
        return json(profileBody(getProfile(repository, token)), 200);
      }
      case "/profile/change-username": {
        const token = new Bun.CookieMap(request.headers.get("Cookie") ?? "").get(sessionCookie);
        const profile = changeUsername(repository, token, url.searchParams.get("username"));
        return json(profileBody(profile), 200);
      }
      default:
        return json({ error: "Not found" }, 404);
    }
  } catch (error) {
    if (error instanceof InvalidUsernameError) {
      return json({ error: error.message }, 400);
    }
    if (error instanceof InvalidSessionError) {
      return json({ error: error.message }, 401);
    }
    if (error instanceof UsernameTakenError) {
      return json({ error: error.message }, 409);
    }

    console.error(error);
    return json({ error: "Internal server error" }, 500);
  }
}
