<script lang="ts">
	// everything there is, to add to the inventory
	import type { Snippet } from 'svelte';
	import Dialog from '#lib/Dialog.svelte';
	import ModList from '#lib/ModList.svelte';
	import Page from '#lib/Page.svelte';
	import { words } from '#lib/api.ts';
	import type { Play } from '#lib/play.svelte.ts';
	import { catalog, type Change, type Group, type Item, type ModKind, type Shelf } from '#lib/sheet.ts';

	let { play, close }: { play: Play; close: () => void } = $props();
	const s = $derived(play.sheet!);
	const names: Record<string, string> = { weapon: 'weapons', apparel: 'apparel', consumable: 'consumables', ammo: 'ammo', gear: 'gear', module: 'modules' };
	let shelf = $state('weapon');
	let find = $state('');
	let own = $state('');
	let target = $state<{ kind: ModKind; item: Item } | null>(null);

	function go(to: string) {
		shelf = to;
		find = '';
		target = null;
	}
	const tables: Record<string, string> = { weapon: 'weapons', apparel: 'apparel', consumable: 'consumables', ammo: 'ammo', gear: 'gear', module: 'robot_modules' };
	const amount = (kind: string, id: number) =>
		kind === 'ammo' ? ({ do: 'ammo', id, by: 1 } as const) : ({ do: 'stack', kind: kind as 'consumable' | 'gear', id, by: 1 } as const);
	const stacked = (kind: string) => ['consumable', 'ammo', 'gear'].includes(kind);
	const add = (kind: string, id: number): Change => (stacked(kind) ? amount(kind, id) : { do: 'add', kind: kind as 'weapon' | 'apparel' | 'module', id });
	function have(kind: string, id: number) {
		if (kind === 'weapon') return s.weapons.filter((w) => w.id === id).length;
		if (kind === 'apparel') return s.apparel.filter((w) => w.id === id).length;
		if (kind === 'module') return s.modules.filter((w) => w.id === id).length;
		const list = kind === 'ammo' ? s.ammo : kind === 'gear' ? s.gear : s.consumables;
		return play.now(
			list.filter((x) => x.id === id).reduce((sum, x) => sum + x.have, 0),
			amount(kind, id)
		);
	}
	/** Groups with only what's searched for. */
	function matching(groups: Group[], only: (i: Item) => boolean = () => true) {
		const f = find.trim().toLowerCase();
		return groups.map((g) => ({ name: g.name, items: g.items.filter((i) => only(i) && (!f || i.name.toLowerCase().includes(f))) })).filter((g) => g.items.length);
	}
	const modded = (shelves: Shelf[]) => shelves.filter((x) => x.kind === 'weapon' || x.kind === 'apparel');

	function addOwn(e: SubmitEvent) {
		e.preventDefault();
		if (!own.trim()) return;
		play.do({ do: 'add_misc', text: own.trim() });
		own = '';
	}
</script>

{#snippet search()}
	<label>search <input type="search" autocomplete="off" bind:value={find} /></label>
{/snippet}

{#snippet list(groups: Group[], row: Snippet<[Item]>)}
	{#each groups as g (g.name)}
		{#if g.name && !find.trim()}
			<details><summary>{g.name} <span class="dim">({g.items.length})</span></summary><ul>{#each g.items as i (i.id)}{@render row(i)}{/each}</ul></details>
		{:else}
			{#if g.name}<h2>{g.name}</h2>{/if}
			<ul>{#each g.items as i (i.id)}{@render row(i)}{/each}</ul>
		{/if}
	{:else}
		<p class="dim">nothing by that name</p>
	{/each}
{/snippet}

{#snippet thing(i: Item)}
	<li class="line">
		<span class="grow">{i.name} <span class="dim">{i.text}</span> <Page kind={tables[shelf]} id={i.id} /></span>
		{#if have(shelf, i.id)}<span class="dim">have {have(shelf, i.id)}</span>{/if}
		<button aria-label="add {i.name}" onclick={() => play.do(add(shelf, i.id))}>add</button>
	</li>
{/snippet}

{#snippet weaponMods(i: Item)}
	<li class="line"><button class="name grow" onclick={() => (target = { kind: 'weapon', item: i })}>{i.name}</button></li>
{/snippet}
{#snippet apparelMods(i: Item)}
	<li class="line"><button class="name grow" onclick={() => (target = { kind: 'apparel', item: i })}>{i.name}</button></li>
{/snippet}

<Dialog title="add things" {play} {close}>
	{#await catalog({ character: play.id })}
		<p class="dim">loading...</p>
	{:then c}
		<div class="kinds">
			{#each [...c.shelves.map((x) => x.kind), 'mods', ...(s.specific_junk ? ['junk'] : []), 'other'] as k (k)}
				<button aria-pressed={shelf === k} class={{ main: shelf === k }} onclick={() => go(k)}>{names[k] ?? k}</button>
			{/each}
		</div>
		{#if shelf === 'other'}
			<form onsubmit={addOwn}>
				<label>something of your own <input maxlength="300" autocomplete="off" bind:value={own} placeholder="rope x2" /></label>
				<button class="main" disabled={!own.trim()}>add</button>
			</form>
		{:else if shelf === 'junk'}
			{#each ['common', 'uncommon', 'rare'] as rarity, r (rarity)}
				<h2>{rarity}</h2>
				<ul>
					{#each c.materials.filter((m) => m.rarity === r) as m (m.name)}
						<li class="line">
							<span class="grow">{m.name}</span>
							<span class="dim">{play.now(s.materials.find((x) => x.name === m.name)?.have ?? 0, { do: 'material', name: m.name, by: 0 }) || ''}</span>
							<button aria-label="add {m.name}" onclick={() => play.do({ do: 'material', name: m.name, by: 1 })}>add</button>
						</li>
					{/each}
				</ul>
			{/each}
		{:else if shelf === 'mods'}
			{#if target}
				<div class="row"><button onclick={() => (target = null)}>&lt; back</button> <b>mods for {target.item.name}</b></div>
				<ModList {play} kind={target.kind} item={target.item.id} />
			{:else}
				<p class="dim">Mods go in the inventory; put them on by tapping the item on the sheet. For which item?</p>
				{@render search()}
				{#each modded(c.shelves) as x (x.kind)}
					{@render list(
						matching(x.groups, (i) => !!i.mods),
						x.kind === 'weapon' ? weaponMods : apparelMods
					)}
				{/each}
			{/if}
		{:else}
			{@render search()}
			{@render list(matching(c.shelves.find((x) => x.kind === shelf)?.groups ?? []), thing)}
		{/if}
	{:catch e}
		<p class="bad">{words(e)}</p>
	{/await}
</Dialog>

<style>
	.kinds { display: flex; flex-wrap: wrap; gap: 0.3rem; margin: 0.6rem 0; }
</style>
