<script lang="ts">
	import { beforeNavigate } from '$app/navigation';
	import Cast from '#lib/Cast.svelte';
	import Finds from '#lib/Finds.svelte';
	import { api, words, type Named } from '#lib/api.ts';
	import { session } from '#lib/me.svelte.ts';
	import { RollTable, tables, type Table, type Tables } from '#lib/rolls.svelte.ts';

	/** The last party looked at, in this browser (the party page's). */
	const LAST = 'fallout.party';
	let parties = $state.raw<Named[] | null>(null);
	let all = $state.raw<Tables | null>(null);
	let picked = $state('');
	let error = $state('');
	let play = $state.raw<RollTable | null>(null);
	let sort = $state<'loot' | 'encounters'>('loot');
	let chosen = $state({ loot: '', encounters: '' });
	let times = $state(1);
	let draws = $state(1);
	let keep = $state(false);
	let check = $state(true);
	let into = $state('');
	let with_party = $state(true);

	const r = $derived(play?.rolls);
	const list = $derived(all?.[sort] ?? []);
	const t = $derived(list.find((x) => x.id === chosen[sort]) ?? list[0]);
	const groups = $derived([...new Set(list.map((x) => x.category))]);
	const n = $derived(Math.min(20, Math.max(1, Math.trunc(times || 1))));
	const cards = $derived(Math.min(5, Math.max(1, Math.trunc(draws || 1))));
	const busy = $derived(play?.unsent ?? true);
	const there = $derived(r?.fights.some(([id]) => id === into) ? into : '');

	$effect(() => {
		if (session.me?.ready) load();
	});
	$effect(() => {
		if (!picked) return;
		const p = new RollTable(picked);
		play = p;
		p.start();
		return () => {
			p.stop();
			play = null;
		};
	});
	beforeNavigate((to) => {
		if (to.willUnload && play?.unsent) to.cancel();
	});

	async function load() {
		try {
			const [p, t] = await Promise.all([api<Named[]>('GET', '/api/parties'), tables()]);
			parties = p.filter((p) => !/^0[0-]*$/.test(p.id));
			all = t;
			const last = localStorage.getItem(LAST);
			picked = (parties.find((p) => p.id === last) ?? parties[0])?.id ?? '';
		} catch (e) {
			error = words(e);
		}
	}
	function pick(party: string) {
		picked = party;
		localStorage.setItem(LAST, party);
	}
	function roll(t: Table) {
		if (sort === 'loot') play?.do({ do: 'loot', table: t.id, times: n });
		else play?.do({ do: 'encounter', table: t.id, keep, check: t.check && check, draws: cards });
	}
	function open(id: string) {
		chosen[sort] = id;
	}
</script>

<svelte:head><title>rolls - fallout 2d20</title></svelte:head>

