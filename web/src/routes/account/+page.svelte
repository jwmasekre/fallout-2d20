<script lang="ts">
	import { api, google, words } from '#lib/api.ts';
	import { refresh, session } from '#lib/me.svelte.ts';
	import { color, current, hex, paint, parts, themes, type Palette, type Part } from '#lib/theme.ts';

	const user = $derived(session.me!.user!);
	let old = $state('');
	let username = $state('');
	let next = $state('');
	let again = $state('');
	let error = $state('');
	let done = $state('');

	async function attempt(what: () => Promise<unknown>, said: string) {
		error = done = '';
		try {
			await what();
			await refresh();
			done = said;
		} catch (e) {
			error = words(e);
		}
	}
	const theme = $derived(user.theme ?? themes[0]);
	/** Their own colors start as those of the theme before. */
	async function choose(t: string, palette = t === 'custom' ? (user.palette ?? current()) : null) {
		const was = { theme: user.theme, palette: user.palette };
		error = done = '';
		user.theme = t;
		user.palette = palette ?? user.palette;
		paint(t, user.palette);
		try {
			await api('PUT', '/api/account/theme', { theme: t, palette });
		} catch (e) {
			// (unless another was tapped since)
			if (user.theme === t && (!palette || JSON.stringify(user.palette) === JSON.stringify(palette))) {
				Object.assign(user, was);
				paint(was.theme ?? themes[0], was.palette);
			}
			error = words(e);
		}
	}
	const mixed = (part: Part, h: string): Palette => ({ ...user.palette!, [part]: color(h) });
	const save = (e: SubmitEvent) => {
		e.preventDefault();
		if (next !== again) {
			error = "the two passwords aren't the same";
			return;
		}
		attempt(async () => {
			await api('POST', '/api/account/password', { current: old, username, new: next });
			old = next = again = '';
		}, 'saved; other devices have been signed out');
	};
</script>

<h1>{user.name}</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if done}<p role="status">{done}</p>{/if}

<h2>theme</h2>
<div class="row" role="group" aria-label="theme">
	{#each themes as t (t)}
		<button data-theme={t} aria-pressed={theme === t} class={{ main: theme === t }} onclick={() => choose(t)}>{t}</button>
	{/each}
	<button aria-pressed={theme === 'custom'} class={{ main: theme === 'custom' }} onclick={() => choose('custom')}>custom</button>
</div>
{#if theme === 'custom' && user.palette}
	<div class="colors">
		{#each parts as part (part)}
			<label class="row">
				<input
					type="color"
					value={hex(user.palette[part])}
					oninput={(e) => paint('custom', mixed(part, e.currentTarget.value))}
					onchange={(e) => choose('custom', mixed(part, e.currentTarget.value))}
				/>
				{part.replace('_', ' ')}
			</label>
		{/each}
	</div>
{/if}
<p class="dim">For these pages and the full app in the browser, on every device you sign in on. The app takes it when it opens.</p>

<h2>{user.password ? 'change password' : 'add a password'}</h2>
<form onsubmit={save}>
	{#if user.username}
		<input type="hidden" name="username" autocomplete="username" value={user.username} />
	{:else}
		<label>username <input name="username" autocomplete="username" autocapitalize="none" spellcheck="false" required bind:value={username} /></label>
	{/if}
	{#if user.password}
		<label>current password <input name="current" type="password" autocomplete="current-password" required bind:value={old} /></label>
	{/if}
	<label>new password (10 characters or more) <input name="new" type="password" autocomplete="new-password" minlength="10" required bind:value={next} /></label>
	<label>the same again <input name="again" type="password" autocomplete="new-password" required bind:value={again} /></label>
	<button>save</button>
</form>

{#if session.me?.google || user.google !== null}
	<h2>Google</h2>
	{#if user.google !== null}
		<p>You can sign in with {user.google || 'Google'}.</p>
		<button disabled={!user.password} onclick={() => attempt(() => api('DELETE', '/api/account/google'), 'removed')}>stop using Google</button>
		{#if !user.password}<p class="dim">Add a password first, or you couldn't sign in any more.</p>{/if}
	{:else}
		<button onclick={() => attempt(() => google({ add: true }), '')}>sign in with Google too</button>
	{/if}
{/if}

<h2>other devices</h2>
<button onclick={() => attempt(() => api('DELETE', '/api/account/sessions'), 'signed out everywhere else')}>sign out everywhere else</button>

<style>
	.colors { display: grid; grid-template-columns: repeat(auto-fill, minmax(10rem, 1fr)); gap: 0 1rem; }
	.colors input { width: 3.5rem; min-height: 2.4rem; padding: 0.2rem; }
</style>
