<script lang="ts">
	// somebody for the fight: the party's own, and the codex's NPCs
	import { onMount } from 'svelte';
	import Dialog from '#lib/Dialog.svelte';
	import { words } from '#lib/api.ts';
	import { codex, type CodexLine, type Fight, type FightTable } from '#lib/fight.svelte.ts';

	let { play, fight, close }: { play: FightTable; fight: Fight; close: () => void } = $props();
	const MOST = 40;
	let followers = $state(true);
	let find = $state('');
	let many = $state(1);
	let grouped = $state(false);
	let added = $state('');
	let all = $state.raw<CodexLine[] | null>(null);
	let error = $state('');
	onMount(() => {
		codex().then((c) => (all = c), (e) => (error = words(e)));
	});
	const f = $derived(find.trim().toLowerCase());
	const list = $derived(f && all ? all.filter((n) => `${n.name} ${n.words}`.toLowerCase().includes(f)) : []);
	const n = $derived(Number.isInteger(many) && many >= 1 && many <= 20 ? many : 0);

	function characters(who: string[]) {
		play.do({ do: 'add_characters', who, followers });
	}
	function npc(x: CodexLine) {
		play.do({ do: 'add_npc', kind: x.kind, id: x.id, count: n, grouped: grouped && n > 1 });
		added = `${x.name}${n > 1 ? ` x${n}` : ''}: added`;
	}
</script>

<Dialog title="add to the fight" {play} {close}>
	{#if fight.characters.length}
		<h2>the party</h2>
		<label class="row"><input type="checkbox" bind:checked={followers} /> with their companions and allies</label>
		{#if fight.characters.length > 1}<button class="main" onclick={() => characters(fight.characters.map((c) => c.id))}>add all of them</button>{/if}
		<ul>
			{#each fight.characters as c (c.id)}
				<li class="line"><span class="grow">{c.name}</span> <button aria-label="add {c.name}" onclick={() => characters([c.id])}>add</button></li>
			{/each}
		</ul>
	{/if}
	{#if fight.npcs.length}
		<h2>party npcs</h2>
		<ul>
			{#each fight.npcs as c (c.id)}
				<li class="line">
					<span class="grow">{c.name} <span class="dim">{c.role}</span></span>
					<button aria-label="add {c.name}" onclick={() => play.do({ do: 'add_party_npc', id: c.id })}>add</button>
				</li>
			{/each}
		</ul>
	{/if}
	<h2>from the codex</h2>
	<label>who <input type="search" autocomplete="off" bind:value={find} placeholder="radroach" /></label>
	<div class="row">
		<label class="many">how many <input type="number" inputmode="numeric" min="1" max="20" bind:value={many} /></label>
		{#if n > 1}<label class="row"><input type="checkbox" bind:checked={grouped} /> in groups of up to 5 that act as one</label>{/if}
	</div>
	<p aria-live="polite">{added}</p>
	{#if fight.budget}<p class="dim">so far: {fight.budget}</p>{/if}
	{#if error}
		<p class="bad">{error}</p>
	{:else if !all}
		<p class="dim">loading...</p>
	{:else if !all.length}
		<p class="dim">The codex isn't here yet: it comes from the desktop app, within a minute of connecting.</p>
	{:else}
		<ul>
			{#each list.slice(0, MOST) as x (`${x.kind} ${x.id}`)}
				<li class="line">
					<span class="grow">{x.name} <span class="dim">{x.text}</span></span>
					<button aria-label="add {x.name}" disabled={!n || play.unsent} onclick={() => npc(x)}>add</button>
				</li>
			{/each}
		</ul>
		{#if list.length > MOST}<p class="dim">and {list.length - MOST} more: write more of the name</p>{/if}
		{#if f && !list.length}<p class="dim">nobody by that name</p>{/if}
	{/if}
</Dialog>

<style>
	ul { list-style: none; margin: 0; padding: 0; }
	.many { max-width: 8rem; }
</style>
