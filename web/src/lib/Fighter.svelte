<script lang="ts">
	// one of a fight, in the turn order
	import Count from '#lib/Count.svelte';
	import type { Act, Fight, FightTable, One } from '#lib/fight.svelte.ts';
	import type { Told } from '#lib/sheet.ts';

	let { play, fight, c }: { play: FightTable; fight: Fight; c: One } = $props();
	let place = $state('');
	let leaving = $state(false);

	const health = $derived<Act & { by: number }>({ do: 'health', id: c.id, by: 0 });
	const luck = $derived<Act & { by: number }>({ do: 'luck', id: c.id, by: 0 });
	const says = $derived(c.dead ? 'dead' : c.dying ? 'dying' : c.out ? 'defeated' : '');
	/** Each place once, with how often. */
	const hurt = $derived([...new Map(c.injuries.map((i) => [i.place, i.effect]))].map(([name, effect]) => ({ name, effect, n: c.injuries.filter((i) => i.place === name).length })));
	const leads = $derived(!c.with);
	const order = $derived(c.roll ?? c.initiative);
	const injury = (name: string, by: number) => play.do({ do: 'injury', id: c.id, place: name, by });
</script>

{#snippet told(list: Told[])}
	{#each list as t, i (i)}<p><b>{t.name}</b>{t.name && t.text ? ': ' : ''}<span class="text">{t.text}</span></p>{/each}
{/snippet}

{#snippet tie(of: [boolean, boolean])}
	<div class="row">
		<span class="bad">a tie{c.roll === null ? ': you decide who goes first' : ': they choose'}</span>
		<button aria-label="{c.name} goes earlier" disabled={!of[0] || play.unsent} onclick={() => play.do({ do: 'tie', id: c.id, up: true })}>earlier</button>
		<button aria-label="{c.name} goes later" disabled={!of[1] || play.unsent} onclick={() => play.do({ do: 'tie', id: c.id, up: false })}>later</button>
	</div>
{/snippet}

<section class={['card', { now: c.now, ours: c.ours, with: !leads }]} aria-label={c.name} aria-current={c.now ? 'true' : undefined}>
	<div class="row">
		{#if !leads}<span class="dim">{c.grouped ? 'group' : 'with'}</span>{/if}
		<b class={{ out: c.out }}>{c.name}</b>
		{#if says}<span class="bad">{says}</span>{/if}
		{#if c.missing}<span class="bad">not in the party any more</span>{/if}
		{#if c.aboard}<span class="dim">{c.aboard}</span>{/if}
		{#if leads && c.kind !== 'vehicle'}<span class="push dim">{order}{c.roll === null ? '' : ' rolled'}</span>{/if}
	</div>
	{#if c.tie && !fight.ended && fight.round <= 1}{@render tie(c.tie)}{/if}
	{#if !c.missing}
		<div class="vitals">
			<Count tight label="health" value={play.now(c.health, health)} max={c.max_health} change={(by) => play.do({ do: 'health', id: c.id, by })} />
			{#if c.kind !== 'vehicle'}
				<Count tight label="luck" value={play.now(c.luck, luck)} max={c.max_luck ?? undefined} change={(by) => play.do({ do: 'luck', id: c.id, by })} />
			{/if}
			{#if c.rads}<span class="dim">{c.rads} rads</span>{/if}
		</div>
		{#each hurt as h (h.name)}
			<div class="row">
				<span class="bad grow">{h.name} injured{h.n > 1 ? ` x${h.n}` : ''}: {h.effect}</span>
				<button aria-label="{c.name}: {h.name} treated" disabled={play.unsent} onclick={() => injury(h.name, -1)}>treated</button>
			</div>
		{/each}
		{#each c.rules as r (r)}<p class="bad">{r}</p>{/each}
	{/if}
	{#if !fight.pairs && fight.zones.length && !c.aboard && (leads || !c.grouped)}
		<label class="zone">
			<span class="dim">in</span>
			<select aria-label="{c.name}: zone" value={c.zone ?? ''} onchange={(e) => play.do({ do: 'zone', id: c.id, zone: e.currentTarget.value || null })}>
				<option value="">no zone</option>
				{#each fight.zones as [id, name] (id)}<option value={id}>{name}</option>{/each}
			</select>
		</label>
	{/if}
	<details>
		<summary>more</summary>
		{#if c.tie && !fight.ended && fight.round > 1}{@render tie(c.tie)}{/if}
		{#if c.line}<p>{c.line}</p>{/if}
		<p class="facts">{#each c.facts as f, i (i)}<span>{f.name} <b>{f.text}</b></span>{/each}</p>
		{#each c.remarks as r, i (i)}<p class="dim">{r}</p>{/each}
		{@render told(c.attacks)}
		{@render told(c.abilities)}
		{#if c.character}<p><a href="/sheet?id={c.character}">their sheet</a></p>{/if}
		<div class="row pick">
			<select aria-label="{c.name}: where injured" bind:value={place}>
				<option value="">injured at...</option>
				{#each c.slots as s (s)}<option>{s}</option>{/each}
			</select>
			<button disabled={!place || play.unsent} onclick={() => { injury(place, 1); place = ''; }}>+ injury</button>
		</div>
		{#if leads && c.kind !== 'vehicle'}
			<div class="vitals">
				<Count label="initiative" value={order} max={99} change={(by) => play.do({ do: 'initiative', id: c.id, to: Math.max(0, order + by) })} />
			</div>
		{/if}
		<div class="row">
			{#if c.kind === 'character'}
				<button disabled={c.dead || play.unsent} onclick={() => play.do({ do: 'dying', id: c.id, on: !c.dying })}>{c.dying ? 'stable' : 'dying'}</button>
			{/if}
			<button disabled={play.unsent} onclick={() => play.do({ do: 'dead', id: c.id, on: !c.dead })}>{c.dead ? 'not dead' : 'dead'}</button>
			{#if c.grouped || fight.who.some((x) => x.grouped && x.with === c.id)}
				<button disabled={play.unsent} onclick={() => play.do({ do: 'ungroup', id: c.id })}>split the group</button>
			{:else if c.alike}
				<button disabled={play.unsent} onclick={() => play.do({ do: 'group', id: c.id })}>group with {c.alike} like it</button>
			{/if}
			{#if leaving}
				<button disabled={play.unsent} onclick={() => play.do({ do: 'remove', id: c.id })}>yes, out of the fight</button>
				<button onclick={() => (leaving = false)}>no</button>
			{:else}
				<button onclick={() => (leaving = true)}>remove</button>
			{/if}
		</div>
		{#if c.kind === 'vehicle'}<p class="dim">Driving it, and hits on it, are in the desktop app.</p>{/if}
	</details>
</section>

<style>
	.card { margin: 0; min-width: 0; }
	.ours { border-width: 3px; }
	.with { margin-left: 1rem; }
	.now { outline: 2px solid var(--accent); outline-offset: 1px; }
	.out { text-decoration: line-through; }
	.vitals { display: flex; flex-wrap: wrap; gap: 0.3rem 0.6rem; align-items: center; margin: 0.4rem 0; }
	.zone { display: flex; align-items: center; gap: 0.6rem; margin: 0.4rem 0; }
	.facts { display: flex; flex-wrap: wrap; gap: 0 1.2rem; }
	.pick select { flex: 1; min-width: 9rem; width: auto; }
	details .row { margin: 0.5rem 0; }
	p { overflow-wrap: anywhere; }
	.text { white-space: pre-wrap; }
</style>
