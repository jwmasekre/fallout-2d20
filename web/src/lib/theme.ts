// the desktop app's themes; their colors are in app.css, and the names the
// server takes in crates/server/src/accounts.rs
export const themes = ['capital', 'mojave', 'commonwealth', 'nuclear winter', 'nuclear shadow'] as const;

/** Colors the page. Kept in the browser too, so that the next page starts
 * with them (app.html) before the server has said who's there. */
export function paint(theme: string) {
	document.documentElement.dataset.theme = theme;
	const back = getComputedStyle(document.documentElement).getPropertyValue('--back');
	document.querySelector('meta[name="theme-color"]')?.setAttribute('content', back.trim());
	try {
		localStorage.setItem('theme', theme);
	} catch {
		// (a browser that keeps nothing)
	}
}
