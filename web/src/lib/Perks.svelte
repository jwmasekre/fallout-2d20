<script lang="ts">
	// the perks to choose from, for a level up or down and for a new character
	import Page from '#lib/Page.svelte';
	import type { PerkCard, Pick } from '#lib/sheet.ts';

	let { cards, up, busy, take, flag }: { cards: PerkCard[]; up: boolean; busy: boolean; take: (pick: Pick) => void; flag: (id: number, on: boolean) => void } = $props();
	const special = ['STR', 'PER', 'END', 'CHA', 'INT', 'AGI', 'LCK'];

	// the list of perks
	let find = $state('');
	let able = $state(true);
	let marked = $state(false);
	let needs = $state('');
	let read = $state(false);
	/** Flags tapped here: the list was made before. */
	let flags = $state<Record<number, boolean>>({});

	// the perk that's open, and its own decision
	let open = $state<number | null>(null);
	let chosen = $state(-1);
	let split = $state(false);
	let first = $state('');
	let second = $state('');

	const flagged = (p: PerkCard) => flags[p.id] ?? p.flagged;
	/** They can take a perk from something they read: only then there's a box for it. */
	const publications = $derived(cards.some((p) => p.read && !p.why.length));
	const shown = $derived.by(() => {
		const f = find.trim().toLowerCase();
		return (cards).filter(
			(p) =>
				(!able || !p.why.length) &&
				(!marked || flagged(p)) &&
				(!read || !publications || (p.read && !p.why.length)) &&
				(!needs || (needs === 'none' ? !p.needs.length : p.needs.includes(needs))) &&
				(!f || p.name.toLowerCase().includes(f) || p.text.toLowerCase().includes(f))
		);
	});


	function show(id: number | null) {
		open = open === id ? null : id;
		chosen = -1;
		split = false;
		first = second = '';
	}
	/** The decision for a perk, once it's made. */
	function detail(p: PerkCard): unknown {
		if (!p.ask) return 'none';
		if (split) return first && second && first !== second ? { skilled: { two: [first, second] } } : null;
		const only = p.ask.choices.length === 1 && !p.ask.choices[0].name;
		return p.ask.choices[only ? 0 : chosen]?.detail ?? null;
	}
	function choose(p: PerkCard) {
		const d = detail(p);
		if (d === null || busy) return;
		show(null);
		take({ id: p.id, detail: d });
	}
	function mark(p: PerkCard) {
		flags[p.id] = !flagged(p);
		flag(p.id, flags[p.id]);
	}
</script>

{#if up}
	<label>search <input type="search" autocomplete="off" bind:value={find} /></label>
	<div class="row">
		<label class="check"><input type="checkbox" bind:checked={able} /> only ones you can take</label>
		<label class="check"><input type="checkbox" bind:checked={marked} /> only flagged</label>
		{#if publications}<label class="check"><input type="checkbox" bind:checked={read} /> only publications</label>{/if}
		<select aria-label="attribute needed" bind:value={needs}>
			<option value="">needs anything</option>
			{#each special as a (a)}<option value={a}>needs {a}</option>{/each}
			<option value="none">needs no attribute</option>
		</select>
	</div>
{/if}
<ul>
	{#each shown as p (p.id)}
		<li class={{ card: true, open: open === p.id }}>
			<div class="row">
				<button class="name grow" aria-expanded={open === p.id} onclick={() => show(p.id)}>
					{p.name}{p.ranks > 1 ? ` (${p.rank} of ${p.ranks})` : p.rank && up ? ' (taken)' : ''}
				</button>
				{#if up}<button aria-pressed={flagged(p)} class={{ main: flagged(p) }} aria-label="flag {p.name}" onclick={() => mark(p)}>{flagged(p) ? 'flagged' : 'flag'}</button>{/if}
			</div>
			{#each p.why as w (w)}<p class="bad">{w}</p>{/each}
			<p class={{ text: true, dim: true, short: open !== p.id }}>{p.text}</p>
			{#if open === p.id}<p><Page kind="perks" id={p.id} /></p>{/if}
			{#if open === p.id && !p.why.length}
				{#if p.ask}
					<p>{p.ask.text}</p>
					{#if p.ask.two.length}
						<label class="check"><input type="checkbox" bind:checked={split} disabled={!p.ask.choices.length} /> one rank in each of two</label>
					{/if}
					{#if split}
						<div class="row">
							<select aria-label="first skill" bind:value={first}>
								<option value="">first skill...</option>
								{#each p.ask.two as k (k.key)}<option value={k.key}>{k.name}</option>{/each}
							</select>
							<select aria-label="second skill" bind:value={second}>
								<option value="">second skill...</option>
								{#each p.ask.two.filter((k) => k.key !== first) as k (k.key)}<option value={k.key}>{k.name}</option>{/each}
							</select>
						</div>
					{:else if p.ask.choices.length && p.ask.choices[0].name}
						<select aria-label={p.ask.text} bind:value={chosen}>
							<option value={-1}>choose...</option>
							{#each p.ask.choices as c, i (i)}<option value={i}>{c.name}</option>{/each}
						</select>
					{/if}
				{/if}
				<p><button class="main" disabled={busy || detail(p) === null} onclick={() => choose(p)}>{up ? 'take' : 'give back'} {p.name}</button></p>
			{/if}
		</li>
	{:else}
		<li class="dim">{cards.length ? 'no perks match' : up ? 'no perk can be taken' : 'no perk can be given back'}</li>
	{/each}
</ul>

<style>
	.check { margin: 0.3rem 0; }
	.card { background: none; }
	.open { border-color: var(--text); }
	.text { white-space: pre-wrap; overflow-wrap: anywhere; }
	.short { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
	select { width: auto; max-width: 100%; flex: 1 1 10rem; }
</style>
