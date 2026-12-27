import { api, ApiError, words } from '#lib/api.ts';
import { thing, type Amount, type Answered, type Change, type Companion, type Played, type Sheet, type Reputation, type Settlement, type Shown, type Vehicle } from '#lib/sheet.ts';

/** Taps within this many ms go together. */
const TOGETHER = 400;
const RETRY = 3000;
const LOOK = 4000;

/** For one lot of changes. (`randomUUID` is only there with https.) */
const name = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join('');

/**
 * One character being played: shows a tap at once, sends it a moment later, and
 * keeps sending until the server has it.
 */
export class Play {
	sheet = $state<Sheet | null>(null);
	companions = $state<Companion[]>([]);
	vehicles = $state<Vehicle[]>([]);
	settlements = $state<Settlement[]>([]);
	factions = $state<Reputation[]>([]);
	error = $state('');
	/** Things to tell the player. */
	notes = $state<string[]>([]);
	/** The server can't be reached; changes wait. */
	waiting = $state(false);
	private queue = $state<Change[]>([]);
	private sending = $state<{ once: string; changes: Change[] } | null>(null);
	private rev = '';
	private path: string;
	private timer: ReturnType<typeof setTimeout> | undefined;
	private looking: ReturnType<typeof setInterval> | undefined;

	constructor(
		id: string,
		private told: (p: Played, of: Change) => void
	) {
		this.path = `/api/characters/${encodeURIComponent(id)}/sheet`;
	}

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
			const now = await api<Shown | null>('GET', `${this.path}?rev=${this.rev}`);
			// (something was tapped while it was on its way)
			if (now && !this.unsent) this.take(now);
			this.waiting = false;
			if (this.sheet) this.error = '';
		} catch (e) {
			if (this.sheet && e instanceof ApiError && e.status === 0) this.waiting = true;
			else this.error = words(e);
		}
	}

	private take(now: Shown) {
		this.rev = now.rev;
		this.sheet = now.sheet;
		this.companions = now.companions;
		this.vehicles = now.vehicles;
		this.settlements = now.settlements;
		this.factions = now.factions;
	}

	/** What's tapped but not in the sheet yet. */
	more(c: Amount) {
		const what = thing(c);
		let sum = 0;
		for (const x of [...(this.sending?.changes ?? []), ...this.queue]) if ('by' in x && thing(x) === what) sum += x.by;
		return sum;
	}

	/** An amount as it is with the taps that are on their way. */
	now(value: number, c: Amount) {
		return Math.max(0, value + this.more(c));
	}

	do(c: Change) {
		this.error = '';
		const last = this.queue.at(-1);
		if ('by' in c) {
			if (c.by === 0) return;
			if (last && 'by' in last && thing(last) === thing(c)) this.queue[this.queue.length - 1] = { ...last, by: last.by + c.by } as Change;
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
		const batch = { once: name(), changes: $state.snapshot(this.queue).splice(0, 50) };
		this.sending = batch;
		this.queue.splice(0, batch.changes.length);
		for (;;) {
			try {
				const now = await api<Answered>('POST', this.path, batch);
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
