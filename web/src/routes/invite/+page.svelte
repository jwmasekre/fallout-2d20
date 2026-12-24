<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { api, google, words, type Invite } from '#lib/api.ts';
	import { refresh, session } from '#lib/me.svelte.ts';

	let token = '';
	let invite = $state<Invite | null>(null);
	let username = $state('');
	let password = $state('');
	let again = $state('');
	let error = $state('');
	let busy = $state(false);

	onMount(async () => {
		token = location.hash.slice(1);
		try {
			invite = await api<Invite>('POST', '/api/invite', { token });
			username = invite.username ?? '';
		} catch (e) {
			error = words(e);
		}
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
	const accept = (e: SubmitEvent) => {
		e.preventDefault();
		if (password !== again) {
			error = "the two passwords aren't the same";
			return;
		}
		attempt(async () => {
			await api('POST', '/api/invite/accept', { token, username, password });
			await refresh();
			await goto('/', { replaceState: true });
		});
	};
</script>

<h1>{invite?.reset ? 'choose a new password' : 'welcome'}</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if invite}
	{#if session.me?.user}
		<p class="bad">You're signed in as {session.me.user.name}. This link is for {invite.player ?? 'someone'}'s own account.</p>
	{/if}
	{#if !invite.reset}
		<p>
			{#if invite.player}This makes your account, for the characters of <b>{invite.player}</b>.{:else}This makes your account.{/if}
			{#if invite.gm}You'll be a GM.{/if}
		</p>
		{#if session.me?.google}
			<p><button disabled={busy} onclick={() => attempt(() => google({ invite: token }))}>use my Google account</button></p>
			<p class="dim">or choose a username and password:</p>
		{/if}
	{/if}
	<form onsubmit={accept}>
		<label>
			username
			<input name="username" autocomplete="username" autocapitalize="none" spellcheck="false" required readonly={!!invite.username} bind:value={username} />
		</label>
		<label>password (10 characters or more) <input name="password" type="password" autocomplete="new-password" minlength="10" required bind:value={password} /></label>
		<label>the same again <input name="again" type="password" autocomplete="new-password" required bind:value={again} /></label>
		<button class="main" disabled={busy}>{invite.reset ? 'save' : 'make my account'}</button>
	</form>
{/if}
