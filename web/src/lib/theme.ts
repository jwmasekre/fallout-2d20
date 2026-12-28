// the desktop app's themes; their colors are in app.css, and the names the
// server takes in crates/server/src/accounts.rs
export const themes = ['capital', 'mojave', 'commonwealth', 'nuclear winter', 'nuclear shadow'] as const;

type Color = [number, number, number];
/** Someone's own colors, for "custom": `Palette` in crates/net/src/web.rs. */
export type Palette = Record<'background' | 'panel' | 'text' | 'dim_text' | 'accent' | 'border' | 'tint', Color>;
export type Part = Exclude<keyof Palette, 'tint'>;
/** What each is in app.css. */
const names: Record<Part, string> = { background: '--back', panel: '--panel', text: '--text', dim_text: '--dim', accent: '--accent', border: '--line' };
export const parts = Object.keys(names) as Part[];

export const hex = (c: Color) => '#' + c.map((n) => n.toString(16).padStart(2, '0')).join('');
/** Also of "#fc3", which the build makes of "#ffcc33". */
export function color(h: string) {
	const long = h.length === 4 ? h.replace(/[^#]/g, '$&$&') : h;
	return [1, 3, 5].map((i) => parseInt(long.slice(i, i + 2), 16)) as Color;
}

/** The page's colors now, to start from. */
export function current(): Palette {
	const now = getComputedStyle(document.documentElement);
	const all = Object.fromEntries(parts.map((p) => [p, color(now.getPropertyValue(names[p]).trim())])) as Omit<Palette, 'tint'>;
	return { ...all, tint: all.text };
}

function styles(p: Palette): Record<string, string> {
	const [r, g, b] = p.background;
	const dark = 0.2126 * r + 0.7152 * g + 0.0722 * b < 128;
	return { ...Object.fromEntries(parts.map((x) => [names[x], hex(p[x])])), '--bad': dark ? '#ffbe50' : '#b3261e', 'color-scheme': dark ? 'dark' : 'light' };
}

/** Colors the page. Kept in the browser too, so that the next page starts
 * with them (app.html) before the server has said who's there. */
export function paint(theme: string, palette: Palette | null = null) {
	const page = document.documentElement;
	const own = theme === 'custom' && palette ? styles(palette) : {};
	page.dataset.theme = theme;
	for (const name of [...Object.values(names), '--bad', 'color-scheme']) {
		if (own[name]) page.style.setProperty(name, own[name]);
		else page.style.removeProperty(name);
	}
	const back = getComputedStyle(page).getPropertyValue('--back');
	document.querySelector('meta[name="theme-color"]')?.setAttribute('content', back.trim());
	try {
		localStorage.setItem('theme', theme);
		localStorage.setItem('colors', JSON.stringify(own));
	} catch {
		// (a browser that keeps nothing)
	}
}
