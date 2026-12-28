<script lang="ts">
	// the books and magazines they've read, and the perks those teach
	import Dialog from '#lib/Dialog.svelte';
	import Page from '#lib/Page.svelte';
	import { words } from '#lib/api.ts';
	import type { Play } from '#lib/play.svelte.ts';
	import { catalog, type Item } from '#lib/sheet.ts';

	let { play, close }: { play: Play; close: () => void } = $props();
	const s = $derived(play.sheet!);
	let find = $state('');

	/** Those they haven't read that are searched for. */
	function others(all: Item[]) {
		const f = find.trim().toLowerCase();
		return all.filter((x) => !s.reading.some((r) => r.id === x.id) && (!f || x.name.toLowerCase().includes(f) || x.text.toLowerCase().includes(f)));
	}
	const read = (id: number, on: boolean) => play.do({ do: 'read', id, on });
</script>

<Dialog title="publications read" {play} {close}>
	<p class="dim">
		Using a publication adds it here. A magazine's perk can be learned at the next level up, or it's forgotten; a rare book's at any level up after it, from the
		level it asks for.
	</p>
	{#each s.reading as x (x.id)}
		<div class="card">
			<p><b>{x.name}</b> <span class="dim">{x.says}</span></p>
			<p>{x.text} <Page kind="perks" id={x.id} /></p>
			<div class="row">
				{#if x.state === 'forgotten'}<button disabled={play.unsent} onclick={() => read(x.id, true)}>read again</button>{/if}
				<button disabled={play.unsent} aria-label="remove {x.name}" onclick={() => read(x.id, false)}>remove</button>
			</div>
		</div>
	{:else}
		<p>nothing read yet</p>
	{/each}
	<h2>something they've read already</h2>
	<label>search <input type="search" autocomplete="off" bind:value={find} /></label>
	{#await catalog({ character: play.id })}
		<p class="dim">loading...</p>
	{:then c}
		<ul>
			{#each others(c.publications) as x (x.id)}
				<li class="line">
					<span class="grow">{x.name} <span class="dim">{x.text}</span></span>
					<button disabled={play.unsent} aria-label="add {x.name}" onclick={() => read(x.id, true)}>add</button>
				</li>
			{:else}
				<li class="dim">nothing by that name</li>
			{/each}
		</ul>
	{:catch e}
		<p class="bad">{words(e)}</p>
	{/await}
</Dialog>
