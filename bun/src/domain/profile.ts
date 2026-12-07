export class UserId {
  readonly #value: string;

  constructor(value: string) {
    const uuidV4 = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
    if (value.length !== 36 || !uuidV4.test(value)) {
      throw new Error("User ID must be a UUID v4");
    }

    this.#value = value;
    Object.freeze(this);
  }

  get value(): string {
    return this.#value;
  }
}

export class InvalidUsernameError extends Error {
  constructor() {
    super("Username must contain 6 to 30 letters, digits, dots, or underscores");
  }
}

export class Username {
  readonly #value: string;

  constructor(value: string) {
    const length = [...value].length;
    if (length < 6 || length > 30 || /[^\p{L}0-9._]/u.test(value)) {
      throw new InvalidUsernameError();
    }

    this.#value = value;
    Object.freeze(this);
  }

  get value(): string {
    return this.#value;
  }
}

export class Profile {
  readonly #id: UserId;
  #username: Username;

  constructor(id: UserId, username: Username) {
    this.#id = id;
    this.#username = username;
  }

  get id(): UserId {
    return this.#id;
  }

  get username(): Username {
    return this.#username;
  }

  changeUsername(username: Username): void {
    this.#username = username;
  }
}
