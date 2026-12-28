<script lang="ts">
	// the mods that go on an item, to put in the inventory
	import { fits } from '#lib/sheet.ts';
	import { words } from '#lib/api.ts';
	import type { Play } from '#lib/play.svelte.ts';
	import type { ModKind } from '#lib/sheet.ts';

	let { play, kind, item, slot }: { play: Play; kind: ModKind; item: number; slot?: number } = $props();
	const have = (id: number) =>
		play.now(play.sheet?.mods.find((m) => m.kind === kind && m.id === id && m.for_id === item)?.have ?? 0, { do: 'carried_mod', kind, id, for_id: item, by: 0 });
</script>

{#await fits(kind, item, play.id)}
	<p class="dim">loading...</p>
{:then f}
	{#each f.slots.filter((s) => slot === undefined || s.id === slot) as s (s.id)}
		{#if slot === undefined}
			<h2>{s.name}</h2>
			{#if s.needs.length}<p class="dim">only with {s.needs.join(' or ')} on</p>{/if}
		{/if}
		<ul>
			{#each s.mods as m (m.id)}
				<li class="line">
					<span class="grow">{m.name} <span class="dim">{m.text}</span></span>
					{#if have(m.id)}<span class="dim">have {have(m.id)}</span>{/if}
					<button aria-label="add {m.name}" onclick={() => play.do({ do: 'carried_mod', kind, id: m.id, for_id: item, by: 1 })}>add</button>
				</li>
			{:else}
				<li class="dim">no mods listed</li>
			{/each}
		</ul>
	{/each}
{:catch e}
	<p class="bad">{words(e)}</p>
{/await}
