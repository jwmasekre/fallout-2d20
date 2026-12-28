import { api } from '#lib/api.ts';
import type { Did, Roll } from '#lib/places.svelte.ts';
import { Taps } from '#lib/play.svelte.ts';

// what `crates/server/src/rolls.rs`, `finds.rs` and `scavenging.rs` say, and what can be done
export type Table = {
	id: string;
	name: string;
	category: string;
	d20s: number;
	deck: boolean;
	check: boolean;
	note: string;
	rows: { value: number; roll: string; chance: string; results: { text: string; remark: string; target: string | null }[] }[];
};
export type Tables = { loot: Table[]; encounters: Table[] };
export type Thing = { name: string; remark: string; piece: string | null; quantity: number; can: boolean; given: string | null };
export type Find = { at: number; table: string; name: string; roll: string | null; down: boolean; up: boolean; then: string[]; items: Thing[] };
export type Taker = { id: string; name: string; perks: string[] };
export type Who = { name: string; text: string; n: number; on: boolean; choices: string[]; pick: number; remark: string };
export type Scene = { at: number; title: string; text: string; path: string; card: number | null; who: Who[] };
export type Rolls = {
	rev: string;
	party: string;
	finds: Find[];
	takers: Taker[];
	scene: Scene[];
	worth: string;
	fighting: boolean;
	out: number[];
	fights: [string, string][];
};
export type FindAct =
	| { do: 'move'; at: number; table: string; by: number }
	| { do: 'discard'; at: number; table: string }
	| { do: 'clear' }
	| { do: 'number'; at: number; table: string; item: number; n: number }
	| { do: 'give'; at: number; table: string; item: number; who: string }
	| { do: 'give_all'; who: string };
export type RollAct =
	| { do: 'loot'; table: string; times: number }
	| { do: 'finds'; act: FindAct }
	| { do: 'encounter'; table: string; keep: boolean; check: boolean; draws: number }
	| { do: 'use'; table: string; value: number }
	| { do: 'card'; card: number; out: boolean }
	| { do: 'shuffle' | 'quiet' }
	| { do: 'skip'; at: number; title: string }
	| { do: 'cast'; at: number; title: string; who: number; n?: number; on?: boolean; pick?: number }
	| { do: 'fight'; into: string | null; with_party: boolean };

export type Choice = { key: string; name: string };
export type PlaceLine = { id: string; name: string; text: string; found: string; news: string; depth: number };
export type Searchable = { places: PlaceLine[]; books: Choice[]; kinds: Choice[]; scales: string[]; degrees: string[] };
export type Trouble = { kind: string; title: string; text: string; done: boolean; dice: number; every: number; strike: number; who: Who[]; worth: string };
export type Place = {
	rev: string;
	id: string;
	party_id: string;
	party: string;
	name: string;
	text: string;
	about: string;
	kind: string;
	scale: number;
	degree: number;
	level: number;
	difficulty: number;
	complication: number;
	minutes: number;
	time: string;
	searches: number;
	closed: boolean;
	empty: boolean;
	left: number;
	problems: Trouble[];
	lines: { table: string; name: string; text: string; min: number; max: number; taken: number }[];
	outer: [string, string] | null;
	inside: PlaceLine[];
	finds: Find[];
	takers: Taker[];
	searchers: { id: string; name: string; target: number }[];
	kinds: Choice[];
	scales: string[];
	degrees: string[];
	tables: Choice[];
	residents: string[];
	obstacles: string[];
	hazards: string[];
	listed: string[];
};
export type Searched = { dice: number[]; help: [string, string, number, number][]; text: string; passed: boolean; ap: number; complications: number; trouble: string[] };
type At = { at: number; title: string };
export type PlaceAct =
	| { do: 'name'; name: string }
	| { do: 'about'; was: string; text: string }
	| { do: 'is'; kind?: string; scale?: number; degree?: number; difficulty?: number; complication?: number; minutes?: number }
	| { do: 'level'; by: number }
	| { do: 'roll_level' | 'restock' | 'fresh' }
	| { do: 'problem'; from: string; which: number }
	| ({ do: 'solved'; on: boolean } & At)
	| ({ do: 'reword'; to: string; text: string } & At)
	| ({ do: 'danger'; dice: number; every: number } & At)
	| ({ do: 'take_out' | 'strike' | 'fight' } & At)
	| ({ do: 'who'; who: number; n?: number; pick?: number } & At)
	| ({ do: 'leaves'; who: number } & At)
	| ({ do: 'joins'; kind: string; id: string } & At)
	| { do: 'line'; at: number; table: string; min: number; max: number }
	| { do: 'add_line'; table: string }
	| { do: 'drop_line' | 'more'; at: number; table: string }
	| { do: 'search'; leader: string; dice: (number | null)[]; help: [string, number | null][] }
	| { do: 'take'; searches: number }
	| { do: 'closed'; on: boolean }
	| { do: 'finds'; act: FindAct };

/** They change when the GM's app sends others: every visit asks. */
export const tables = () => api<Tables>('GET', '/api/gm/tables');

export class RollTable extends Taps<Rolls, RollAct> {
	rolls = $state<Rolls | null>(null);
	/** Whether anything happens. */
	check = $state<Roll | null>(null);
	/** The fight that was set up. */
	fight = $state('');

	constructor(party: string) {
		super(`/api/gm/parties/${encodeURIComponent(party)}/rolls`, (p, of) => {
			const did = p as Did;
			if (of.do !== 'finds' && of.do !== 'loot') this.check = did.roll;
			if (did.fight) this.fight = did.fight;
		});
	}
	get there() {
		return this.rolls !== null;
	}
	protected show(now: Rolls) {
		this.rolls = now;
	}
}

export class PlaceTable extends Taps<Place, PlaceAct> {
	place = $state<Place | null>(null);
	/** The search that's on, and how many there were before it. */
	search = $state<Searched | null>(null);
	/** What a hazard did, by its title. */
	struck = $state<{ title: string; text: string } | null>(null);
	fight = $state('');

	constructor(id: string) {
		super(`/api/gm/scavenging/${encodeURIComponent(id)}`, (p, of) => {
			const did = p as Did & { search: Searched | null };
			if (of.do === 'search') this.search = did.search;
			else if (of.do === 'take' || of.do === 'fresh') this.search = null;
			else if (of.do === 'strike' && did.roll) this.struck = { title: of.title, text: did.roll.text };
			if (did.fight) this.fight = did.fight;
		});
	}
	get there() {
		return this.place !== null;
	}
	protected show(now: Place) {
		this.place = now;
	}
}
