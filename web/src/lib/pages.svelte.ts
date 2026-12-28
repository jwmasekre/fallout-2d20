import { api } from './api';

type Pages = {
	/** Of the books. */
	titles: Record<number, string>;
	/** The books whose PDFs this account may open. */
	open: number[];
	/** Book and printed page, by what it is and its id. */
	pages: Record<string, Record<number, [number, number]>>;
};

let asked = false;
export const pages = $state<{ now: Pages | null; load: () => void }>({
	now: null,
	load() {
		if (asked) return;
		asked = true;
		// (a sheet without them is still a sheet: the next thing opened tries again)
		api<Pages>('GET', '/api/pages').then(
			(p) => (pages.now = p),
			() => (asked = false)
		);
	}
});
