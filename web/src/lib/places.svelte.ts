import { Taps } from '#lib/play.svelte.ts';
import type { Played, Told } from '#lib/sheet.ts';

// what `crates/server/src/places.rs` and `factions.rs` say, and what can be done
export type PlaceLine = { id: string; name: string; text: string; news: string; visible: boolean; place: boolean };
export type Places = {
	party: string;
	settlements: PlaceLine[];
	factions: PlaceLine[];
	ruins: string[];
	known: { key: string; name: string; place: boolean; text: string }[];
};
export type Thing = { key: string; name: string; quantity: number };
export type Needs = { needs: string; short: boolean; effect: string; lacks: string[] };
export type Town = {
	rev: string;
	id: string;
	party_id: string;
	party: string;
	name: string;
	visible: boolean;
	about: string;
	notes: string;
	day: number;
	trader: boolean;
	attack_in: number | null;
	today: [string, string, boolean][];
	hands: number;
	busy: number;
	work: { key: string; name: string; what: string; people: number; who: string[] }[];
	sites: { object: string; name: string; people: number; who: string[]; text: string }[];
	characters: { id: string; name: string; does: string | null }[];
	tasks: Told[];
	built: { at: number; object: string; name: string; group: string; effect: string; on: boolean; dark: boolean; office: boolean | null }[];
	rooms: [number, number];
	trips: number[];
	kept: [number, number];
	food: number;
	water: number;
	need: number;
	income: number;
	caravan: boolean;
	stock: Thing[];
	weight: number;
	storage: number;
	use_up: [boolean, boolean, boolean];
	residents: { name: string; about: string }[];
	leader: string;
	numbers: [string, number, number, number][];
	ticks: [string, string, boolean][];
	reputation: number;
	ranks: string[];
	cashing: number | null;
	log: [number, string[]][];
	contractor: boolean;
	buildable: { key: string; name: string; group: string; store: boolean }[];
	specialties: [string, string][];
};
export type Side = { who: string | null; name: string; rank: number; meaning: string; owes: boolean; test: string; can_roll: boolean };
export type Faction = {
	rev: string;
	id: string;
	party_id: string;
	party: string;
	name: string;
	visible: boolean;
	place: boolean;
	about: string;
	notes: string;
	note: string;
	ranks: string[];
	sides: Side[];
	characters: { id: string; name: string; own: boolean }[];
	good: string[];
	bad: string[];
	deeds: { good: boolean; what: string; who: string }[];
	ratings: { name: string; rank: number; text: string }[] | null;
	log: string[];
};
export type Roll = { dice: number[]; text: string; passed: boolean; to: number | null };
export type Did = Played & { roll: Roll | null; fight: string | null };

type Both =
	| { do: 'name'; name: string }
	| { do: 'visible'; on: boolean }
	| { do: 'about' | 'notes'; was: string; text: string };
export type TownAct =
	| Both
	| { do: 'end_day'; day: number }
	| { do: 'settlers'; action: string; by: number }
	| { do: 'builders'; at: number; object: string; by: number }
	| { do: 'does'; who: string; action: string | null; project: number | null }
	| { do: 'build'; object: string; label: string; count: number; half: boolean }
	| { do: 'give_up' | 'take_down'; at: number; object: string }
	| { do: 'working' | 'office'; at: number; object: string; on: boolean }
	| { do: 'trade'; food: number; water: number; for_food: number; for_water: number; away: number | null }
	| { do: 'eat' | 'drink' | 'fertilize' | 'attack' }
	| { do: 'number'; what: string; by: number }
	| { do: 'tick'; what: string; on: boolean }
	| { do: 'leader'; name: string; who: string | null }
	| { do: 'materials'; slot: number; by: number }
	| { do: 'take' | 'put'; who: string; key: string; n: number }
	| { do: 'reputation'; to: number }
	| { do: 'standing'; good: number; bad: number }
	| { do: 'ask_cash'; who: string; dice: number }
	| { do: 'cash'; who: string; income: number }
	| { do: 'resident'; at: number | null; was: string; name: string; about: string }
	| { do: 'leaves'; at: number; name: string };
export type FactionAct =
	| Both
	| { do: 'rank' | 'settle'; who: string | null; to: number }
	| { do: 'own'; who: string; on: boolean }
	| { do: 'deed'; good: boolean; what: string; who: string | null }
	| { do: 'undo'; at: number; what: string }
	| { do: 'clear' }
	| { do: 'track'; on: boolean }
	| { do: 'rate'; which: number; by: number }
	| { do: 'test'; who: string | null; harder: number }
	| { do: 'pay' | 'let_go'; who: string | null }
	| { do: 'ask'; who: string; supplies: boolean; offers: boolean; by_rank: boolean; dice: number }
	| { do: 'at_cost' | 'refuse'; who: string };

export class TownTable extends Taps<Town, TownAct> {
	town = $state<Town | null>(null);
	/** The last reputation test, and asking for caps. */
	standing = $state<Roll | null>(null);
	cash = $state<Roll | null>(null);
	/** The fight that was set up. */
	fight = $state('');
	/** How often things moved between the stockpile and somebody. */
	moved = $state(0);

	constructor(id: string) {
		super(`/api/gm/settlements/${encodeURIComponent(id)}`, (p, of) => {
			const did = p as Did;
			if (of.do === 'standing') this.standing = did.roll;
			else if (of.do === 'ask_cash') this.cash = did.roll;
			else if (of.do === 'take' || of.do === 'put') this.moved++;
			if (did.fight) this.fight = did.fight;
		});
	}
	get there() {
		return this.town !== null;
	}
	protected show(now: Town) {
		this.town = now;
	}
}

export class FactionTable extends Taps<Faction, FactionAct> {
	faction = $state<Faction | null>(null);
	/** Tests, by whose ("" for the party's). */
	tests = $state<Record<string, Roll | null>>({});
	asked = $state<Roll | null>(null);

	constructor(id: string) {
		super(`/api/gm/factions/${encodeURIComponent(id)}`, (p, of) => {
			const did = p as Did;
			if (of.do === 'test') this.tests[of.who ?? ''] = did.roll;
			else if (of.do === 'ask') this.asked = did.roll;
			// what was rolled was for how it was
			else if (['deed', 'undo', 'clear', 'rank', 'settle', 'own', 'pay', 'let_go', 'at_cost'].includes(of.do)) this.tests = {};
		});
	}
	get there() {
		return this.faction !== null;
	}
	protected show(now: Faction) {
		this.faction = now;
	}
}
