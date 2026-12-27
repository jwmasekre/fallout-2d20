import { api } from '#lib/api.ts';
import { Taps } from '#lib/play.svelte.ts';
import type { Played, Told } from '#lib/sheet.ts';

// what `crates/server/src/fights.rs` says about a fight, and what can be done
export type Line = { id: string; name: string; state: string; ended: boolean; created: string };
export type CodexLine = { kind: 'creature' | 'character'; id: string; name: string; text: string; words: string };
export type One = {
	id: string;
	name: string;
	kind: 'character' | 'party_npc' | 'npc' | 'vehicle';
	character: string | null;
	ours: boolean;
	with: string | null;
	grouped: boolean;
	alike: number;
	now: boolean;
	initiative: number;
	roll: number | null;
	tie: [boolean, boolean] | null;
	missing: boolean;
	health: number;
	max_health: number;
	luck: number;
	max_luck: number | null;
	rads: number | null;
	injuries: { place: string; effect: string }[];
	rules: string[];
	places: string[];
	slots: string[];
	dying: boolean;
	dead: boolean;
	out: boolean;
	zone: string | null;
	aboard: string | null;
	line: string;
	facts: Told[];
	remarks: string[];
	attacks: Told[];
	abilities: Told[];
};
export type Weapon = {
	name: string;
	text: string;
	note: string | null;
	target: number | null;
	critical: number;
	most: number;
	step: number;
	dice: number;
	ammo: [string, boolean] | null;
	difficulty: number;
	at: { id: string; difficulty: number; why: string }[];
};
export type Free = { id: string; name: string; role: string };
export type Fight = {
	rev: string;
	id: string;
	party_id: string;
	party: string;
	name: string;
	notes: string;
	round: number;
	started: boolean;
	ended: boolean;
	state: string;
	variable: boolean;
	advantage: string | null;
	pairs: boolean;
	zones: [string, string][];
	apart: [string, string, number][];
	ranges: [string, string, number][];
	bands: string[];
	damage_types: string[];
	budget: string | null;
	who: One[];
	turn: {
		id: string;
		name: string;
		dying: string | null;
		group: [number, string[]] | null;
		actors: { id: string; name: string; weapons: Weapon[] }[];
	} | null;
	characters: Free[];
	npcs: Free[];
};
export type Roll = { dice: string[]; text: string; paid: number; damage: [number, number, number] | null; place: string | null };
export type Did = Played & { roll: Roll | null; struck: string | null };

export type Act =
	| { do: 'name'; name: string }
	| { do: 'notes'; was: string; text: string }
	| { do: 'add_characters'; who: string[]; followers: boolean }
	| { do: 'add_npc'; kind: string; id: string; count: number; grouped: boolean }
	| { do: 'add_party_npc' | 'remove' | 'group' | 'ungroup' | 'remove_zone'; id: string }
	| { do: 'start'; first: string | null }
	| { do: 'variable'; on: boolean; advantage: string | null }
	| { do: 'next'; round: number; current: string | null }
	| { do: 'end' | 'reopen' }
	| { do: 'health' | 'luck'; id: string; by: number }
	| { do: 'injury'; id: string; place: string; by: number }
	| { do: 'dying' | 'dead'; id: string; on: boolean }
	| { do: 'initiative'; id: string; to: number }
	| { do: 'tie'; id: string; up: boolean }
	| { do: 'add_zone'; name: string }
	| { do: 'zone'; id: string; zone: string | null }
	| { do: 'apart'; a: string; b: string; zones: number }
	| { do: 'pairs'; on: boolean }
	| { do: 'range'; a: string; b: string; band: number }
	| { do: 'hit'; who: string; at: number; weapon: string; target: string | null; dice: number; more: number; critical: number | null; ammo: boolean }
	| { do: 'damage'; who: string; at: number; weapon: string; target: string | null; extra: number; more: number; ammo: boolean; paid: number }
	| { do: 'place'; target: string }
	| { do: 'strike'; target: string; amount: number; kind: number; piercing: number; place: string };

/** A fight at the table, for the GM. */
export class FightTable extends Taps<Fight, Act> {
	fight = $state<Fight | null>(null);
	/** What the last roll to hit, damage roll and hit came to. */
	hit = $state<Roll | null>(null);
	hurt = $state<Roll | null>(null);
	struck = $state('');
	/** The damage form. */
	form = $state({ target: '', amount: 3, kind: 0, piercing: 0, place: '' });

	constructor(id: string) {
		super(`/api/gm/fights/${encodeURIComponent(id)}`, (p, of) => this.heard(p as Did, of));
	}

	get there() {
		return this.fight !== null;
	}

	protected show(now: Fight) {
		// (the next one's turn: the last attack is over)
		if (now.round !== this.fight?.round || now.turn?.id !== this.fight?.turn?.id) this.again();
		this.fight = now;
	}

	again() {
		this.hit = this.hurt = null;
	}

	private heard(p: Did, of: Act) {
		if (p.struck) this.struck = p.struck;
		const r = p.roll;
		if (!r) return;
		if (of.do === 'hit') this.hit = r;
		else if (of.do === 'damage') {
			this.hurt = r;
			if (r.damage && of.target && r.place) {
				this.form = { target: of.target, amount: r.damage[0], kind: r.damage[1], piercing: r.damage[2], place: r.place };
				this.struck = '';
			}
		} else if (of.do === 'place' && r.place) {
			if (this.form.target === of.target) this.form.place = r.place;
			this.struck = r.text;
		}
	}
}

let known: Promise<CodexLine[]> | undefined;
/** The NPCs of the codex; asked for once. */
export function codex() {
	known ??= api<CodexLine[]>('GET', '/api/gm/codex').catch((e) => {
		known = undefined;
		throw e;
	});
	return known;
}
