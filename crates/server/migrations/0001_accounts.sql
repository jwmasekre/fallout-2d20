-- Accounts are kept apart from the game's database, which gets copied to
-- phones and other computers. Tokens and keys are only here as hashes.
-- Times are unix seconds.

CREATE TABLE users (
  id TEXT PRIMARY KEY,
  username TEXT UNIQUE COLLATE NOCASE,
  password_hash TEXT,
  google_sub TEXT UNIQUE, -- Google's id for the account; never matched by email
  google_email TEXT, -- only for showing
  role TEXT NOT NULL CHECK (role IN ('player', 'gm')),
  player_id TEXT UNIQUE, -- players.id in the game's database
  disabled INTEGER NOT NULL DEFAULT 0,
  created INTEGER NOT NULL
);

-- parties they may make characters in, besides the ones they have some in
CREATE TABLE user_parties (
  user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  party_id TEXT NOT NULL,
  PRIMARY KEY (user_id, party_id)
);

CREATE TABLE invites (
  id TEXT PRIMARY KEY,
  token_hash TEXT NOT NULL UNIQUE,
  kind TEXT NOT NULL CHECK (kind IN ('invite', 'reset')),
  role TEXT NOT NULL CHECK (role IN ('player', 'gm')),
  player_id TEXT,
  party_id TEXT,
  user_id TEXT REFERENCES users (id) ON DELETE CASCADE, -- whose password, for a reset
  created INTEGER NOT NULL,
  expires INTEGER NOT NULL
);

CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  created INTEGER NOT NULL,
  last_seen INTEGER NOT NULL
);
CREATE INDEX sessions_user ON sessions (user_id);

-- a sign-in on its way through Google
CREATE TABLE google_attempts (
  state_hash TEXT PRIMARY KEY,
  nonce TEXT NOT NULL,
  verifier TEXT NOT NULL,
  invite_hash TEXT, -- accepting this invite
  user_id TEXT REFERENCES users (id) ON DELETE CASCADE, -- adding Google to this account
  expires INTEGER NOT NULL
);

-- the GM's desktop app
CREATE TABLE sync_keys (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  key_hash TEXT NOT NULL UNIQUE,
  created INTEGER NOT NULL,
  last_used INTEGER
);

CREATE TABLE character_revisions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  character_id TEXT NOT NULL,
  rev TEXT NOT NULL,
  text TEXT NOT NULL,
  author TEXT NOT NULL, -- a name, for showing
  by_gm INTEGER NOT NULL,
  created INTEGER NOT NULL
);
CREATE INDEX character_revisions_character ON character_revisions (character_id, id);

-- so a deleted character can be brought back, and the GM's desktop hears of it
CREATE TABLE deleted_characters (
  character_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  player_id TEXT NOT NULL,
  party_id TEXT NOT NULL,
  author TEXT NOT NULL,
  deleted INTEGER NOT NULL
);

-- characters the GM's desktop app has had: one it lacks was deleted there,
-- while any other is new from a player
CREATE TABLE seen_characters (
  character_id TEXT PRIMARY KEY
);