<h1>rolls</h1>
<p class="dim">
	To make your own: <a data-sveltekit-reload href="/app/#loot">loot tables</a>{#if picked}, or <a data-sveltekit-reload href="/app/#campaign/{picked}">encounter tables</a>, under "random encounters"{/if}.
</p>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if !session.me?.ready}
	<p>Your game isn't here yet. Make a key on the <a href="/accounts">accounts page</a>, and enter it in the desktop app.</p>
{:else if parties && !parties.length}
	<p>No party is online. Choose which in the desktop app, where it's connected to this server.</p>
{:else if parties && all}
	{#if parties.length > 1}
		<select aria-label="which party" value={picked} onchange={(e) => pick(e.currentTarget.value)}>
			{#each parties as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
		</select>
	{:else}
		<p>{parties[0].name}</p>
	{/if}
	<div class="row tabs">
		<button class={{ main: sort === 'loot' }} aria-pressed={sort === 'loot'} onclick={() => (sort = 'loot')}>loot</button>
		<button class={{ main: sort === 'encounters' }} aria-pressed={sort === 'encounters'} onclick={() => (sort = 'encounters')}>encounters</button>
	</div>
	{#if play}
		<div aria-live="polite">
			{#if play.waiting}<p class="bad">can't reach the server{play.unsent ? ': your changes are sent when it answers' : ''}</p>{/if}
			{#if play.error}<p class="bad">{play.error}</p>{/if}
			{#if play.fight}<p class="card">The fight is set up: <a href="/fights?id={play.fight}">open it</a></p>{/if}
		</div>
	{/if}
	<div class="sides">
		<section class="card" aria-label="the tables">
			{#if t}
				<label>
					table
					<select value={t.id} onchange={(e) => open(e.currentTarget.value)}>
						{#each groups as g (g)}<optgroup label={g}>{#each list.filter((x) => x.category === g) as x (x.id)}<option value={x.id}>{x.name}</option>{/each}</optgroup>{/each}
					</select>
				</label>
				{#if t.note}<p class="dim">{t.note}</p>{/if}
				{#if sort === 'loot'}
					<div class="row">
						<button class="main" disabled={busy} onclick={() => roll(t)}>{t.d20s ? `roll ${t.d20s}d20` : 'find it'}</button>
						<label class="row">times <input class="few" type="number" inputmode="numeric" min="1" max="20" bind:value={times} /></label>
					</div>
				{:else}
					{#if t.check}<label class="row"><input type="checkbox" bind:checked={check} /> first see if anything happens (1 CD: an Effect)</label>{/if}
					<div class="row">
						<button class="main" disabled={busy} onclick={() => roll(t)}>{t.deck ? 'draw' : `roll ${t.d20s}d20`}</button>
						{#if t.deck}<label class="row">cards <input class="few" type="number" inputmode="numeric" min="1" max="5" bind:value={draws} /></label>{/if}
					</div>
					{#if t.deck && r}
						<p class="dim">{r.out.length} of 52 cards are out</p>
						<button disabled={busy || !r.out.length} onclick={() => play?.do({ do: 'shuffle' })}>shuffle them back in</button>
					{:else}
						<label class="row"><input type="checkbox" bind:checked={keep} /> add to what's already there</label>
					{/if}
				{/if}
				<details>
					<summary>what's on it</summary>
					{#each t.rows as row, i (i)}
						<div class="line">
							<span class="roll">{row.roll}{#if row.chance}<br /><small class="dim">{row.chance}</small>{/if}</span>
							<span class="grow">
								{#each row.results as x, k (k)}
									<span class="result">
										{x.text}
										{#if x.remark}<span class="dim">{x.remark}</span>{/if}
										{#if x.target && list.some((y) => y.id === x.target)}<button aria-label="open the table for {x.text}" onclick={() => open(x.target!)}>&gt;</button>{/if}
									</span>
								{/each}
							</span>
							{#if sort === 'encounters'}
								{#if t.deck && r?.out.includes(row.value)}
									<button aria-label="put back {row.roll}" disabled={busy} onclick={() => play?.do({ do: 'card', card: row.value, out: false })}>put back</button>
								{:else}
									<button aria-label="use {row.roll}" disabled={busy} onclick={() => play?.do({ do: 'use', table: t.id, value: row.value })}>use</button>
								{/if}
							{/if}
						</div>
					{/each}
				</details>
			{:else}
				<p class="dim">The tables aren't here yet: they come from the desktop app, within a minute of connecting.</p>
			{/if}
		</section>
		{#if r && play}
			{#if sort === 'loot'}
				<section class="card" aria-label="found">
					<h2>found</h2>
					<Finds finds={r.finds} takers={r.takers} {busy} act={(act) => play?.do({ do: 'finds', act })} />
				</section>
			{:else}
				<section class="card" aria-label="what happens">
					<h2>what happens</h2>
					{#if play.check}<p aria-live="polite">{play.check.text}</p>{/if}
					{#each r.scene as s (s.at)}
						<div class="scene">
							<div class="row">
								<b class="grow">{s.title}</b>
								{#if s.card !== null}<button disabled={busy} onclick={() => play?.do({ do: 'card', card: s.card!, out: false })}>put it back</button>{/if}
								<button aria-label="take off: {s.title}" disabled={busy} onclick={() => play?.do({ do: 'skip', at: s.at, title: s.title })}>x</button>
							</div>
							<p class="dim">{s.path}</p>
							{#if s.text}<p>{s.text}</p>{/if}
							{#each s.who as w, who (who)}
								<div class="line">
									<input type="checkbox" aria-label="{w.name} goes into the fight" checked={w.on} disabled={busy} onchange={(e) => play?.do({ do: 'cast', at: s.at, title: s.title, who, on: e.currentTarget.checked })} />
									<Cast {w} {busy} change={(c) => play?.do({ do: 'cast', at: s.at, title: s.title, who, ...c })} />
								</div>
							{/each}
						</div>
					{:else}
						<p class="dim">nothing yet</p>
					{/each}
					{#if r.scene.length}
						{#if r.worth}<p>{r.worth}</p>{/if}
						<label>set it up as <select value={there} onchange={(e) => (into = e.currentTarget.value)}><option value="">a new fight</option>{#each r.fights as [id, name] (id)}<option value={id}>more for {name}</option>{/each}</select></label>
						<label class="row"><input type="checkbox" bind:checked={with_party} /> with the party</label>
						<div class="row">
							<button class="main" disabled={busy || !r.fighting} onclick={() => play?.do({ do: 'fight', into: there || null, with_party })}>set up the fight</button>
							<button disabled={busy} onclick={() => play?.do({ do: 'quiet' })}>clear</button>
						</div>
					{/if}
				</section>
			{/if}
		{/if}
	</div>
{:else if !error}
	<p class="dim">loading...</p>
{/if}

<style>
	.tabs { margin: 0.8rem 0; }
	.few { width: 5rem; }
	.roll { width: 5rem; flex: none; }
	.result { display: block; }
	.scene { margin: 0.8rem 0; }
	section h2 { margin-top: 0; }
	summary { min-height: 2.75rem; padding: 0.6rem 0; cursor: pointer; }
	@media (min-width: 60rem) {
		.sides { display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; align-items: start; }
	}
</style>
