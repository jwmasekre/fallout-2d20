<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { api, google, words } from '#lib/api.ts';
	import { refresh, session } from '#lib/me.svelte.ts';

	const PROBLEMS: Record<string, string> = {
		unknown: "That Google account isn't known here. Ask your GM for an invite link.",
		taken: 'That Google account is already used by another account here.',
		invite: 'That link has been used or has expired: ask your GM for a new one.',
		cancelled: 'Signing in with Google was cancelled.',
		google: "Signing in with Google didn't work. Try again."
	};
	let username = $state('');
	let password = $state('');
	let busy = $state(false);
	let error = $state(PROBLEMS[page.url.searchParams.get('problem') ?? ''] ?? '');

	$effect(() => {
		if (session.me?.user) goto(page.url.searchParams.has('problem') ? '/account' : '/', { replaceState: true });
	});

	async function attempt(what: () => Promise<unknown>) {
		busy = true;
		error = '';
		try {
			await what();
		} catch (e) {
			error = words(e);
		}
		busy = false;
	}
	const signIn = (e: SubmitEvent) => {
		e.preventDefault();
		attempt(async () => {
			await api('POST', '/api/login', { username, password });
			await refresh();
		});
	};
</script>

<h1>sign in</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
<form onsubmit={signIn}>
	<label>username <input name="username" autocomplete="username" autocapitalize="none" spellcheck="false" required bind:value={username} /></label>
	<label>password <input name="password" type="password" autocomplete="current-password" required bind:value={password} /></label>
	<div class="row">
		<button class="main" disabled={busy}>sign in</button>
		{#if session.me?.google}
			<button type="button" disabled={busy} onclick={() => attempt(() => google())}>sign in with Google</button>
		{/if}
	</div>
</form>
<p class="dim">No account, or forgot your password? Ask your GM for a link.</p>
