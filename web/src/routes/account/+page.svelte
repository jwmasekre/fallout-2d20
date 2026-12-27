<script lang="ts">
	import { api, google, words } from '#lib/api.ts';
	import { refresh, session } from '#lib/me.svelte.ts';
	import { paint, themes } from '#lib/theme.ts';

	const user = $derived(session.me!.user!);
	let current = $state('');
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
	async function choose(t: string) {
		const was = theme;
		error = done = '';
		user.theme = t;
		paint(t);
		try {
			await api('PUT', '/api/account/theme', { theme: t });
		} catch (e) {
			// (unless another was tapped since)
			if (user.theme === t) paint((user.theme = was));
			error = words(e);
		}
	}
	const save = (e: SubmitEvent) => {
		e.preventDefault();
		if (next !== again) {
			error = "the two passwords aren't the same";
			return;
		}
		attempt(async () => {
			await api('POST', '/api/account/password', { current, username, new: next });
			current = next = again = '';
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
</div>
<p class="dim">For these pages, on every device you sign in on. The full app has its own, in its settings.</p>

<h2>{user.password ? 'change password' : 'add a password'}</h2>
<form onsubmit={save}>
	{#if user.username}
		<input type="hidden" name="username" autocomplete="username" value={user.username} />
	{:else}
		<label>username <input name="username" autocomplete="username" autocapitalize="none" spellcheck="false" required bind:value={username} /></label>
	{/if}
	{#if user.password}
		<label>current password <input name="current" type="password" autocomplete="current-password" required bind:value={current} /></label>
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
