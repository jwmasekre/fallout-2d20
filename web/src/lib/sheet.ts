// what `crates/db/src/play.rs` says about a character, and what can be done
export type Told = { name: string; text: string };
export type Stack = { id: number; name: string; have: number; text: string };
export type Worn = { at: number; id: number; name: string; kind: string; on: boolean; frame: boolean; fixed: boolean; text: string };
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
	mods: Stack[];
	misc: string[];
	caps: number;
	junk: number[];
	specific_junk: boolean;
	materials: string;
	weight: number;
	max_weight: number;
	traits: Told[];
	perks: Told[];
};

/** Changes by an amount: taps on the same thing add up. */
export type Amount =
	| { do: 'luck' | 'health' | 'rads' | 'caps' | 'xp'; by: number }
	| { do: 'junk' | 'injury'; slot: number; by: number }
	| { do: 'ammo'; id: number; by: number }
	| { do: 'piece'; at: number; id: number; by: number };
export type Change =
	| Amount
	| { do: 'load'; at: number; id: number; ammo: number }
	| { do: 'wear' | 'module'; at: number; id: number; on: boolean }
	| { do: 'use' | 'addicted'; id: number }
	| { do: 'end_effect'; at: number; name: string }
	| { do: 'roll_addiction'; id: number; doses: number }
	| { do: 'notes'; was: string; text: string };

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
export type Played = { notes: string[]; refused: string | null; addictive: Addictive | null; rolled: Rolled | null; cure_one: boolean };
export type Shown = { rev: string; sheet: Sheet };
export type Answered = Shown & { played: Played[]; problem: string | null };

/** What an amount is of, without how much. */
export const thing = (c: Amount) => JSON.stringify({ ...c, by: 0 });
