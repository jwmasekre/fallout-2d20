-- 2.6.0: playing in a game someone else hosts. A character mirrored from (or
-- uploaded to) a hosted party keeps a link: which host, the host's party and
-- player, the host's revision last seen, and a fingerprint of the local copy
-- as last synced (to spot changes made here, online or offline).

CREATE TABLE remote_links (
  "character_id" TEXT PRIMARY KEY REFERENCES characters (id) ON DELETE CASCADE,
  "host" TEXT NOT NULL, -- the host's name
  "remote_party_id" TEXT NOT NULL,
  "remote_party" TEXT NOT NULL, -- its name, for showing
  "remote_player_id" TEXT NOT NULL,
  "remote_rev" TEXT NOT NULL,
  "synced_hash" TEXT NOT NULL,
  "offer_pending" INTEGER NOT NULL DEFAULT 0 -- offline changes sent, waiting for the GM
);
