<script lang="ts">
	// something for one or more characters, from everything there is
	import { onMount } from 'svelte';
	import Dialog from '#lib/Dialog.svelte';
	import { words } from '#lib/api.ts';
	import type { PartyTable } from '#lib/party.svelte.ts';
	import { catalog, type Catalog, type Item } from '#lib/sheet.ts';

	let { play, who, names, close }: { play: PartyTable; who: string[]; names: string; close: () => void } = $props();
	const shelves: Record<string, string> = { weapon: 'weapons', apparel: 'apparel', consumable: 'consumables', ammo: 'ammo', gear: 'gear', module: 'modules' };
	const MOST = 40;
	let find = $state('');
	let many = $state(1);
	let given = $state('');
	let all = $state.raw<Catalog | null>(null);
	let error = $state('');
	const list = $derived(all ? found(all) : []);
	onMount(() => {
		catalog({ party: play.id }).then((c) => (all = c), (e) => (error = words(e)));
	});
	const n = $derived(Number.isInteger(many) && many >= 1 && many <= 1000 ? many : 0);
	const stacked = (kind: string) => ['consumable', 'ammo', 'gear'].includes(kind);

	function found(c: Catalog) {
		const f = find.trim().toLowerCase();
		if (!f) return [];
		return c.shelves.flatMap((s) => s.groups.flatMap((g) => g.items.filter((i) => i.name.toLowerCase().includes(f)).map((item) => ({ kind: s.kind, item }))));
	}
	function give(kind: string, item: Item) {
		if (kind === 'ammo') play.do({ who, do: 'ammo', id: item.id, by: n });
		else if (stacked(kind)) play.do({ who, do: 'stack', kind: kind as 'consumable' | 'gear', id: item.id, by: n });
		else play.do({ who, do: 'add', kind: kind as 'weapon' | 'apparel' | 'module', id: item.id });
		given = `${item.name}${stacked(kind) && n > 1 ? ` x${n}` : ''}: given`;
	}
	function own() {
		play.do({ who, do: 'add_misc', text: find.trim() });
		given = `${find.trim()}: given`;
	}
</script>

<Dialog title="give something" {play} {close}>
	<p class="dim">to {names}{who.length > 1 ? ', each of them' : ''}</p>
	<label>what <input type="search" autocomplete="off" bind:value={find} placeholder="stimpak" /></label>
	<label>how many, of what comes in numbers <input type="number" inputmode="numeric" min="1" max="1000" bind:value={many} /></label>
	<p aria-live="polite">{given}</p>
	{#if error}
		<p class="bad">{error}</p>
	{:else if !all}
		<p class="dim">loading...</p>
	{:else}
		<ul>
			{#each list.slice(0, MOST) as x (`${x.kind} ${x.item.id}`)}
				<li class="line">
					<span class="grow">{x.item.name} <span class="dim">{shelves[x.kind] ?? x.kind}{x.item.text ? `: ${x.item.text}` : ''}</span></span>
					<button aria-label="give {x.item.name}" disabled={!n} onclick={() => give(x.kind, x.item)}>give</button>
				</li>
			{/each}
		</ul>
		{#if list.length > MOST}<p class="dim">and {list.length - MOST} more: write more of the name</p>{/if}
		{#if find.trim()}<p><button onclick={own}>give "{find.trim()}" as a thing of its own</button></p>{/if}
	{/if}
</Dialog>
