<script lang="ts">
	import { onMount } from 'svelte';
	import Place from '#lib/Place.svelte';
	import { api, words, type Character } from '#lib/api.ts';
	import { session } from '#lib/me.svelte.ts';

	let characters = $state<Character[] | null>(null);
	let error = $state('');
	let placing = $state<Character | null>(null);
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
						level {c.level} {c.origin}{#if !c.ready}, not finished{/if}{user.gm ? ` · ${c.player.name}` : ''} · {c.party.name}
					</div>
				</div>
				<div class="row push">
					{#if c.ready}
						<a class="button main" href="/sheet?id={c.id}">open</a>
						<a class="button" data-sveltekit-reload href="/app/#{c.id}">full sheet</a>
					{:else}
						<a class="button main" href="/new?id={c.id}">go on</a>
					{/if}
				</div>
				<details>
					<summary>more</summary>
					<div class="row">
						{#if c.ready}<a class="button" href="/stores?id={c.id}">stores</a>{/if}
						{#if c.ready}<a class="button" href="/new?from={c.id}">new version</a>{/if}
						{#if user.gm}<button onclick={() => (placing = c)}>player / party</button>{/if}
						<a class="button" href="/history?id={c.id}">history</a>
						<button onclick={() => remove(c)}>delete</button>
					</div>
				</details>
			</li>
		{:else}
			<p class="dim">no characters yet</p>
		{/each}
	</ul>
	<p class="row">
		<a class="button" href="/new">new character</a>
		<a class="button" data-sveltekit-reload href="/app/#items">{user.gm ? 'custom items' : 'your own items'}</a>
		{#if user.gm}<a class="button" data-sveltekit-reload href="/app/#codex">npc codex</a>{/if}
		{#if user.gm}<a class="button" data-sveltekit-reload href="/app/#loot">loot tables</a>{/if}
		{#if user.gm}<a class="button" data-sveltekit-reload href="/app/#vehicles">vehicles</a>{/if}
		{#if user.gm}<a class="button" data-sveltekit-reload href="/app/#builder">campaign builder</a>{/if}
	</p>
	{#if placing}
		<Place
			character={placing}
			done={(changed) => {
				placing = null;
				if (changed) load();
			}}
		/>
	{/if}
{:else if !error}
	<p class="dim">loading...</p>
{/if}

<style>
	details { flex-basis: 100%; }
</style>
