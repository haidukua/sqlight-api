import { Database } from "bun:sqlite";
import { handleRequest } from "./http";
import { SQLiteProfileRepository } from "./infrastructure/sqlite-profile-repository";

const database = new Database(process.env.DATABASE_PATH ?? "profiles.sqlite", { strict: true });
const repository = new SQLiteProfileRepository(database);

const server = Bun.serve({
  fetch(request) {
    return handleRequest(request, repository);
  },
});

console.log(`Listening on ${server.url}`);
