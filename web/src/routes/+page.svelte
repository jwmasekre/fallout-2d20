<script lang="ts">
	import { onMount } from 'svelte';
	import { api, words, type Character } from '#lib/api.ts';
	import { session } from '#lib/me.svelte.ts';

	let characters = $state<Character[] | null>(null);
	let error = $state('');
	const user = $derived(session.me!.user!);

	async function load() {
		try {
			characters = await api<Character[]>('GET', '/api/characters');
		} catch (e) {
			error = words(e);
		}
	}
	onMount(() => {
		if (session.me?.ready) load();
	});

	async function remove(c: Character) {
		if (!confirm(`Delete ${c.name || 'this character'}? Your GM can bring it back.`)) return;
		error = '';
		try {
			await api('DELETE', `/api/characters/${c.id}`);
			await load();
		} catch (e) {
			error = words(e);
		}
	}
</script>

<h1>{user.gm ? 'characters' : 'my characters'}</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}

{#if !session.me?.ready}
	{#if user.gm}
		<p>Your game isn't here yet. Make a key on the <a href="/accounts">accounts page</a>, and enter it in the desktop app.</p>
	{:else}
		<p>Your GM hasn't connected the game yet. Come back later.</p>
	{/if}
{:else if !user.gm && !user.player_id}
	<p>Your account has no player yet: ask your GM.</p>
{:else if characters}
	<ul>
		{#each characters as c (c.id)}
			<li class="card row">
				<div>
					<div>{c.name || '(no name)'}</div>
					<div class="dim">
						level {c.level} {c.origin}{#if !c.ready}, not finished{/if}{#if user.gm} · {c.player.name}{/if} · {c.party.name}
					</div>
				</div>
				<div class="row push">
					<a class="button main" data-sveltekit-reload href="/app/#{c.id}">open</a>
					<a class="button" href="/history?id={c.id}">history</a>
					<button onclick={() => remove(c)}>delete</button>
				</div>
			</li>
		{:else}
			<p class="dim">no characters yet</p>
		{/each}
	</ul>
	<p><a class="button" data-sveltekit-reload href="/app/#new">new character</a></p>
{:else if !error}
	<p class="dim">loading...</p>
{/if}
