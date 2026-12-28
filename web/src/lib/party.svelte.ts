import { Taps } from '#lib/play.svelte.ts';
import type { Change, Limb, Played, Sheet, Told } from '#lib/sheet.ts';

// what `crates/server/src/party.rs` says about a party, and what can be done
export type Fellow = { id: string; name: string; role: string; health: number; max_health: number; luck: number; injuries: string[] };
export type Member = Pick<
	Sheet,
	| 'id' | 'name' | 'player' | 'level' | 'xp' | 'xp_left' | 'caps' | 'health' | 'max_health' | 'full_health' | 'luck' | 'max_luck'
	| 'rads' | 'defense' | 'initiative' | 'melee' | 'poison' | 'fatigue' | 'special' | 'skills'
> & { origin: string; states: Told[]; limbs: Limb[]; weapons: Told[]; things: Told[]; companions: Fellow[] };
export type Table = {
	rev: string;
	id: string;
	name: string;
	ap: number;
	max_ap: number;
	gm_ap: number;
	level: number;
	rewards: { name: string; xp: number; text: string }[];
	members: Member[];
	unfinished: string[];
};
/** The same for each of `who`, or the action points. */
export type Done = ({ who: string[] } & Change) | { do: 'ap' | 'gm_ap'; by: number };

/** A party at the table, for the GM. */
export class PartyTable extends Taps<Table, Done> {
	table = $state<Table | null>(null);

	constructor(readonly id: string, told: (p: Played, of: Done) => void = () => {}) {
		super(`/api/gm/parties/${encodeURIComponent(id)}`, told);
	}

	get there() {
		return this.table !== null;
	}

	protected show(now: Table) {
		this.table = now;
	}
}
