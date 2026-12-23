-- 7.4.0: campaigns being written, for the campaign builder. One can exist
-- before its party does, and outlives it.
CREATE TABLE campaigns (
  "id" TEXT PRIMARY KEY, -- uuid
  "party_id" TEXT REFERENCES parties (id) ON DELETE SET NULL,
  "name" TEXT NOT NULL,
  "template" TEXT NOT NULL DEFAULT '', -- fallout_core::campaign::templates
  "start_level" INTEGER NOT NULL DEFAULT 1,
  "characters" INTEGER NOT NULL DEFAULT 4,
  "end_level" INTEGER, -- where the GM wants them to end up
  "milestones" INTEGER NOT NULL DEFAULT 0, -- levels from milestones, not XP
  "session" INTEGER NOT NULL DEFAULT 1, -- the one being played
  "slots" TEXT NOT NULL DEFAULT '{}', -- json: answers by slot
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);

-- chapters, quests, acts and scenes
CREATE TABLE campaign_nodes (
  "id" TEXT PRIMARY KEY, -- uuid
  "campaign_id" TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
  "parent" TEXT REFERENCES campaign_nodes (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL, -- chapter / quest / act / scene
  "sort" INTEGER NOT NULL DEFAULT 0,
  "title" TEXT NOT NULL,
  "guide" TEXT NOT NULL DEFAULT '', -- what this part is for, from its template
  "optional" INTEGER NOT NULL DEFAULT 0,
  "expected" INTEGER NOT NULL DEFAULT 1, -- optional, but they'll probably do it
  "major" INTEGER NOT NULL DEFAULT 0,
  "level" INTEGER, -- written for this level
  "level_to" INTEGER, -- up to this one
  "milestone" INTEGER NOT NULL DEFAULT 0,
  "allowance" INTEGER NOT NULL DEFAULT 0, -- XP from random encounters
  "status" TEXT NOT NULL DEFAULT 'planned',
  "slots" TEXT NOT NULL DEFAULT '{}', -- json: answers by slot
  "fight" TEXT NOT NULL DEFAULT '{}', -- json: fallout_core::campaign::Fight
  "entries" TEXT NOT NULL DEFAULT '[]', -- json: campaign_entries ids
  "map_x" REAL,
  "map_y" REAL
);
CREATE INDEX idx_campaign_nodes_campaign ON campaign_nodes (campaign_id);
CREATE INDEX idx_campaign_nodes_parent ON campaign_nodes (parent);

CREATE TABLE campaign_links (
  "id" TEXT PRIMARY KEY, -- uuid
  "campaign_id" TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
  "from_node" TEXT NOT NULL REFERENCES campaign_nodes (id) ON DELETE CASCADE,
  "to_node" TEXT NOT NULL REFERENCES campaign_nodes (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL, -- unlocks / choice / leads
  "label" TEXT NOT NULL DEFAULT '',
  "likely" INTEGER NOT NULL DEFAULT 0 -- of several choices, the expected one
);
CREATE INDEX idx_campaign_links_campaign ON campaign_links (campaign_id);
CREATE INDEX idx_campaign_links_from ON campaign_links (from_node);
CREATE INDEX idx_campaign_links_to ON campaign_links (to_node);

-- people, places, factions, clues and deadlines
CREATE TABLE campaign_entries (
  "id" TEXT PRIMARY KEY, -- uuid
  "campaign_id" TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL, -- person / place / faction / clue / deadline
  "name" TEXT NOT NULL,
  "notes" TEXT NOT NULL DEFAULT '',
  "source_kind" TEXT, -- creature / character / location / faction
  "source_id" TEXT,
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_campaign_entries_campaign ON campaign_entries (campaign_id);

CREATE TABLE campaign_log (
  "id" TEXT PRIMARY KEY, -- uuid
  "campaign_id" TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
  "session" INTEGER NOT NULL,
  "date" TEXT NOT NULL DEFAULT (date('now', 'localtime')),
  "node" TEXT REFERENCES campaign_nodes (id) ON DELETE SET NULL,
  "kind" TEXT NOT NULL, -- note / decision / status
  "text" TEXT NOT NULL,
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_campaign_log_campaign ON campaign_log (campaign_id);
CREATE INDEX idx_campaign_log_node ON campaign_log (node);
