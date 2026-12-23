-- The database's tables with nothing in them, to try the app where there's
-- no game data (the Android check on GitHub). Later migrations apply as usual.
PRAGMA foreign_keys=OFF;
BEGIN;
CREATE TABLE apparel (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "type" INTEGER, -- smallint
  "dog" INTEGER, -- bool
  "phys_dr" INTEGER, -- smallint
  "enrg_dr" INTEGER, -- smallint
  "rads_dr" INTEGER, -- smallint
  "eff" TEXT, -- json array of strings
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "base_health" INTEGER, -- smallint
  "sourcebook_id" INTEGER, is_frame INTEGER DEFAULT 0, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id),
FOREIGN KEY (type) REFERENCES apparel_types (id)
);
CREATE TABLE weapon_slot_available (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "slot_id" INTEGER, -- smallint
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (slot_id) REFERENCES weapon_slots (id)
);
CREATE TABLE apparel_slots (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE consumable_types (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE background_robot_modules (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "robot_module_id" INTEGER, -- smallint
  "alt_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (robot_module_id) REFERENCES robot_modules (id),
FOREIGN KEY (alt_id) REFERENCES background_robot_modules (id)
);
CREATE TABLE extended_tests (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "party_id" TEXT, -- uuid
  "name" TEXT,
  "breakthroughs" INTEGER, effort INTEGER NOT NULL DEFAULT 10, effort_left INTEGER NOT NULL DEFAULT 10, achieved INTEGER NOT NULL DEFAULT 0, resistance INTEGER NOT NULL DEFAULT 0, difficulty INTEGER NOT NULL DEFAULT 2, difficulty_reduction INTEGER NOT NULL DEFAULT 0, resistance_reduction INTEGER NOT NULL DEFAULT 0, extra_dice INTEGER NOT NULL DEFAULT 0, time_limit INTEGER NOT NULL DEFAULT 0, minutes_per_test INTEGER NOT NULL DEFAULT 0, minutes_used INTEGER NOT NULL DEFAULT 0, extra_test_used INTEGER NOT NULL DEFAULT 0, skills TEXT, notes TEXT, ended INTEGER NOT NULL DEFAULT 0, created TEXT, -- smallint
FOREIGN KEY (party_id) REFERENCES parties (id)
);
CREATE TABLE apparel_mod_available (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "apparel_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (mod_id) REFERENCES apparel_mods (id)
);
CREATE TABLE weapon_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "prefix" TEXT,
  "effects" TEXT, -- json array of strings
  "slot" INTEGER, -- smallint
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
FOREIGN KEY (slot) REFERENCES weapon_slots (id)
);
CREATE TABLE weapon_mod_available (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (mod_id) REFERENCES weapon_mods (id)
);
CREATE TABLE traits (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT
);
CREATE TABLE parties (
  "id" TEXT PRIMARY KEY, -- uuid
  "name" TEXT,
  "ap_players" INTEGER, -- smallint
  "ap_gm" INTEGER -- smallint
, specific_junk INTEGER NOT NULL DEFAULT 0, parched INTEGER NOT NULL DEFAULT 0);
CREATE TABLE diseases (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "eff" TEXT,
  "duration" TEXT,
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE sourcebooks (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE qualities (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT,
  "opposed_to" INTEGER, -- smallint
FOREIGN KEY (opposed_to) REFERENCES qualities (id)
);
CREATE TABLE active_npc_character_special (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "npc_character_id" TEXT, -- uuid
  "strength" INTEGER, -- smallint
  "perception" INTEGER, -- smallint
  "endurance" INTEGER, -- smallint
  "charisma" INTEGER, -- smallint
  "intelligence" INTEGER, -- smallint
  "agility" INTEGER, -- smallint
  "luck" INTEGER, -- smallint
FOREIGN KEY (npc_character_id) REFERENCES active_npc_characters (id)
);
CREATE TABLE armor_legendary (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "eff" TEXT,
  "head_roll" INTEGER, -- smallint
  "arm_roll" INTEGER, -- smallint
  "torso_roll" INTEGER, -- smallint
  "leg_roll" INTEGER -- smallint
);
CREATE TABLE weapon_quals (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "qual_id" INTEGER, -- smallint
  "qual_val" INTEGER, -- smallint
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (qual_id) REFERENCES qualities (id)
);
CREATE TABLE perks (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT,
  "ranks" INTEGER, -- smallint
  "rank_range" INTEGER, -- smallint
  "level_req" INTEGER, -- smallint
  "reqs" TEXT, -- json array of strings
  "limits" TEXT, -- json array of strings
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE apparel_types (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE creature_types (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE npc_character_special (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "npc_character_id" TEXT, -- uuid
  "strength" INTEGER, -- smallint
  "perception" INTEGER, -- smallint
  "endurance" INTEGER, -- smallint
  "charisma" INTEGER, -- smallint
  "intelligence" INTEGER, -- smallint
  "agility" INTEGER, -- smallint
  "luck" INTEGER, -- smallint
FOREIGN KEY (npc_character_id) REFERENCES npc_characters (id)
);
CREATE TABLE skills (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "special" INTEGER, -- smallint
  "examples" TEXT,
  "description" TEXT,
FOREIGN KEY (special) REFERENCES special (id)
);
CREATE TABLE background_ammo (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "ammo_id" INTEGER, -- smallint
  "quantity" TEXT,
  "bg_weapon_id" INTEGER, -- smallint
FOREIGN KEY (ammo_id) REFERENCES ammo (id),
FOREIGN KEY (bg_weapon_id) REFERENCES background_weapons (id)
);
CREATE TABLE weapon_legendary (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "roll_table" INTEGER, -- smallint
  "name" TEXT,
  "eff" TEXT,
  "sg_roll" INTEGER, -- smallint
  "ew_roll" INTEGER, -- smallint
  "bg_roll" INTEGER, -- smallint
  "mw_roll" INTEGER, -- smallint
  "u_roll" INTEGER -- smallint
);
CREATE TABLE gear (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "eff" TEXT, -- json array of strings
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE npc_characters (
  "id" TEXT PRIMARY KEY, -- uuid
  "name" TEXT,
  "lvl" INTEGER, -- smallint
  "type" INTEGER, -- smallint
  "keywords" TEXT, -- json array of strings
  "rads_dr" INTEGER, -- smallint
  "poison_dr" INTEGER, -- smallint
  "head_hp" INTEGER, -- smallint
  "head_inj" INTEGER, -- smallint
  "head_phys_dr" INTEGER, -- smallint
  "head_enrg_dr" INTEGER, -- smallint
  "la_hp" INTEGER, -- smallint
  "la_inj" INTEGER, -- smallint
  "la_phys_dr" INTEGER, -- smallint
  "la_enrg_dr" INTEGER, -- smallint
  "ra_hp" INTEGER, -- smallint
  "ra_inj" INTEGER, -- smallint
  "ra_phys_dr" INTEGER, -- smallint
  "ra_enrg_dr" INTEGER, -- smallint
  "torso_hp" INTEGER, -- smallint
  "torso_inj" INTEGER, -- smallint
  "torso_phys_dr" INTEGER, -- smallint
  "torso_enrg_dr" INTEGER, -- smallint
  "ll_hp" INTEGER, -- smallint
  "ll_inj" INTEGER, -- smallint
  "ll_phys_dr" INTEGER, -- smallint
  "ll_enrg_dr" INTEGER, -- smallint
  "rl_hp" INTEGER, -- smallint
  "rl_inj" INTEGER, -- smallint
  "rl_phys_dr" INTEGER, -- smallint
  "rl_enrg_dr" INTEGER, -- smallint
  "attacks" TEXT, -- json array of strings
  "abilities" TEXT, -- json array of strings
  "caps" TEXT,
  "inventory" TEXT, sourcebook_id INTEGER REFERENCES sourcebooks (id), xp INTEGER, description TEXT, family TEXT, family_text TEXT, health INTEGER, initiative INTEGER, defense INTEGER, defense_note TEXT, phys_dr INTEGER, enrg_dr INTEGER, dr_note TEXT, carry_weight INTEGER, melee_bonus INTEGER, luck_points INTEGER, tag_skills TEXT, salvage TEXT, loot_note TEXT, options TEXT, head_rads_dr INTEGER, la_rads_dr INTEGER, ra_rads_dr INTEGER, torso_rads_dr INTEGER, ll_rads_dr INTEGER, rl_rads_dr INTEGER, special_note TEXT, health_note TEXT, templates TEXT, -- json array of strings
FOREIGN KEY (type) REFERENCES character_types (id)
);
CREATE TABLE active_npc_creatures (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "creature" INTEGER, -- smallint
  "name" TEXT,
  "lvl" INTEGER, -- smallint
  "body" INTEGER, -- smallint
  "mind" INTEGER, -- smallint
  "melee" INTEGER, -- smallint
  "guns" INTEGER, -- smallint
  "other" INTEGER, -- smallint
  "defense" INTEGER, -- smallint
  "initiative" INTEGER, -- smallint
  "max_health" INTEGER, -- smallint
  "current_health" INTEGER, -- smallint
  "phys_dr" INTEGER, -- smallint
  "enrg_dr" INTEGER, -- smallint
  "rads_dr" INTEGER, -- smallint
  "pois_dr" INTEGER, -- smallint
  "head_hp" INTEGER, -- smallint
  "head_inj" INTEGER, -- smallint
  "la_hp" INTEGER, -- smallint
  "la_inj" INTEGER, -- smallint
  "ra_hp" INTEGER, -- smallint
  "ra_inj" INTEGER, -- smallint
  "torso_hp" INTEGER, -- smallint
  "torso_inj" INTEGER, -- smallint
  "ll_hp" INTEGER, -- smallint
  "ll_inj" INTEGER, -- smallint
  "rl_hp" INTEGER, -- smallint
  "rl_inj" INTEGER, -- smallint
  "attacks" TEXT, -- json array of strings
  "abilities" TEXT, -- json array of strings
  "inventory" TEXT, -- json array of strings
  "party_id" TEXT, -- uuid
  "notes" TEXT,
  "owning_character" INTEGER, -- smallint
FOREIGN KEY (creature) REFERENCES npc_creatures (id),
FOREIGN KEY (party_id) REFERENCES parties (id),
FOREIGN KEY (owning_character) REFERENCES characters (id)
);
CREATE TABLE background_gear (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "gear_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (gear_id) REFERENCES gear (id)
);
CREATE TABLE weapon_effects (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "effect_id" INTEGER, -- smallint
  "effect_val" INTEGER, -- smallint
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (effect_id) REFERENCES dam_effects (id)
);
CREATE TABLE special (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT
);
CREATE TABLE encounters (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "source_table" TEXT,
  "source_id" INTEGER, -- smallint
  "initiative" INTEGER, -- smallint
  "party_id" TEXT, -- uuid
FOREIGN KEY (party_id) REFERENCES parties (id)
);
CREATE TABLE npc_character_skills (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "npc_character_id" TEXT, -- uuid
  "athletics" INTEGER, -- smallint
  "barter" INTEGER, -- smallint
  "bigGuns" INTEGER, -- smallint
  "energyWeapons" INTEGER, -- smallint
  "explosives" INTEGER, -- smallint
  "lockpick" INTEGER, -- smallint
  "medicine" INTEGER, -- smallint
  "meleeWeapons" INTEGER, -- smallint
  "pilot" INTEGER, -- smallint
  "repair" INTEGER, -- smallint
  "science" INTEGER, -- smallint
  "smallGuns" INTEGER, -- smallint
  "sneak" INTEGER, -- smallint
  "speech" INTEGER, -- smallint
  "survival" INTEGER, -- smallint
  "throwing" INTEGER, -- smallint
  "unarmed" INTEGER, -- smallint
FOREIGN KEY (npc_character_id) REFERENCES npc_characters (id)
);
CREATE TABLE ammo (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "roll_quantity" TEXT,
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "sourcebook_id" INTEGER, effects TEXT NOT NULL DEFAULT '[]', -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE background_weapons (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "weapon_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
  "alt_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (mod_id) REFERENCES weapon_mods (id),
FOREIGN KEY (alt_id) REFERENCES background_weapons (id)
);
CREATE TABLE character_types (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE origins (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT,
  "can_ghoul" INTEGER, -- bool
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE apparel_slot_available (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "apparel_id" INTEGER, -- smallint
  "slot_id" INTEGER, -- smallint
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (slot_id) REFERENCES apparel_slots (id)
);
CREATE TABLE active_npc_characters (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "name" TEXT,
  "lvl" INTEGER, -- smallint
  "current_health" INTEGER, -- smallint
  "rads_dr" INTEGER, -- smallint
  "poison_dr" INTEGER, -- smallint
  "head_hp" INTEGER, -- smallint
  "head_inj" INTEGER, -- smallint
  "head_phys_dr" INTEGER, -- smallint
  "head_enrg_dr" INTEGER, -- smallint
  "la_hp" INTEGER, -- smallint
  "la_inj" INTEGER, -- smallint
  "la_phys_dr" INTEGER, -- smallint
  "la_enrg_dr" INTEGER, -- smallint
  "ra_hp" INTEGER, -- smallint
  "ra_inj" INTEGER, -- smallint
  "ra_phys_dr" INTEGER, -- smallint
  "ra_enrg_dr" INTEGER, -- smallint
  "torso_hp" INTEGER, -- smallint
  "torso_inj" INTEGER, -- smallint
  "torso_phys_dr" INTEGER, -- smallint
  "torso_enrg_dr" INTEGER, -- smallint
  "ll_hp" INTEGER, -- smallint
  "ll_inj" INTEGER, -- smallint
  "ll_phys_dr" INTEGER, -- smallint
  "ll_enrg_dr" INTEGER, -- smallint
  "rl_hp" INTEGER, -- smallint
  "rl_inj" INTEGER, -- smallint
  "rl_phys_dr" INTEGER, -- smallint
  "rl_enrg_dr" INTEGER, -- smallint
  "attacks" TEXT, -- json array of strings
  "abilities" TEXT, -- json array of strings
  "caps" TEXT,
  "inventory" TEXT, -- json array of strings
  "party_id" TEXT, -- uuid
  "notes" TEXT,
  "owning_character" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES npc_characters (id),
FOREIGN KEY (party_id) REFERENCES parties (id),
FOREIGN KEY (owning_character) REFERENCES characters (id)
);
CREATE TABLE background_apparel (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "apparel_id" INTEGER, -- smallint
  "alt_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (alt_id) REFERENCES background_apparel (id)
);
CREATE TABLE players (
  "id" TEXT PRIMARY KEY, -- uuid
  "username" TEXT,
  "auth" TEXT
);
CREATE TABLE robot_module_perks (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "robot_module_id" INTEGER, -- smallint
  "perk_id" INTEGER, -- smallint
  "rank" INTEGER, -- smallint
FOREIGN KEY (robot_module_id) REFERENCES robot_modules (id),
FOREIGN KEY (perk_id) REFERENCES perks (id)
);
CREATE TABLE ammo_variants (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "variant" INTEGER, -- smallint
  "base" INTEGER, effects TEXT NOT NULL DEFAULT '[]', -- smallint
FOREIGN KEY (variant) REFERENCES ammo (id),
FOREIGN KEY (base) REFERENCES ammo (id)
);
CREATE TABLE active_npc_character_skills (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "npc_character_id" TEXT, -- uuid
  "athletics" INTEGER, -- smallint
  "barter" INTEGER, -- smallint
  "bigGuns" INTEGER, -- smallint
  "energyWeapons" INTEGER, -- smallint
  "explosives" INTEGER, -- smallint
  "lockpick" INTEGER, -- smallint
  "medicine" INTEGER, -- smallint
  "meleeWeapons" INTEGER, -- smallint
  "pilot" INTEGER, -- smallint
  "repair" INTEGER, -- smallint
  "science" INTEGER, -- smallint
  "smallGuns" INTEGER, -- smallint
  "sneak" INTEGER, -- smallint
  "speech" INTEGER, -- smallint
  "survival" INTEGER, -- smallint
  "throwing" INTEGER, -- smallint
  "unarmed" INTEGER, -- smallint
FOREIGN KEY (npc_character_id) REFERENCES active_npc_characters (id)
);
CREATE TABLE apparel_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "slot" INTEGER, -- smallint
  "phys_dr" INTEGER, -- smallint
  "enrg_dr" INTEGER, -- smallint
  "rads_dr" INTEGER, -- smallint
  "health" INTEGER, -- smallint
  "effects" TEXT, -- json array of strings
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "skill" INTEGER, -- smallint
FOREIGN KEY (slot) REFERENCES apparel_slots (id),
FOREIGN KEY (skill) REFERENCES skills (id)
);
CREATE TABLE weapon_mod_perks (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "mod_id" INTEGER, -- smallint
  "perk_id" INTEGER, -- smallint
  "rank" INTEGER, -- smallint
FOREIGN KEY (mod_id) REFERENCES weapon_mods (id),
FOREIGN KEY (perk_id) REFERENCES perks (id)
);
CREATE TABLE npc_creatures (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "lvl" INTEGER, -- smallint
  "type" INTEGER, -- smallint
  "keywords" TEXT, -- json array of strings
  "body" INTEGER, -- smallint
  "mind" INTEGER, -- smallint
  "melee" INTEGER, -- smallint
  "guns" INTEGER, -- smallint
  "other" INTEGER, -- smallint
  "defense" INTEGER, -- smallint
  "initiative" INTEGER, -- smallint
  "health" INTEGER, -- smallint
  "phys_dr" INTEGER, -- smallint
  "enrg_dr" INTEGER, -- smallint
  "rads_dr" INTEGER, -- smallint
  "pois_dr" INTEGER, -- smallint
  "attacks" TEXT, -- json array of strings
  "abilities" TEXT, -- json array of strings
  "butcher" TEXT,
  "salvage" TEXT,
  "caps" TEXT,
  "junk" TEXT,
  "inventory" TEXT, sourcebook_id INTEGER REFERENCES sourcebooks (id), xp INTEGER, description TEXT, family TEXT, family_text TEXT, defense_note TEXT, dr_note TEXT, options TEXT, items TEXT, rank TEXT, templates TEXT, -- json array of strings
FOREIGN KEY (type) REFERENCES creature_types (id)
);
CREATE TABLE body_locations (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "alternate_names" TEXT -- json array of strings
);
CREATE TABLE background_consumables (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "background_id" INTEGER, -- smallint
  "consumable_id" INTEGER, -- smallint
  "alt_id" INTEGER, -- smallint
FOREIGN KEY (background_id) REFERENCES backgrounds (id),
FOREIGN KEY (consumable_id) REFERENCES consumables (id),
FOREIGN KEY (alt_id) REFERENCES background_consumables (id)
);
CREATE TABLE weapon_slots (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT
);
CREATE TABLE apparel_mod_perks (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "mod_id" INTEGER, -- smallint
  "perk_id" INTEGER, -- smallint
  "rank" INTEGER, -- smallint
FOREIGN KEY (mod_id) REFERENCES apparel_mods (id),
FOREIGN KEY (perk_id) REFERENCES perks (id)
);
CREATE TABLE dam_effects (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "description" TEXT
);
CREATE TABLE robot_modules (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "eff" TEXT, -- json array of strings
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE weapons (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "type" INTEGER, -- smallint
  "dam" TEXT,
  "dtype" TEXT,
  "rate" INTEGER, -- smallint
  "range" TEXT, -- single char
  "wgt" INTEGER, -- smallint
  "cost" INTEGER, -- smallint
  "rarity" INTEGER, -- smallint
  "ammo" INTEGER, -- smallint
  "sourcebook_id" INTEGER, eff TEXT NOT NULL DEFAULT '[]', -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id),
FOREIGN KEY (ammo) REFERENCES ammo (id),
FOREIGN KEY (type) REFERENCES skills (id)
);
CREATE TABLE apparel_covers (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "apparel_id" INTEGER, -- smallint
  "location_id" INTEGER, -- smallint
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (location_id) REFERENCES body_locations (id)
);
CREATE TABLE "origin_traits" (
	"id"	INTEGER,
	"origin_id"	INTEGER,
	"trait_id"	INTEGER,
	"is_ghoul_trait"	INTEGER,
	PRIMARY KEY("id" AUTOINCREMENT),
	FOREIGN KEY("origin_id") REFERENCES "origins"("id"),
	FOREIGN KEY("trait_id") REFERENCES "traits"("id")
);
CREATE TABLE "backgrounds" (
	"id"	INTEGER,
	"name"	TEXT,
	"description"	TEXT,
	"origin_id"	INTEGER,
	"caps"	INTEGER,
	"misc"	TEXT,
	"trinket"	INTEGER,
	"food"	INTEGER,
	"forage"	INTEGER,
	"bev"	INTEGER,
	"chem"	INTEGER,
	"ammo"	INTEGER,
	"aid"	INTEGER,
	"odd"	INTEGER,
	"outcast"	INTEGER,
	"junk"	INTEGER,
	"sourcebook_id"	INTEGER, trait_id INTEGER REFERENCES traits (id),
	PRIMARY KEY("id" AUTOINCREMENT),
	FOREIGN KEY("origin_id") REFERENCES "origins"("id"),
	FOREIGN KEY("sourcebook_id") REFERENCES "sourcebooks"("id")
);
CREATE TABLE "consumables" (
	"id"	INTEGER,
	"name"	TEXT,
	"type"	INTEGER,
	"heals"	INTEGER,
	"eff"	TEXT,
	"rads"	INTEGER,
	"wgt"	INTEGER,
	"cost"	INTEGER,
	"rarity"	INTEGER,
	"duration"	TEXT,
	"addiction"	INTEGER,
	"sourcebook_id"	INTEGER, addiction_type INTEGER REFERENCES addiction_types (id),
	PRIMARY KEY("id" AUTOINCREMENT),
	FOREIGN KEY("sourcebook_id") REFERENCES "sourcebooks"("id"),
	FOREIGN KEY("type") REFERENCES "consumable_types"("id")
);
CREATE TABLE "characters" (
	"id"	TEXT,
	"player_id"	TEXT,
	"character_name"	TEXT,
	"xp"	INTEGER,
	"origin"	INTEGER,
	"background"	INTEGER,
	"luck_points"	INTEGER,
	"current_health"	INTEGER,
	"rad_points"	INTEGER,
	"head_inj"	INTEGER,
	"la_inj"	INTEGER,
	"ra_inj"	INTEGER,
	"torso_inj"	INTEGER,
	"ll_inj"	INTEGER,
	"rl_inj"	INTEGER,
	"optic_inj"	INTEGER,
	"body_inj"	INTEGER,
	"a1_inj"	INTEGER,
	"a2_inj"	INTEGER,
	"a3_inj"	INTEGER,
	"thrust_inj"	INTEGER,
	"lt_inj"	INTEGER,
	"rt_inj"	INTEGER,
	"wheel_inj"	INTEGER,
	"caps"	INTEGER,
	"hunger"	INTEGER,
	"thirst"	INTEGER,
	"sleep"	INTEGER,
	"exposure"	INTEGER,
	"party_id"	TEXT,
	"misc"	TEXT,
	"junk_c"	INTEGER,
	"junk_u"	INTEGER,
	"junk_r"	INTEGER,
	"notes"	TEXT,
	"version_maj"	INTEGER,
	"version_min"	INTEGER,
	"version_pat"	INTEGER,
	"prerelease"	TEXT,
	"prerelease_ver"	INTEGER, level INTEGER NOT NULL DEFAULT 1, accepted INTEGER NOT NULL DEFAULT 0 CHECK (accepted IN (0, 1)), hunger_fatigue INTEGER DEFAULT 0, thirst_fatigue INTEGER DEFAULT 0, sleep_fatigue INTEGER DEFAULT 0, dehydration INTEGER NOT NULL DEFAULT 0,
	PRIMARY KEY("id"),
	FOREIGN KEY("origin") REFERENCES "origins"("id"),
	FOREIGN KEY("party_id") REFERENCES "parties"("id"),
	FOREIGN KEY("player_id") REFERENCES "players"("id")
);
CREATE TABLE _sqlx_migrations (
    version BIGINT PRIMARY KEY,
    description TEXT NOT NULL,
    installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    success BOOLEAN NOT NULL,
    checksum BLOB NOT NULL,
    execution_time BIGINT NOT NULL
);
CREATE TABLE "character_special" (
  character_id TEXT PRIMARY KEY NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  strength INTEGER NOT NULL,
  perception INTEGER NOT NULL,
  endurance INTEGER NOT NULL,
  charisma INTEGER NOT NULL,
  intelligence INTEGER NOT NULL,
  agility INTEGER NOT NULL,
  luck INTEGER NOT NULL
);
CREATE TABLE character_special_boosts (
  character_id TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  special_id INTEGER NOT NULL REFERENCES special (id),
  gifted INTEGER NOT NULL DEFAULT 0 CHECK (gifted IN (0, 1)),
  training INTEGER NOT NULL DEFAULT 0 CHECK (training >= 0),
  PRIMARY KEY (character_id, special_id)
) WITHOUT ROWID;
CREATE TABLE "character_skills" (
  character_id TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  skill_id INTEGER NOT NULL REFERENCES skills (id),
  ranks INTEGER NOT NULL DEFAULT 0 CHECK (ranks >= 0),
  PRIMARY KEY (character_id, skill_id)
) WITHOUT ROWID;
CREATE TABLE character_skill_tags (
  character_id TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  skill_id INTEGER NOT NULL REFERENCES skills (id),
  source TEXT NOT NULL CHECK (source IN ('base', 'trait', 'perk')),
  PRIMARY KEY (character_id, skill_id)
) WITHOUT ROWID;
CREATE TABLE character_perk_choices (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  character_id TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  perk_id INTEGER NOT NULL REFERENCES perks (id),
  choice TEXT NOT NULL,
  UNIQUE (character_id, perk_id)
);
CREATE TABLE "character_addictions" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "consumable_id" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (consumable_id) REFERENCES consumables (id)
);
CREATE TABLE "character_ammo" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "ammo_id" INTEGER, -- smallint
  "quantity" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
FOREIGN KEY (ammo_id) REFERENCES ammo (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE TABLE "character_apparel" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "apparel_id" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
  "equipped" INTEGER, -- bool
  "legendary" INTEGER, frame_id INTEGER REFERENCES character_apparel (id) ON DELETE SET NULL, health_lost INTEGER DEFAULT 0, -- bool
FOREIGN KEY (apparel_id) REFERENCES apparel (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE TABLE "character_consumables" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "consumable_id" INTEGER, -- smallint
  "quantity" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
FOREIGN KEY (consumable_id) REFERENCES consumables (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE TABLE "character_diseases" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "disease_id" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (disease_id) REFERENCES diseases (id)
);
CREATE TABLE "character_gear" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "gear_id" INTEGER, -- smallint
  "quantity" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
FOREIGN KEY (gear_id) REFERENCES gear (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE TABLE "character_perks" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "perk_id" INTEGER, -- smallint
  "rank" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (perk_id) REFERENCES perks (id)
);
CREATE TABLE "character_powerarmor_frames" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "head" INTEGER, -- smallint
  "la" INTEGER, -- smallint
  "ra" INTEGER, -- smallint
  "torso" INTEGER, -- smallint
  "ll" INTEGER, -- smallint
  "rl" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
  "equipped" INTEGER, -- bool
  "location" TEXT,
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (head) REFERENCES character_powerarmor_pieces (id),
FOREIGN KEY (la) REFERENCES character_powerarmor_pieces (id),
FOREIGN KEY (ra) REFERENCES character_powerarmor_pieces (id),
FOREIGN KEY (torso) REFERENCES character_powerarmor_pieces (id),
FOREIGN KEY (ll) REFERENCES character_powerarmor_pieces (id),
FOREIGN KEY (rl) REFERENCES character_powerarmor_pieces (id)
);
CREATE TABLE "character_powerarmor_pieces" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "piece_id" INTEGER, -- smallint
  "mods_applied" TEXT, -- json array of integers
  "character_id" TEXT, -- uuid
FOREIGN KEY (piece_id) REFERENCES apparel (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE TABLE "character_publications_read" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "publication_id" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (publication_id) REFERENCES consumables (id)
);
CREATE TABLE "character_robot_modules" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "module_id" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
  "equipped" INTEGER, -- bool
FOREIGN KEY (module_id) REFERENCES robot_modules (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE TABLE "character_traits" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "trait_id" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (trait_id) REFERENCES traits (id)
);
CREATE TABLE "character_weapons" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "weapon_id" INTEGER, -- smallint
  "character_id" TEXT, ammo_id INTEGER REFERENCES ammo (id), -- uuid
FOREIGN KEY (weapon_id) REFERENCES weapons (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE TABLE "extended_test_characters" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "test_id" INTEGER, -- smallint
  "character_id" TEXT, -- uuid
FOREIGN KEY (test_id) REFERENCES extended_tests (id),
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE TABLE "flagged_perks" (
	"id"	INTEGER,
	"character_id"	TEXT,
	"perk_id"	INTEGER,
	PRIMARY KEY("id" AUTOINCREMENT),
	FOREIGN KEY("character_id") REFERENCES "characters"("id") ON DELETE CASCADE,
	FOREIGN KEY("perk_id") REFERENCES "perks"("id")
);
CREATE TABLE "party_membership" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "party_id" TEXT, -- uuid
  "character_id" TEXT, -- uuid
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (party_id) REFERENCES parties (id)
);
CREATE TABLE "character_apparel_mods" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_apparel_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
FOREIGN KEY (character_apparel_id) REFERENCES character_apparel (id) ON DELETE CASCADE,
FOREIGN KEY (mod_id) REFERENCES apparel_mods (id)
);
CREATE TABLE "character_armor_legendary" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_apparel_id" INTEGER, -- smallint
  "legendary_id" INTEGER, -- smallint
FOREIGN KEY (character_apparel_id) REFERENCES character_apparel (id) ON DELETE CASCADE,
FOREIGN KEY (legendary_id) REFERENCES armor_legendary (id)
);
CREATE TABLE "character_powerarmor_piece_mods" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "piece_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
FOREIGN KEY (piece_id) REFERENCES character_powerarmor_pieces (id) ON DELETE CASCADE,
FOREIGN KEY (mod_id) REFERENCES apparel_mods (id)
);
CREATE TABLE "character_weapon_legendary" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_weapon_id" INTEGER, -- smallint
  "legendary_id" INTEGER, -- smallint
FOREIGN KEY (character_weapon_id) REFERENCES character_weapons (id) ON DELETE CASCADE,
FOREIGN KEY (legendary_id) REFERENCES weapon_legendary (id)
);
CREATE TABLE "character_weapon_mods" (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_weapon_id" INTEGER, -- smallint
  "mod_id" INTEGER, -- smallint
FOREIGN KEY (character_weapon_id) REFERENCES character_weapons (id) ON DELETE CASCADE,
FOREIGN KEY (mod_id) REFERENCES weapon_mods (id)
);
CREATE TABLE party_sourcebooks (
  party_id TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  sourcebook_id INTEGER NOT NULL REFERENCES sourcebooks (id),
  PRIMARY KEY (party_id, sourcebook_id)
) WITHOUT ROWID;
CREATE TABLE character_skilled_choices (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  character_id TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  first_skill INTEGER NOT NULL REFERENCES skills (id),
  first_amount INTEGER NOT NULL CHECK (first_amount IN (1, 2)),
  second_skill INTEGER REFERENCES skills (id),
  second_amount INTEGER CHECK (second_amount IS NULL OR second_amount = 1)
);
CREATE TABLE character_effects (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT NOT NULL,
  "consumable_id" INTEGER,
  "name" TEXT NOT NULL DEFAULT '',
  "effects" TEXT NOT NULL DEFAULT '[]',
  "duration" TEXT NOT NULL DEFAULT '',
  FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE
);
CREATE TABLE character_carried_weapon_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "mod_id" INTEGER, -- smallint
  "weapon_id" INTEGER, -- smallint, may be NULL
  "quantity" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (mod_id) REFERENCES weapon_mods (id),
FOREIGN KEY (weapon_id) REFERENCES weapons (id)
);
CREATE TABLE character_carried_apparel_mods (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "character_id" TEXT, -- uuid
  "mod_id" INTEGER, -- smallint
  "apparel_id" INTEGER, -- smallint, may be NULL
  "quantity" INTEGER, -- smallint
FOREIGN KEY (character_id) REFERENCES characters (id) ON DELETE CASCADE,
FOREIGN KEY (mod_id) REFERENCES apparel_mods (id),
FOREIGN KEY (apparel_id) REFERENCES apparel (id)
);
CREATE TABLE addiction_types (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "name" TEXT,
  "eff" TEXT,
  "permanent" INTEGER DEFAULT 0, -- bool: cannot be cured
  "sourcebook_id" INTEGER, -- smallint
FOREIGN KEY (sourcebook_id) REFERENCES sourcebooks (id)
);
CREATE TABLE party_npcs (
  "id" TEXT PRIMARY KEY, -- uuid
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "role" TEXT NOT NULL DEFAULT 'npc', -- companion / ally / npc
  "owner_id" TEXT REFERENCES characters (id) ON DELETE SET NULL,
  "draft" TEXT NOT NULL, -- the party's copy of the NPC (NpcDraft JSON)
  "source" TEXT, -- the codex NPC it was copied from
  "current_health" INTEGER,
  "luck_points" INTEGER,
  "injuries" TEXT, -- JSON list of location names
  "notes" TEXT,
  "companion_perks" TEXT, -- JSON list of perk names taken as a companion
  "pending_attributes" INTEGER NOT NULL DEFAULT 0, -- companion level-up points not yet spent
  "pending_skills" INTEGER NOT NULL DEFAULT 0,
  "sort" INTEGER NOT NULL DEFAULT 0
, armor TEXT);
CREATE TABLE npc_reputation (
  "party_npc_id" TEXT NOT NULL REFERENCES party_npcs (id) ON DELETE CASCADE,
  "character_id" TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  "rank" INTEGER NOT NULL DEFAULT 2, -- 0 hostile .. 5 allied
  "negative" INTEGER NOT NULL DEFAULT 0, -- negative influences (each +1 complication range)
  "notes" TEXT,
  PRIMARY KEY (party_npc_id, character_id)
);
CREATE TABLE companion_perks (
  "id" INTEGER PRIMARY KEY,
  "name" TEXT NOT NULL,
  "description" TEXT NOT NULL,
  "sourcebook_id" INTEGER REFERENCES sourcebooks (id)
);
CREATE TABLE robot_parts (
  "id" INTEGER PRIMARY KEY,
  "slot" TEXT NOT NULL, -- torso / legs / head / arm / attachment / mod
  "name" TEXT NOT NULL,
  "complexity" INTEGER NOT NULL,
  "perks" TEXT NOT NULL, -- e.g. "Robotics Expert 2, Science! 1"
  "rarity" TEXT NOT NULL,
  "body" INTEGER,
  "carry_weight" INTEGER,
  "mind" INTEGER,
  "other" INTEGER,
  "melee" INTEGER,
  "guns" INTEGER,
  "note" TEXT, -- abilities given, or (attachments, mods) the crafting skill
  "sourcebook_id" INTEGER REFERENCES sourcebooks (id)
);
CREATE TABLE combat_encounters (
  "id" TEXT PRIMARY KEY, -- uuid
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "round" INTEGER NOT NULL DEFAULT 0, -- 0: not started, or the initiator's turn
  "current" TEXT, -- the combatant whose turn it is
  "initiator" TEXT, -- the combatant who started the fight
  "range_mode" TEXT NOT NULL DEFAULT 'zones', -- zones / pairs
  "ended" INTEGER NOT NULL DEFAULT 0,
  "notes" TEXT,
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
, variable_initiative INTEGER NOT NULL DEFAULT 0, advantage TEXT, haul TEXT);
CREATE TABLE combat_zones (
  "id" TEXT PRIMARY KEY,
  "encounter_id" TEXT NOT NULL REFERENCES combat_encounters (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "sort" INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE combat_combatants (
  "id" TEXT PRIMARY KEY,
  "encounter_id" TEXT NOT NULL REFERENCES combat_encounters (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL, -- character / party_npc / npc
  "character_id" TEXT REFERENCES characters (id) ON DELETE CASCADE,
  "party_npc_id" TEXT REFERENCES party_npcs (id) ON DELETE CASCADE,
  "draft" TEXT, -- npc: the fight's copy (NpcDraft JSON)
  "name" TEXT NOT NULL,
  "initiative" INTEGER NOT NULL DEFAULT 0,
  "tiebreak" INTEGER NOT NULL DEFAULT 0, -- lower goes first among equal initiative
  "follows" TEXT, -- acts on this combatant's turn (companions, allies)
  "zone_id" TEXT REFERENCES combat_zones (id) ON DELETE SET NULL,
  "hit_table" TEXT, -- humanoid / quadruped / flying insect / Mister Handy
  "current_health" INTEGER, -- npc only
  "max_health" INTEGER, -- npc only
  "luck_points" INTEGER, -- npc only
  "injuries" TEXT, -- npc only: JSON list of locations
  "dying" INTEGER NOT NULL DEFAULT 0,
  "dead" INTEGER NOT NULL DEFAULT 0,
  "notes" TEXT,
  "sort" INTEGER NOT NULL DEFAULT 0
, roll INTEGER, vehicle TEXT, grouped INTEGER NOT NULL DEFAULT 0, searched INTEGER NOT NULL DEFAULT 0, rewarded INTEGER NOT NULL DEFAULT 0);
CREATE TABLE combat_zone_distances (
  "encounter_id" TEXT NOT NULL REFERENCES combat_encounters (id) ON DELETE CASCADE,
  "zone_a" TEXT NOT NULL REFERENCES combat_zones (id) ON DELETE CASCADE,
  "zone_b" TEXT NOT NULL REFERENCES combat_zones (id) ON DELETE CASCADE,
  "distance" INTEGER NOT NULL, -- zones apart: 1 adjacent, 2, 3+
  PRIMARY KEY (encounter_id, zone_a, zone_b)
);
CREATE TABLE combat_ranges (
  "encounter_id" TEXT NOT NULL REFERENCES combat_encounters (id) ON DELETE CASCADE,
  "a" TEXT NOT NULL REFERENCES combat_combatants (id) ON DELETE CASCADE,
  "b" TEXT NOT NULL REFERENCES combat_combatants (id) ON DELETE CASCADE,
  "band" INTEGER NOT NULL, -- 0 close, 1 medium, 2 long, 3 extreme
  PRIMARY KEY (encounter_id, a, b)
);
CREATE TABLE extended_test_attempts (
  "id" INTEGER PRIMARY KEY AUTOINCREMENT,
  "test_id" INTEGER NOT NULL REFERENCES extended_tests (id) ON DELETE CASCADE,
  "character_id" TEXT REFERENCES characters (id) ON DELETE SET NULL,
  "who" TEXT NOT NULL,
  "test" TEXT NOT NULL, -- e.g. "PER + Survival"
  "success" INTEGER NOT NULL,
  "dice" INTEGER NOT NULL DEFAULT 0,
  "rolled" INTEGER NOT NULL DEFAULT 0,
  "damage" INTEGER NOT NULL DEFAULT 0, -- after resistance
  "breakthroughs" INTEGER NOT NULL DEFAULT 0,
  "effort_left" INTEGER NOT NULL,
  "ap_spent" INTEGER NOT NULL DEFAULT 0,
  "minutes" INTEGER NOT NULL DEFAULT 0,
  "note" TEXT,
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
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
CREATE TABLE house_rules (
  "id" INTEGER PRIMARY KEY,
  "section" TEXT NOT NULL, -- fallout_core::rules::Section::key
  "about" TEXT, -- the official rule this one changes, if any
  "title" TEXT NOT NULL,
  "text" TEXT NOT NULL
);
CREATE TABLE page_refs (
    kind TEXT NOT NULL,
    item_id TEXT NOT NULL,
    sourcebook_id INTEGER NOT NULL,
    page INTEGER NOT NULL,
    PRIMARY KEY (kind, item_id)
);
CREATE TABLE loot_tables (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    sourcebook_id INTEGER NOT NULL,
    page INTEGER,
    dice TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    sort INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE loot_rows (
    id INTEGER PRIMARY KEY,
    table_id TEXT NOT NULL REFERENCES loot_tables(id) ON DELETE CASCADE,
    low INTEGER NOT NULL,
    high INTEGER NOT NULL,
    kind TEXT NOT NULL,
    item_id INTEGER,
    quantity TEXT NOT NULL DEFAULT '',
    label TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    mods TEXT NOT NULL DEFAULT '[]',
    one_of INTEGER NOT NULL DEFAULT 0,
    target TEXT
);
CREATE TABLE recipes (
  "id" INTEGER PRIMARY KEY,
  "name" TEXT NOT NULL,
  "station" TEXT NOT NULL, -- armor / power / weapons / chemistry / cooking / robot
  "category" TEXT NOT NULL,
  "kind" TEXT NOT NULL, -- the table of what it makes: weapon_mods, apparel_mods, consumables, ammo, weapons, apparel, robot_modules, robot_parts
  "item_id" INTEGER NOT NULL,
  "complexity" INTEGER NOT NULL,
  "skill_id" INTEGER NOT NULL REFERENCES skills (id),
  "rarity" INTEGER NOT NULL, -- 0 common, 1 uncommon (perks), 2 rare (found or taught)
  "taught" INTEGER NOT NULL DEFAULT 0, -- rare, but taking the perk teaches it
  "fits" INTEGER, -- only for this weapon, when the same mod has a recipe for each
  "sourcebook_id" INTEGER REFERENCES sourcebooks (id),
  "page" INTEGER,
  "note" TEXT NOT NULL DEFAULT ''
);
CREATE TABLE recipe_perks (
  "recipe_id" INTEGER NOT NULL REFERENCES recipes (id) ON DELETE CASCADE,
  "perk_id" INTEGER NOT NULL REFERENCES perks (id),
  "rank" INTEGER NOT NULL,
  PRIMARY KEY (recipe_id, perk_id)
);
CREATE TABLE recipe_ingredients (
  "id" INTEGER PRIMARY KEY,
  "recipe_id" INTEGER NOT NULL REFERENCES recipes (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL, -- common, uncommon, rare, consumables, ammo, named (no item in the app)
  "item_id" INTEGER,
  "label" TEXT NOT NULL DEFAULT '',
  "quantity" INTEGER NOT NULL
);
CREATE TABLE character_recipes (
  "character_id" TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  "recipe_id" INTEGER NOT NULL REFERENCES recipes (id) ON DELETE CASCADE,
  PRIMARY KEY (character_id, recipe_id)
);
CREATE TABLE stores (
  "id" TEXT PRIMARY KEY, -- uuid
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "keeper" TEXT NOT NULL DEFAULT '',
  "kind" TEXT NOT NULL, -- general / armor / weapons / food / clothing / medical
  "size" INTEGER NOT NULL, -- 0 traveling merchant, 1 stand, 2 shop, 3 emporium
  "office" INTEGER NOT NULL DEFAULT 0, -- Settler's Guide p. 49: counts as one Income higher
  "max_rarity" INTEGER NOT NULL,
  "caps" INTEGER NOT NULL DEFAULT 0,
  "price_percent" INTEGER NOT NULL DEFAULT 100,
  "notes" TEXT NOT NULL DEFAULT '',
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
, "visible" INTEGER NOT NULL DEFAULT 0, "free" INTEGER NOT NULL DEFAULT 0, "haggle_target" INTEGER NOT NULL DEFAULT 13, "haggle_critical" INTEGER NOT NULL DEFAULT 1, "master_trader" INTEGER NOT NULL DEFAULT 1, "rev" INTEGER NOT NULL DEFAULT 0, "keeper_npc" TEXT);
CREATE TABLE store_stock (
  "id" INTEGER PRIMARY KEY,
  "store_id" TEXT NOT NULL REFERENCES stores (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL, -- the table item_id is in, or materials (item_id 0-2), text
  "item_id" INTEGER,
  "label" TEXT NOT NULL DEFAULT '', -- text: what it is
  "mods" TEXT NOT NULL DEFAULT '[]', -- weapon_mods ids on it
  "for_item" INTEGER, -- a loose mod: what it's made for
  "quantity" INTEGER NOT NULL,
  "price" INTEGER, -- each; none: the book's, with the store's percentage
  "special" INTEGER NOT NULL DEFAULT 0 -- from an availability roll
);
CREATE TABLE encounter_tables (
  "id" TEXT PRIMARY KEY,
  "name" TEXT NOT NULL,
  "category" TEXT NOT NULL, -- travel / camp / places / complications
  "sourcebook_id" INTEGER NOT NULL, -- 100: the GM's Toolkit, which has no items of its own
  "page" INTEGER,
  "dice" TEXT NOT NULL, -- 1d20, or deck: 52 cards, ace to king of clubs, hearts, spades, diamonds
  "note" TEXT NOT NULL DEFAULT '',
  "sort" INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE encounter_rows (
  "id" INTEGER PRIMARY KEY,
  "table_id" TEXT NOT NULL REFERENCES encounter_tables (id) ON DELETE CASCADE,
  "low" INTEGER NOT NULL,
  "high" INTEGER NOT NULL,
  "title" TEXT NOT NULL,
  "text" TEXT NOT NULL DEFAULT '',
  -- json: [{"npcs": [[kind, id], ...], "count", "friendly"}], the first NPC unless
  -- another is picked. count: dice, "pcs" / "pcs+1" / "3xpcs", or with a ~ our own
  -- number where the book gives none ("~fit": enough for an average fight)
  "who" TEXT NOT NULL DEFAULT '[]',
  "target" TEXT, -- roll on this table next
  "times" INTEGER NOT NULL DEFAULT 1, -- how often
  "repeats" INTEGER NOT NULL DEFAULT 0 -- the same result twice stands (animosity)
);
CREATE TABLE encounter_decks (
  "party_id" TEXT PRIMARY KEY REFERENCES parties (id) ON DELETE CASCADE,
  "out" TEXT NOT NULL DEFAULT '[]' -- json: card numbers
);
CREATE TABLE locations (
  "id" TEXT PRIMARY KEY, -- uuid; a short name for the books'
  "party_id" TEXT REFERENCES parties (id) ON DELETE CASCADE,
  "parent" TEXT REFERENCES locations (id) ON DELETE CASCADE, -- the place this one is inside
  "sourcebook_id" INTEGER,
  "page" INTEGER,
  "sort" INTEGER NOT NULL DEFAULT 0,
  "name" TEXT NOT NULL,
  "category" TEXT NOT NULL, -- residential / commercial / industry / medical / agriculture / military / other
  "scale" INTEGER NOT NULL, -- 0 tiny, 1 small, 2 average, 3 large
  "degree" INTEGER NOT NULL, -- 0 untouched, 1 partly, 2 mostly, 3 heavily searched
  "level" INTEGER NOT NULL, -- 0 in the books': the party's
  "minutes" INTEGER, -- a search takes this long; none: by its scale
  "difficulty" INTEGER, -- none: by its degree
  "complication" INTEGER NOT NULL DEFAULT 20, -- complications from this number up
  "about" TEXT NOT NULL DEFAULT '',
  -- json: [{"table": a loot table (or "weapons": any of the three), "label", "min",
  -- "max", "taken", "quantity": instead of the table's, "items": what's there
  -- instead of rolling}]
  "lines" TEXT NOT NULL DEFAULT '[]',
  -- json: [{"kind": inhabitants / obstacle / hazard, "title", "text", "who", "dice",
  -- "every": minutes, "done"}]
  "problems" TEXT NOT NULL DEFAULT '[]',
  "searches" INTEGER NOT NULL DEFAULT 0,
  "closed" INTEGER NOT NULL DEFAULT 0, -- nothing more to find
  "haul" TEXT NOT NULL DEFAULT '[]', -- json: found, and who has it
  "created" TEXT NOT NULL DEFAULT (datetime('now')),
  "map_page" INTEGER
);
CREATE TABLE settlements (
  "id" TEXT PRIMARY KEY, -- uuid; its stockpile is the store with the same id
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "visible" INTEGER NOT NULL DEFAULT 1, -- players in a hosted game see it
  "state" TEXT NOT NULL, -- json: fallout_core::settlement::Settlement
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE factions (
  "id" TEXT PRIMARY KEY, -- uuid
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "name" TEXT NOT NULL,
  "visible" INTEGER NOT NULL DEFAULT 1, -- players in a hosted game see it
  "state" TEXT NOT NULL, -- json: fallout_core::faction::Faction
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE vehicles (
  "id" TEXT PRIMARY KEY, -- uuid; a short name for the books'
  "sourcebook_id" INTEGER NOT NULL REFERENCES sourcebooks (id),
  "page" INTEGER, -- printed page; none for the player's own
  "sort" INTEGER NOT NULL DEFAULT 0,
  "name" TEXT NOT NULL,
  "data" TEXT NOT NULL -- json: fallout_core::vehicle::Vehicle
);
CREATE TABLE vehicle_mods (
  "id" TEXT PRIMARY KEY, -- uuid; a short name for the books'
  "sourcebook_id" INTEGER NOT NULL REFERENCES sourcebooks (id),
  "page" INTEGER,
  "sort" INTEGER NOT NULL DEFAULT 0,
  "name" TEXT NOT NULL,
  "data" TEXT NOT NULL -- json: fallout_core::vehicle::Mod
);
CREATE TABLE party_vehicles (
  "id" TEXT PRIMARY KEY, -- uuid; its trunk is the store with the same id
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "owner_id" TEXT REFERENCES characters (id) ON DELETE SET NULL, -- none: the party's
  "name" TEXT NOT NULL,
  "visible" INTEGER NOT NULL DEFAULT 1, -- players in a hosted game see it
  "state" TEXT NOT NULL, -- json: fallout_core::vehicle::Owned
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE character_materials (
  "character_id" TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  "material" TEXT NOT NULL, -- fallout_core::junk::Material::name
  "quantity" INTEGER NOT NULL,
  PRIMARY KEY (character_id, material)
);
CREATE TABLE recipe_materials (
  "recipe_id" INTEGER NOT NULL,
  "material" TEXT NOT NULL, -- by name, as in character_materials
  "quantity" INTEGER NOT NULL CHECK (quantity > 0),
  PRIMARY KEY (recipe_id, material)
);
CREATE TABLE travels (
  "id" TEXT PRIMARY KEY,
  "party_id" TEXT NOT NULL REFERENCES parties (id) ON DELETE CASCADE,
  "kind" TEXT NOT NULL CHECK (kind IN ('journey', 'camp')),
  "state" TEXT NOT NULL,
  "created" TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_character_addictions_character_id ON "character_addictions" (character_id);
CREATE INDEX idx_character_ammo_character_id ON "character_ammo" (character_id);
CREATE INDEX idx_character_apparel_character_id ON "character_apparel" (character_id);
CREATE INDEX idx_character_consumables_character_id ON "character_consumables" (character_id);
CREATE INDEX idx_character_diseases_character_id ON "character_diseases" (character_id);
CREATE INDEX idx_character_gear_character_id ON "character_gear" (character_id);
CREATE INDEX idx_character_perks_character_id ON "character_perks" (character_id);
CREATE INDEX idx_character_powerarmor_frames_character_id ON "character_powerarmor_frames" (character_id);
CREATE INDEX idx_character_powerarmor_pieces_character_id ON "character_powerarmor_pieces" (character_id);
CREATE INDEX idx_character_publications_read_character_id ON "character_publications_read" (character_id);
CREATE INDEX idx_character_robot_modules_character_id ON "character_robot_modules" (character_id);
CREATE INDEX idx_character_traits_character_id ON "character_traits" (character_id);
CREATE INDEX idx_character_weapons_character_id ON "character_weapons" (character_id);
CREATE INDEX idx_extended_test_characters_character_id ON "extended_test_characters" (character_id);
CREATE INDEX idx_flagged_perks_character_id ON "flagged_perks" (character_id);
CREATE INDEX idx_party_membership_character_id ON "party_membership" (character_id);
CREATE INDEX idx_character_skilled_choices_character_id
  ON character_skilled_choices (character_id);
CREATE INDEX character_effects_character ON character_effects (character_id);
CREATE INDEX party_npcs_party ON party_npcs (party_id);
CREATE INDEX encounters_party ON combat_encounters (party_id);
CREATE INDEX combat_combatants_encounter ON combat_combatants (encounter_id);
CREATE INDEX idx_loot_rows_table ON loot_rows(table_id, low);
CREATE INDEX idx_recipe_ingredients_recipe ON recipe_ingredients (recipe_id);
CREATE INDEX idx_stores_party ON stores (party_id);
CREATE INDEX idx_store_stock_store ON store_stock (store_id);
CREATE INDEX idx_encounter_rows_table ON encounter_rows (table_id);
CREATE INDEX idx_locations_party ON locations (party_id);
CREATE INDEX idx_locations_parent ON locations (parent);
CREATE INDEX idx_settlements_party ON settlements (party_id);
CREATE INDEX idx_factions_party ON factions (party_id);
CREATE INDEX idx_travels_party ON travels (party_id);
CREATE TRIGGER players_keep_default BEFORE DELETE ON players
WHEN OLD.id = '00000000-0000-0000-0000-000000000000'
BEGIN SELECT RAISE(ABORT, 'the default player cannot be deleted'); END;
CREATE TRIGGER players_hand_over_characters BEFORE DELETE ON players
BEGIN
  UPDATE characters SET player_id = '00000000-0000-0000-0000-000000000000'
  WHERE player_id = OLD.id;
END;
CREATE TRIGGER parties_keep_default BEFORE DELETE ON parties
WHEN OLD.id = '00000000-0000-0000-0000-000000000000'
BEGIN SELECT RAISE(ABORT, 'the default party cannot be deleted'); END;
CREATE TRIGGER parties_hand_over_characters BEFORE DELETE ON parties
BEGIN
  UPDATE characters SET party_id = '00000000-0000-0000-0000-000000000000'
  WHERE party_id = OLD.id;
  DELETE FROM party_membership WHERE party_id = OLD.id;
END;
INSERT INTO _sqlx_migrations VALUES(1,'normalize character data','2026-12-09 20:31:59',1,x'B147BDD34BF56A247F5F2332E9CB7747A5D85991A05C71FF6EF5A1C34813BAA9A51B8FB74F5B4501C4B41F7D72568887',0);
INSERT INTO _sqlx_migrations VALUES(2,'defaults and party sourcebooks','2026-12-09 20:31:59',1,x'BBDA038998141BEBE94DA24D6F3D78E0AB594B963E099C4A176E4944E2EDFFCED558A0A3138F4AF1D94DDFC7929106FF',0);
INSERT INTO _sqlx_migrations VALUES(3,'skilled choices','2026-12-10 14:17:36',1,x'8A1327F1E33726932FE6A9332CD35ACFAC643500ED47752AA29BD0AE6E636FB8953F93C2BDEA874D0970C5BFF75D907B',0);
INSERT INTO _sqlx_migrations VALUES(4,'accepted','2026-12-11 15:04:35',1,x'E8EC5BE35645FA6A0DF820F2EE7B580843CE0055686B289A71A500729167F67CD59E9F6879B3C34E026E1C742D6BDBE9',0);
INSERT INTO _sqlx_migrations VALUES(5,'active effects','2026-12-19 19:32:14',1,x'954150CA4D556864B742ADFF4C6BC073FE53B229709D1B06819C8DEE5A4558359B2CECBFF3348279EC1C1C3F8DB4E36A',0);
INSERT INTO _sqlx_migrations VALUES(6,'new vegas 45 70','2026-12-19 19:32:14',1,x'732499204A3EEB0952C1C02555AE0A1C3A223386FAAE4FAC296B05C3D6E6EAC83164DA58B1022696850FD33AB99F4343',0);
INSERT INTO _sqlx_migrations VALUES(7,'new vegas small guns','2026-12-19 19:32:14',1,x'84671637E629E2046D426343E3516F2B9D4032BDE615A7426151B0438D5DA3F93DB7E3BD0CE1771EAA8E3FCE1F65A676',0);
INSERT INTO _sqlx_migrations VALUES(8,'new vegas energy weapons','2026-12-19 19:32:14',1,x'BC155DF8E0696BA0F01CCC5E1F2AB3B5570EA94B4215229DF5F4971208CF9185B0A9043C8E10F78F039667F92E96899C',0);
INSERT INTO _sqlx_migrations VALUES(9,'fix mod perk ids','2026-12-19 19:32:14',1,x'B6DBC81D0A994418985EB60BFCBD1F429F8BF96423DE25711B8B1FF950CFBBCBC8C5D5DEDB671335C107FCC7FD3F209B',0);
INSERT INTO _sqlx_migrations VALUES(10,'new vegas big guns melee','2026-12-19 19:32:14',1,x'A5E69B1257102C0F94369494A88A58EBFDD9C97FF1FDA834BBD171AF303666D7B6F520F6A6323CDAA135EFBCDEE60065',0);
INSERT INTO _sqlx_migrations VALUES(11,'new vegas apparel','2026-12-19 19:32:14',1,x'95535972B998FC21EF68CAB689947B43904D1055056171F33BD251AD242D342B451923AB90B439E0FE6D966C212F85A1',0);
INSERT INTO _sqlx_migrations VALUES(12,'new vegas backgrounds','2026-12-19 19:32:14',1,x'22A4DD4052AD97C78CFE8D076C032533F770452A8190FFF8C5796C2BE2AB370D2FEF8062EA18DF33EA6546D49B14A265',0);
INSERT INTO _sqlx_migrations VALUES(13,'new vegas pack items','2026-12-19 19:32:14',1,x'8EB49537181343BBC83395DAA84C66E8837C2EB31BE658A7EFAE50FCD9743112959218C030AFA86F696A4B00543D8B71',0);
INSERT INTO _sqlx_migrations VALUES(14,'new vegas unique loot','2026-12-19 19:32:14',1,x'7E7851562066D24ACDC38CD6FD7E6C98C7658BBE60786210A1F7387CE0E6339D9DE3C1784368C35847062CB07449A1A1',0);
INSERT INTO _sqlx_migrations VALUES(15,'royal flush','2026-12-19 19:32:14',1,x'A91B6A6F76E21FE9FA240478ED6B977E0EE3C8A18E05D5D5CCDC533922E1E1167960A4DE0DA7B8F3E2CD811F93B23B92',0);
INSERT INTO _sqlx_migrations VALUES(16,'laser rifle two mods','2026-12-19 19:32:14',1,x'F18D39F3B1B1DDFC2A912AE24537CCB452A1C121C368D38849739FBA0571AC655316047E573784855BAFBCF80E1FEF01',0);
INSERT INTO _sqlx_migrations VALUES(17,'carried mods','2026-12-19 19:32:14',1,x'0BD32B35E83E7BB952CED11545915F13B9A32EAB9C5C31B46E5254C64E6E2B9CC64BBEEE6B38D1BBB2C7710683922AE5',0);
INSERT INTO _sqlx_migrations VALUES(18,'data fixes','2026-12-21 20:51:35',1,x'BE6EDEC5C5E67D1D83B357D5A8279FBDB4802B6EA711ECDF68F258E91BC2DEE09EF07954B39A3A27C1BA35BAA245A59D',0);
INSERT INTO _sqlx_migrations VALUES(19,'book fixes','2026-12-21 20:51:35',1,x'597E7482E37F9F60B616AA8781279638736D832AC514F2D75398DFCC08032384D5653DA7C5518E8EF8BD9C1C8361049B',0);
INSERT INTO _sqlx_migrations VALUES(20,'targeting','2026-12-21 20:51:35',1,x'A98314710A55DCBCFE3B5FE7B8602AC43E67761CF13724F751C7A51502985303C07509B47D6D38C13F8ABA35D998E3CD',0);
INSERT INTO _sqlx_migrations VALUES(21,'fatigue','2026-12-21 20:51:35',1,x'3AF43FBBA9F11D87E78F9B0F0EEB46CB4C8E3DE0310F3B521E98AD19CB919D6C8E99388D9BE9722B9E934C4146C690C4',0);
INSERT INTO _sqlx_migrations VALUES(22,'addictions','2026-12-21 20:51:35',1,x'0BCC671105D5E5AC26C294F77FFB2108CD2946288CCED819654A4BE552180F19BD5ACF1D8909C5016C5D40C2FCAD0C6E',0);
INSERT INTO _sqlx_migrations VALUES(23,'power armor','2026-12-21 20:51:35',1,x'C602E47459E8E82F45A4DD68FD4BDC64B64416D7A574B125FD5286860AF9476D4A7143E69332124D3BDD0135AD59087C',0);
INSERT INTO _sqlx_migrations VALUES(24,'alcohol','2026-12-21 20:51:35',1,x'6C363B813B942CADE342FE8F28E1F8CBCA35D42C55B8EC3198D47E85A2A493289A8FDA3B8422DD35065A95F7C357577C',0);
INSERT INTO _sqlx_migrations VALUES(25,'armor health','2026-12-21 20:51:35',1,x'DED74AC1C6D39F6960B97063CC68DC2E9E3415B228840793DD29D12A3C8F7555B8CE1DEFE2E2C123CCDD210AB33C99F4',0);
INSERT INTO _sqlx_migrations VALUES(26,'core creatures','2026-12-21 20:51:35',1,x'B32174F85B5F9BD0D81885417AE48F815A7154390DE9F8F3A792F5F53C7B6ECF600A9A8FE4D85953F136211C45829E39',0);
INSERT INTO _sqlx_migrations VALUES(27,'core robots mutants','2026-12-21 20:51:35',1,x'7117C6DFE5F99FF16B5F4C097DB6D6D08552863D957CA7C3D3B1262062A9331D3B25918EF3A82D8FE1D8152DE2254933',0);
INSERT INTO _sqlx_migrations VALUES(28,'core factions','2026-12-21 20:51:35',1,x'0882EE75DB9D147EEB94422FACA773FB78AC9BEDAEFD3B1E50AA3530B26F38491C6ACBD682BD8A6540B9D0E1F7DD5125',0);
INSERT INTO _sqlx_migrations VALUES(29,'core wastelanders','2026-12-21 20:51:35',1,x'AD2B8E8F81C3563EA9F05342EB81B10E277341C237B036F1D655511C421C992AEB5A8BCFD3A16F6CE73E3D04FB84E9ED',0);
INSERT INTO _sqlx_migrations VALUES(30,'settlers npcs','2026-12-21 20:51:35',1,x'336E82CB64F22884D74D9B2942C2F6E622D779982A180A9ADD25F3CBBCEEA405045B886D8A8DDB4314A6F0F32A305AD9',0);
INSERT INTO _sqlx_migrations VALUES(31,'settlers npcs 2','2026-12-21 20:51:35',1,x'1C5546799C78F208B8AA10C71DA6C507F03C3CEDE0CFAA1DA0A156A4AA8E9C6B5D10A4EDE86E31E722A526516CA911C3',0);
INSERT INTO _sqlx_migrations VALUES(32,'wanderers creatures','2026-12-21 20:51:35',1,x'1126B5FC99E90FD6E7E806F463C198C49F9BE681D54AD029B86472B1AF98BF1CF14756CD7E1A08145668A9D5C177CDDF',0);
INSERT INTO _sqlx_migrations VALUES(33,'wanderers npcs 2','2026-12-21 20:51:35',1,x'C63CBF3930798D6F9483D925C2DEAF80D07B83778683009B037D8A03875A3B22CDB435F4893D78E7E02CBC534A2D8CC0',0);
INSERT INTO _sqlx_migrations VALUES(34,'wanderers npcs 3','2026-12-21 20:51:35',1,x'F14DDF4C4646E86830AFB48C6475992B430EEB6A005756D71F374DAAF352263E7362710B2A279CA05EC9563510FEE2F8',0);
INSERT INTO _sqlx_migrations VALUES(35,'wanderers npcs 4','2026-12-21 20:51:35',1,x'551981872C8C5058545DA09F37ACB372212D9AD7626F6DC02358129967F48379D052575CA557F6BE3EACE77DB2E6A9DA',0);
INSERT INTO _sqlx_migrations VALUES(36,'atom npcs','2026-12-21 20:51:35',1,x'E6A822753488F6BCF049D755212DBA941017F41EAD2FBE79628DE70FB538EA4819A501AEB8F16404FB08305C21287042',0);
INSERT INTO _sqlx_migrations VALUES(37,'atom npcs 2','2026-12-21 20:51:35',1,x'656A46D941DFF582E2A38C80369022B574E1585C8730060EEDB350017BCD5A28DA112A32D4F8A04C2E70081A2E57788B',0);
INSERT INTO _sqlx_migrations VALUES(38,'atom npcs 3','2026-12-21 20:51:35',1,x'C39FDBA75A53D9F7505462195E7425356084D0BCB2E9086019FE4DBFD8D4D2391AA910650F8C0319D575A0750D441E70',0);
INSERT INTO _sqlx_migrations VALUES(39,'new vegas npcs','2026-12-21 20:51:35',1,x'E05C4FB1BB16D718E6F04F098092B8E0D71FFF3A8C4157969057088BB1448B679DF14F5CD8EFFD7E4DD7E44004990A14',0);
INSERT INTO _sqlx_migrations VALUES(40,'new vegas npcs 2','2026-12-21 20:51:35',1,x'D4F2579981D0CC11FF91B0B41F230B2672C49D14A833D354304CF919B0552F5EECA42748F4B566DB6FC6E853395F37E5',0);
INSERT INTO _sqlx_migrations VALUES(41,'royal flush npcs','2026-12-21 20:51:35',1,x'322A191FFBC30E9AEE5A35FA08FF3B80702ED6CFB5FD2CC231FAE6E4E68A144A47493564109228A083C07A8AD2068A5E',0);
INSERT INTO _sqlx_migrations VALUES(42,'royal flush npcs 2','2026-12-21 20:51:35',1,x'FF460A77110A44937944EF211E479CFF513CF896CC2957D68125801ACE367CE9C22AD45933378FF95B681369F83B375F',0);
INSERT INTO _sqlx_migrations VALUES(43,'starter set npcs','2026-12-21 20:51:35',1,x'4962C5E095E5AD8001002E4624488E78FF30E4735910978582840F0A1DD6EF1F9890B54F3212BD2A51FAC885CF032706',0);
INSERT INTO _sqlx_migrations VALUES(44,'npc templates','2026-12-21 20:51:35',1,x'4767F03AB0C91EE5842F96BEBA14D65B80956AC5B1F696BE227904FD611B40D285656E19C39F087BDE14BB2BAA60A827',0);
INSERT INTO _sqlx_migrations VALUES(45,'party npcs','2026-12-21 20:51:35',1,x'9333AD94EFDEB3F140C10A1EBD46555EA702FE8A1D26D244051597A56A67D1DC4DC97246A2ED3752BD7D35D6246CB570',0);
INSERT INTO _sqlx_migrations VALUES(46,'encounters','2026-12-21 20:51:35',1,x'CA08077C863EA457F9A4781C11091CC8DE4116B35B7854BCE604646C570DFE1BB767E4766A8C4B3EE9E15C4DCEA3C4F2',0);
INSERT INTO _sqlx_migrations VALUES(47,'extended tests','2026-12-21 20:51:35',1,x'55E64D89E4ED5B5EEFF4AF8041AE60008F33A795CAB842F223239FDFF1DCA6F9005BCB5BF10EAE43F0550E3124ED9F52',0);
INSERT INTO _sqlx_migrations VALUES(48,'remote links','2026-12-21 20:51:35',1,x'1DBF6903D05E0AEDCFA7F179B3AE8A615D0E3CC232F1AFAAFC6E8B8D696F7189D02CFAAFFE951D33EEF635B01C3B3287',0);
INSERT INTO _sqlx_migrations VALUES(49,'house rules','2026-12-21 20:51:35',1,x'00F91B59125D48CB3BF51BD0BC60B5A5FF62CC915415537EC63C34B427F4FF5D82B4660A45CCAAAB13B67541330C9263',0);
INSERT INTO _sqlx_migrations VALUES(50,'page refs','2026-12-21 22:29:12',1,x'4D54663D4182AB949D0A91DC666805A4BDCB9A99EE65FAFC59C0EF05D9DD9A345D31D2521E2555AE5A2082F9F445CE30',0);
INSERT INTO _sqlx_migrations VALUES(51,'loot tables','2026-12-21 23:09:23',1,x'4997D424974C97C47434F9CACA402070450CC3A3D8BE63881710355D6FDEA08B9BCA068A28BB23A57530EA971BE89F0D',0);
INSERT INTO _sqlx_migrations VALUES(52,'scrounger notes','2026-12-21 23:09:23',1,x'E3C43BA34DDD823F29A9F211F5773F4E489B49AF1A01283A88BA92AD690BB2B87A3CECF97DB86CD99CE636456AEC418D',0);
INSERT INTO _sqlx_migrations VALUES(53,'recipes','2026-12-22 20:56:46',1,x'44C0CD34B49ABA07A4A4617881054D84772DC054F3BB804AC7F3D64EA345DB83A625B896577040CBCB347E5B01598D92',0);
INSERT INTO _sqlx_migrations VALUES(54,'stores','2026-12-22 20:56:46',1,x'AB51846085C5B1E2BE2A40F536460039351054AE2CDF2F8BDEF9F119B0998102573316CB913F35781167DECD0F11A6EB',0);
INSERT INTO _sqlx_migrations VALUES(55,'store trading','2026-12-22 20:56:46',1,x'FA25B078EDCBE5BD9B56B20993C002489EA95A1E275042EF8CCB5B67FE19CAFF54DF05E83490F7A95E80242CE4AE639F',0);
INSERT INTO _sqlx_migrations VALUES(56,'encounter tables','2026-12-22 20:56:46',1,x'E244FA7738E987A16FEEB5826F0820A843003CC19F20C25C38EF48F6EF4CF595878D175D0CCA38D49F589EC5E536F474',0);
INSERT INTO _sqlx_migrations VALUES(57,'locations','2026-12-22 20:56:46',1,x'DFFC4450A9F0C59AD42AF9564D5AADB26F5A0322D4FCCFDD971B0D019DE29CE5E120E9B67D62A79152DD34004AD1F60E',0);
INSERT INTO _sqlx_migrations VALUES(58,'settlements','2026-12-22 20:56:46',1,x'B26FF02F244F0FFD68080C943FE8A39EF8E81A2056EF7706D9231F12046710CEBC7A1F9D28DCC313651629D36D4FDF24',0);
INSERT INTO _sqlx_migrations VALUES(59,'factions','2026-12-22 20:56:46',1,x'1938255666F96FB5A89AD062D75E7D95155E4C072FB90726DE97536C1551E46C564551C6FD728CC5CD624DB47FE1CB76',0);
INSERT INTO _sqlx_migrations VALUES(60,'ammo effects','2026-12-22 20:56:46',1,x'40EB858E8326E77B98B75342E0AB7ACC27164B8F9093471748C86E78A2A1A767F2B8A7ADE837156C5C6A52DBEF8CDD7E',0);
INSERT INTO _sqlx_migrations VALUES(61,'store keepers','2026-12-22 20:56:46',1,x'F136477BB8D593281216A5804EF175E5C69504742A6526DC37630E4FE97A5AE83AC5AF280DB3705C6B323D83B0621C06',0);
INSERT INTO _sqlx_migrations VALUES(62,'background molotov','2026-12-22 20:56:46',1,x'E1321C98C49E3C337625E690081A433AF8344B1E08AF587C47BFA2A3AAABECAC9DDFD52845F2E5873E17E764126096AD',0);
INSERT INTO _sqlx_migrations VALUES(63,'custom ammo','2026-12-22 20:56:46',1,x'F5CF8EAD1F01EF08B07D345C5B14BC941ADF56D21366C9ABE4DD35CD9952B3152801A14DD7B3C3A7D8966379D1C00752',0);
INSERT INTO _sqlx_migrations VALUES(64,'pulse ammo','2026-12-22 20:56:46',1,x'1307D70E527EF662B1EBD96E5D1170D556E89EB98576C3491DAD6DD4DB0ECB75B7B799356C6D6B167FE96AC2F35D963D',0);
INSERT INTO _sqlx_migrations VALUES(65,'vehicles','2026-12-22 20:56:46',1,x'CE7A66222501B94BD0ACA2CFCD7C38D5A4BAD0F69D81111296A5F8E2502024592C2633B7944C17F279151FF6AF02B6FB',0);
INSERT INTO _sqlx_migrations VALUES(66,'party vehicles','2026-12-22 20:56:46',1,x'FB0CE2BF0D57C9AAB9F8E84314FB0C2DCD530A295C4A262BFABA56B77CBB33512D52A37B60CE565BE09B250016DB85C4',0);
INSERT INTO _sqlx_migrations VALUES(67,'specific junk','2026-12-22 20:56:46',1,x'FE9AFCB0D09B80307F69A6F35100E0767746FA81E419E300051E00753767038E1711D59DCD06AE888005CBB5F88E2AB8',0);
INSERT INTO _sqlx_migrations VALUES(68,'recipe materials','2026-12-22 21:09:57',1,x'DB43946EADD3A8894EE410467CC3CF4FE9B71D96C1E2CC05D2A4E4B448EE4A7E55BAD0E36D089F4EE309AB946C54E838',0);
INSERT INTO _sqlx_migrations VALUES(69,'companions','2026-12-22 21:48:42',1,x'86E56616E43FB17CADDC6093581A60E9D095E2846F94729779DFEA39908D08A5773D2AB033711218F4CB058D9F7B62DE',0);
INSERT INTO _sqlx_migrations VALUES(70,'after the fight','2026-12-22 22:04:06',1,x'6D01DD87EAC39E659E43B50C046B77B2937C3CE45B0A6AE21C4186859EF331E6E7FC1E26072123476A15312FE3C337A3',0);
INSERT INTO _sqlx_migrations VALUES(71,'on the road','2026-12-22 22:44:30',1,x'FFA036EC923E6BD4AC802D80A78F105E70C4C96F372BDBBDD96A4E7966F17F7B605E34453826D0C9AED9264594799748',0);
INSERT INTO _sqlx_migrations VALUES(72,'ore','2026-12-22 23:02:55',1,x'9D3A4080F247C0A2ED7B796443D417D97AF6B3B85C91E368C41E5F2A5EA312D1521EBA5A5E99B20C703856A186CA4AF7',0);
INSERT INTO _sqlx_migrations VALUES(73,'npc packs','2026-12-23 12:00:00',1,x'0AA9FDEF723261C94DC72AD79BB127EE107FAF73421E846BD7610B635A548EF6FF679110EB739E5E14A38FCED9FEB659',0);
INSERT INTO _sqlx_migrations VALUES(74,'npc pack places','2026-12-23 12:00:00',1,x'036D75C555302F87350A3D842BE67417E12C5BA1C9027FD24EC7AD27E204614CE430827AB7D228138A897F8F3C4D24F5',0);
INSERT INTO _sqlx_migrations VALUES(75,'quest books','2026-12-23 12:00:00',1,x'DBDCF0FEE3D74A70C320DB4760674E408FF2DAF4D75A09B686AB23F89B0F5100BF6AB3946026DEA382C2E21C87C0033D',0);
INSERT INTO _sqlx_migrations VALUES(76,'quest places','2026-12-23 12:00:00',1,x'22DE206B988FBA8C2035C93D77DCC80AE3BE759CEC441D17A4A7F3EB1E6555D18AFEF59E59C223F677DECC9EC17232AA',0);
INSERT INTO _sqlx_migrations VALUES(77,'map packs','2026-12-23 12:00:00',1,x'2D7D5217BA2198A6F1E9378AC1BCDC5F250C0CF7474D254408FBA822FB470B7E1038215358C40F53B78A2D780B658F5F',0);
INSERT INTO _sqlx_migrations VALUES(78,'map pack places','2026-12-23 12:00:00',1,x'A6544C3A29CF3E5964446B8D5B829E122E811BDCD972924FB559EB1B0E5AAE189C916C8D7AA60942B6EDC62A1C59B996',0);
COMMIT;
