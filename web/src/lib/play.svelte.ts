import { api, ApiError, words } from '#lib/api.ts';
import { thing, type Change, type Companion, type Played, type Sheet, type Reputation, type Settlement, type Shown, type Vehicle } from '#lib/sheet.ts';

/** Taps within this many ms go together. */
const TOGETHER = 400;
const RETRY = 3000;
const LOOK = 4000;

/** For one lot of changes. (`randomUUID` is only there with https.) */
const name = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join('');

/**
 * What's on a page and used by tapping: shows a tap at once, sends it a moment
 * later, and keeps sending until the server has it.
 */
export abstract class Taps<Now extends { rev: string }, C extends object> {
	error = $state('');
	/** Things to tell the player. */
	notes = $state<string[]>([]);
	/** The server can't be reached; changes wait. */
	waiting = $state(false);
	private queue = $state<C[]>([]);
	private sending = $state<{ once: string; changes: C[] } | null>(null);
	private rev = '';
	private timer: ReturnType<typeof setTimeout> | undefined;
	private looking: ReturnType<typeof setInterval> | undefined;

	constructor(
		private path: string,
		private told: (p: Played, of: C) => void
	) {}

	protected abstract show(now: Now): void;
	/** Something to look at has come. */
	abstract get there(): boolean;

	start() {
		this.look();
		this.looking = setInterval(() => {
			if (!document.hidden) this.look();
		}, LOOK);
	}

	/** Leaving the page: what's waiting still goes. */
	stop() {
		clearInterval(this.looking);
		this.send();
	}

	get unsent() {
		return this.queue.length > 0 || this.sending !== null;
	}

	/** Whether something else changed, on another device or by the GM. */
	async look() {
		if (this.unsent) return;
		try {
			const now = await api<Now | null>('GET', `${this.path}?rev=${this.rev}`);
			// (something was tapped while it was on its way)
			if (now && !this.unsent) this.take(now);
			this.waiting = false;
			if (this.there) this.error = '';
		} catch (e) {
			if (this.there && e instanceof ApiError && e.status === 0) this.waiting = true;
			else this.error = words(e);
		}
	}

	private take(now: Now) {
		this.rev = now.rev;
		this.show(now);
	}

	/** What's tapped but not in the sheet yet. */
	more(c: C & { by: number }) {
		const what = thing(c);
		let sum = 0;
		for (const x of [...(this.sending?.changes ?? []), ...this.queue]) if ('by' in x && thing(x as { by: number }) === what) sum += (x as { by: number }).by;
		return sum;
	}

	/** An amount as it is with the taps that are on their way. */
	now(value: number, c: C & { by: number }) {
		return Math.max(0, value + this.more(c));
	}

	do(c: C) {
		this.error = '';
		const last = this.queue.at(-1);
		if ('by' in c) {
			const by = (x: C) => (x as { by: number }).by;
			if (by(c) === 0) return;
			if (last && 'by' in last && thing(last as { by: number }) === thing(c as { by: number })) this.queue[this.queue.length - 1] = { ...last, by: by(last) + by(c) };
			else this.queue.push(c);
			clearTimeout(this.timer);
			this.timer = setTimeout(() => this.send(), TOGETHER);
		} else {
			this.queue.push(c);
			this.send();
		}
	}

	private async send() {
		clearTimeout(this.timer);
		if (this.sending || this.queue.length === 0) return;
		const batch = { once: name(), changes: ($state.snapshot(this.queue) as C[]).splice(0, 50) };
		this.sending = batch;
		this.queue.splice(0, batch.changes.length);
		for (;;) {
			try {
				const now = await api<Now & { played: Played[]; problem: string | null }>('POST', this.path, batch);
				this.waiting = false;
				this.take(now);
				this.sending = null;
				if (now.problem) this.error = now.problem;
				for (const [i, p] of now.played.entries()) {
					this.notes.push(...p.notes);
					if (p.refused) this.error = p.refused;
					this.told(p, batch.changes[i]);
				}
				break;
			} catch (e) {
				// a proxy says 502 to 504 while the server restarts
				if (e instanceof ApiError && (e.status === 0 || e.status >= 502)) {
					this.waiting = true;
					await new Promise((r) => setTimeout(r, RETRY));
					continue;
				}
				this.sending = null;
				this.queue = [];
				this.rev = '';
				await this.look();
				this.error = words(e);
				return;
			}
		}
		this.send();
	}
}

/** One character being played. */
export class Play extends Taps<Shown, Change> {
	sheet = $state<Sheet | null>(null);
	companions = $state<Companion[]>([]);
	vehicles = $state<Vehicle[]>([]);
	settlements = $state<Settlement[]>([]);
	factions = $state<Reputation[]>([]);
	/** The party's action points, and the most they can have. */
	ap = $state<[number, number] | null>(null);

	constructor(readonly id: string, told: (p: Played, of: Change) => void) {
		super(`/api/characters/${encodeURIComponent(id)}/sheet`, told);
	}

	get there() {
		return this.sheet !== null;
	}

	protected show(now: Shown) {
		this.sheet = now.sheet;
		this.companions = now.companions;
		this.vehicles = now.vehicles;
		this.settlements = now.settlements;
		this.factions = now.factions;
		this.ap = now.ap;
	}
}
