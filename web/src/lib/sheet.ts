import { api } from '#lib/api.ts';

// what `crates/db/src/play.rs` says about a character, and what can be done
export type Told = { name: string; text: string };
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
	| { do: 'material'; name: string; by: number };
export type Change =
	| Amount
	| { do: 'load'; at: number; id: number; ammo: number }
	| { do: 'wear' | 'module'; at: number; id: number; on: boolean }
	| { do: 'use' | 'addicted'; id: number }
	| { do: 'end_effect'; at: number; name: string }
	| { do: 'roll_addiction'; id: number; doses: number }
	| { do: 'notes'; was: string; text: string }
	| { do: 'add'; kind: 'weapon' | 'apparel' | 'module'; id: number }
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
	| { do: 'flag' | 'read'; id: number; on: boolean };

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
export type Shown = { rev: string; sheet: Sheet };
export type Answered = Shown & { played: Played[]; problem: string | null };

/** What an amount is of, without how much. */
export const thing = (c: Amount) => JSON.stringify({ ...c, by: 0 });

// ---- what there is (crates/db/src/items.rs)
export type Item = { id: number; name: string; text: string; mods?: boolean };
export type Group = { name: string; items: Item[] };
export type Shelf = { kind: string; groups: Group[] };
export type Catalog = { shelves: Shelf[]; materials: { name: string; rarity: number }[]; publications: Item[] };
export type Fits = { name: string; slots: { id: number; name: string; needs: string[]; mods: Item[] }[]; legendary: Item[] };

// ---- a level up or down (crates/db/src/level.rs)
/** A decision is sent back as it came. */
export type LevelChange = { up: boolean; skill: string | null; picks: { id: number; detail: unknown }[] };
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
export const catalog = () => once<Catalog>('/api/items');
export const fits = (kind: ModKind, id: number) => once<Fits>(`/api/items/${kind}/${id}`);
