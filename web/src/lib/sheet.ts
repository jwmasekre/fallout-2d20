import { api } from '#lib/api.ts';

// what `crates/db/src/play.rs` says about a character, and what can be done
/** `of`: what it is in the books' pages. */
export type Told = { name: string; text: string; of?: [string, number] };
export type Stack = { id: number; name: string; have: number; text: string };
export type ModKind = 'weapon' | 'apparel';
export type Carried = { kind: ModKind; id: number; for_id: number | null; name: string; have: number; text: string };
export type Slot = { id: number; name: string; on: Stack | null; needs: string[]; closed: boolean; carried: Carried[] };
export type Worn = {
	at: number;
	id: number;
	name: string;
	kind: string;
	on: boolean;
	frame: boolean;
	fixed: boolean;
	text: string;
	on_frame: number | null;
	power: boolean;
	covers: string[];
	resists: string;
	health: number;
	max: number;
	slots: Slot[];
	stray: Stack[];
	legendary: Told | null;
};
export type Piece = { at: number; id: number; name: string; health: number; max: number };
export type Limb = {
	name: string;
	physical: string;
	energy: string;
	radiation: string;
	slot: number | null;
	injuries: number;
	injury: string;
	worn: string[];
	piece: Piece | null;
};
export type Weapon = {
	at: number;
	id: number;
	name: string;
	skill: string;
	target: string;
	tagged: boolean;
	damage: string;
	kind: string;
	against: string | null;
	/** What changes its numbers, a line for each. */
	why: string[];
	effects: string;
	rate: string;
	range: string;
	qualities: string;
	ammo: string;
	loaded: number | null;
	have: number;
	fits: Stack[];
	mods: string;
	slots: Slot[];
	stray: Stack[];
	legendary: Told | null;
};
export type Sheet = {
	id: string;
	name: string;
	player: string;
	party: string;
	origin: Told;
	background: Told;
	level: number;
	xp: number;
	xp_left: number;
	xp_level: number;
	notes: string;
	special: { name: string; value: number; changed: boolean }[];
	luck: number;
	max_luck: number;
	health: number;
	max_health: number;
	full_health: number;
	rads: number;
	defense: number;
	initiative: number;
	melee: number;
	poison: string;
	fatigue: number;
	addictions: Told[];
	diseases: Told[];
	states: string[];
	effects: Told[];
	skills: { name: string; attribute: string; rank: number; tagged: boolean; target: number; critical: number }[];
	limbs: Limb[];
	weapons: Weapon[];
	apparel: Worn[];
	modules: Worn[];
	consumables: Stack[];
	ammo: Stack[];
	gear: Stack[];
	mods: Carried[];
	misc: { text: string; ways: string[] }[];
	caps: number;
	junk: number[];
	specific_junk: boolean;
	materials: { name: string; rarity: number; have: number }[];
	generic: number[];
	weight: number;
	max_weight: number;
	traits: Told[];
	perks: Told[];
	reading: Read[];
};
/** By the perk it teaches. */
export type Read = { id: number; name: string; text: string; state: 'learned' | 'open' | 'forgotten'; says: string };

/** Changes by an amount: taps on the same thing add up. */
export type Amount =
	| { do: 'luck' | 'health' | 'rads' | 'caps' | 'xp'; by: number }
	| { do: 'junk' | 'injury'; slot: number; by: number }
	| { do: 'ammo'; id: number; by: number }
	| { do: 'piece'; at: number; id: number; by: number }
	| { do: 'stack'; kind: 'consumable' | 'gear'; id: number; by: number }
	| { do: 'carried_mod'; kind: ModKind; id: number; for_id: number | null; by: number }
	| { do: 'material'; name: string; by: number }
	| { do: 'companion_health' | 'companion_luck'; id: string; by: number }
	| { do: 'companion_injury'; id: string; place: string; by: number };
export type Change =
	| Amount
	| { do: 'load'; at: number; id: number; ammo: number }
	| { do: 'wear' | 'module'; at: number; id: number; on: boolean }
	| { do: 'use' | 'addicted'; id: number }
	| { do: 'end_effect'; at: number; name: string }
	| { do: 'roll_addiction'; id: number; doses: number }
	| { do: 'notes'; was: string; text: string }
	| { do: 'add'; kind: 'weapon' | 'apparel' | 'module'; id: number }
	| { do: 'copy'; kind: 'weapon' | 'apparel' | 'module'; at: number; id: number }
	| { do: 'remove'; kind: 'weapon' | 'apparel' | 'module'; at: number; id: number }
	| { do: 'add_misc'; text: string }
	| { do: 'remove_misc'; at: number; text: string }
	| { do: 'attach'; kind: ModKind; at: number; id: number; mod_id: number; for_id: number | null }
	| { do: 'detach'; kind: ModKind; at: number; id: number; mod_id: number }
	| { do: 'legendary'; kind: ModKind; at: number; id: number; legendary: number | null }
	| { do: 'on_frame'; at: number; id: number; frame: number }
	| { do: 'off_frame' | 'repair_frame'; at: number; id: number }
	| { do: 'identify'; name: string; n: number }
	| { do: 'guess'; slot: number }
	| { do: 'break_down'; at: number; text: string; way: number }
	| { do: 'level'; from: number; change: LevelChange }
	| { do: 'flag' | 'read'; id: number; on: boolean }
	| { do: 'companion_level'; id: string }
	| { do: 'companion_attribute' | 'companion_skill'; id: string; at: number }
	| { do: 'companion_perk'; id: string; name: string };

export type Addictive = {
	id: number;
	name: string;
	rating: number;
	alcohol: boolean;
	immune: string | null;
	fewer_dice: number;
	reroll: boolean;
};
export type Rolled = { id: number; faces: string[]; effects: number; addicted: boolean };
export type Played = { notes: string[]; refused: string | null; addictive: Addictive | null; rolled: Rolled | null; cure_one: boolean; at: number | null };
export type Shown = { rev: string; sheet: Sheet; companions: Companion[]; vehicles: Vehicle[]; settlements: Settlement[]; factions: Reputation[]; ap: [number, number] | null };

// ---- who and what goes along (crates/db/src/company.rs)
export type Point = { at: number; name: string; value: number; tagged: boolean; open: boolean };
export type Companion = {
	id: string;
	name: string;
	role: string;
	line: string;
	about: string;
	health: number;
	max_health: number;
	luck: number;
	injuries: string[];
	places: string[];
	attributes: Point[];
	skills: Point[];
	facts: Told[];
	remarks: string[];
	attacks: Told[];
	abilities: Told[];
	items: string;
	level_to: number | null;
	attribute_points: number;
	skill_points: number;
	perk_points: number;
	perks: Told[];
};
export type Vehicle = {
	id: string;
	name: string;
	owner: string | null;
	kind: string;
	about: string[];
	wrecked: boolean;
	health: number;
	max_health: number;
	fuel: number;
	max_fuel: number;
	facts: Told[];
	places: { d20: string; name: string; physical: number; energy: number; injured: string | null }[];
	qualities: Told[];
	weapons: Told[];
	mods: Told[];
	reach: number;
	trunk: string[];
};


// ---- where they are known (crates/net/src/protocol.rs, crates/server/src/sheet.rs)
export type Settlement = {
	id: string;
	name: string;
	about: string;
	leader: string;
	day: number;
	reputation: string;
	/** name, value, and whether it's short of what they need */
	numbers: [string, string, boolean][];
	actions: { name: string; what: string; who: string[]; people: number }[];
	/** name, attribute, what */
	tasks: [string, string, string][];
	building: string[];
	built: string[];
	stockpile: string[];
	residents: [string, string][];
};
export type Rank = { rank: number; word: string; meaning: string };
export type Reputation = { name: string; about: string; party: Rank; own: Rank | null };

/** What an amount is of, without how much. */
export const thing = (c: { by: number }) => JSON.stringify({ ...c, by: 0 });

// ---- what there is (crates/db/src/items.rs)
export type Item = { id: number; name: string; text: string; mods?: boolean };
export type Group = { name: string; items: Item[] };
export type Shelf = { kind: string; groups: Group[] };
export type Catalog = { shelves: Shelf[]; materials: { name: string; rarity: number }[]; publications: Item[] };
export type Fits = { name: string; slots: { id: number; name: string; needs: string[]; mods: Item[] }[]; legendary: Item[] };

// ---- a level up or down (crates/db/src/level.rs)
/** A decision is sent back as it came. */
export type Pick = { id: number; detail: unknown };
export type LevelChange = { up: boolean; skill: string | null; picks: Pick[] };
export type PerkCard = {
	id: number;
	name: string;
	text: string;
	rank: number;
	ranks: number;
	flagged: boolean;
	/** From a book or magazine. */
	read: boolean;
	needs: string[];
	why: string[];
	ask: { text: string; choices: { name: string; detail: unknown }[]; two: { key: string; name: string }[] } | null;
};
export type Levelling = {
	from: number;
	to: number;
	skills: { key: string; name: string; now: number; after: number; max: number }[];
	count: number;
	picked: string[];
	perks: PerkCard[];
	changes: { name: string; from: number; to: number }[];
	problem: string | null;
};

/** Asked for once a visit; again when it went wrong. */
const kept = new Map<string, Promise<unknown>>();
function once<T>(path: string): Promise<T> {
	let answer = kept.get(path) as Promise<T> | undefined;
	if (!answer) {
		answer = api<T>('GET', path);
		kept.set(path, answer);
		answer.catch(() => kept.delete(path));
	}
	return answer;
}
/** Some things are in one campaign only, so: for a character, or for a party. */
export type For = { character: string } | { party: string };
export const catalog = (whose: For) => once<Catalog>(`/api/items?${new URLSearchParams(whose)}`);
export const fits = (kind: ModKind, id: number, character: string) => once<Fits>(`/api/items/${kind}/${id}?${new URLSearchParams({ character })}`);

// ---- making a character (crates/db/src/making.rs)
export const steps = ['origin', 'special', 'skills', 'perks', 'background', 'review'] as const;
export type Step = (typeof steps)[number];
/** What was chosen; the server drops what doesn't go together. */
export type Draft = {
	name: string;
	level: number;
	origin: number | null;
	ghoul: boolean;
	traits: number[];
	mode: string;
	values: (number | null)[];
	gifted: string[];
	tags: (string | null)[];
	ranks: Record<string, number>;
	picks: Pick[];
	flagged: number[];
	background: { id: number; kept: boolean; picks: (number | null)[][]; rolls: (number | null)[]; ammo: number } | null;
	/** A new version of a finished character. */
	again: { carry: boolean; [more: string]: unknown } | null;
};
export type Offer = { id: number; name: string; book: string; allowed: boolean };
export type OriginView = {
	at: 'origin';
	origins: Offer[];
	text: string;
	can_ghoul: boolean;
	given: Told[];
	picks: number;
	options: (Told & { id: number; pack: string[] })[];
	problem: string | null;
};
export type SpecialView = {
	at: 'special';
	modes: { key: string; name: string; values: number[] }[];
	left: number[];
	points: number | null;
	lines: { key: string; name: string; text: string; options: number[]; min: number; max: number; bonus: number; result: number | null; best: number }[];
	gifted: number;
};
export type SkillsView = {
	at: 'skills';
	slots: { name: string; fixed: boolean; locked: boolean; options: { key: string; name: string }[] }[];
	points: number;
	lines: { key: string; name: string; attribute: string; value: number; text: string; max: number; tagged: boolean; bonus: number }[];
};
export type PerksView = { at: 'perks'; count: number; picked: string[]; cards: PerkCard[]; problem: string | null };
export type BackgroundView = {
	at: 'background';
	list: Offer[];
	text: string;
	given: string[];
	choices: { part: number; at: number; name: string; options: string[] }[];
	ammo: string[];
	rolls: { name: string; result: string | null }[];
};
export type ReviewView = { at: 'review'; sheet: Sheet };
export type Making = {
	draft: Draft;
	/** Of the steps before the review. */
	done: boolean[];
	notes: string[];
	saved: boolean;
	step: OriginView | SpecialView | SkillsView | PerksView | BackgroundView | ReviewView | { at: 'early' };
};
