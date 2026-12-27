<script lang="ts">
	import { onMount } from 'svelte';
	import { beforeNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import AddTo from '#lib/AddTo.svelte';
	import Attack from '#lib/Attack.svelte';
	import Fighter from '#lib/Fighter.svelte';
	import { api, words, type Named } from '#lib/api.ts';
	import { FightTable, type Line } from '#lib/fight.svelte.ts';
	import { session } from '#lib/me.svelte.ts';

	/** The last party looked at, in this browser (the party page's). */
	const LAST = 'fallout.party';
	let parties = $state<Named[] | null>(null);
	let picked = $state('');
	let list = $state<Line[] | null>(null);
	let name = $state('');
	let error = $state('');
	let play = $state.raw<FightTable | null>(null);
	let adding = $state(false);
	let first = $state('');
	let zone = $state('');
	let from = $state('');
	let deleting = $state('');

	const id = $derived(page.url.searchParams.get('id') ?? '');
	const f = $derived(play?.fight);
	const target = $derived(f?.who.find((c) => c.id === play!.form.target && c.kind !== 'vehicle'));
	const place = $derived(target ? (target.places.includes(play!.form.place) ? play!.form.place : (target.places[1] ?? target.places[0])) : '');
	/** By pairs: whose ranges are shown. */
	const near = $derived(f?.who.find((c) => c.id === (from || f.turn?.id)) ?? f?.who[0]);
	const band = (a: string, b: string) => f?.ranges.find(([x, y]) => (x === a && y === b) || (x === b && y === a))?.[2] ?? '';

	$effect(() => {
		if (!session.me?.ready) return;
		if (!id) {
			load();
			return;
		}
		const p = new FightTable(id);
		play = p;
		p.start();
		return () => {
			p.stop();
			play = null;
			adding = false;
		};
	});
	onMount(() => {
		const again = setInterval(() => {
			if (!id && picked && !document.hidden) look(picked);
		}, 8000);
		return () => clearInterval(again);
	});
	beforeNavigate((to) => {
		if (to.willUnload && play?.unsent) to.cancel();
	});

	async function load() {
		try {
			parties = (await api<Named[]>('GET', '/api/parties')).filter((p) => !/^0[0-]*$/.test(p.id));
			const last = localStorage.getItem(LAST);
			const one = parties.find((p) => p.id === last) ?? parties[0];
			if (one) await look(one.id);
		} catch (e) {
			error = words(e);
		}
	}
	async function look(party: string) {
		if (picked !== party) list = null;
		picked = party;
		localStorage.setItem(LAST, party);
		try {
			const now = await api<Line[]>('GET', `/api/gm/parties/${encodeURIComponent(party)}/fights`);
			if (picked === party) list = now;
			error = '';
		} catch (e) {
			error = words(e);
		}
	}
	async function create() {
		try {
			const made = await api<{ id: string }>('POST', `/api/gm/parties/${encodeURIComponent(picked)}/fights`, { name });
			name = '';
			await goto(`/fights?id=${made.id}`);
		} catch (e) {
			error = words(e);
		}
	}
	async function remove(l: Line) {
		deleting = '';
		try {
			await api('DELETE', `/api/gm/fights/${encodeURIComponent(l.id)}`);
		} catch (e) {
			error = words(e);
		}
		await look(picked);
	}
	function notes(was: string, text: string) {
		if (text !== was) play!.do({ do: 'notes', was, text });
	}
	function addZone() {
		play!.do({ do: 'add_zone', name: zone.trim() });
		zone = '';
	}
	function strike() {
		const { amount, kind, piercing } = play!.form;
		play!.do({ do: 'strike', target: target!.id, amount, kind, piercing, place });
	}
	const whole = (n: unknown) => Number.isInteger(n) && (n as number) >= 0;
</script>

<svelte:head><title>{f?.name ?? 'fights'} - fallout 2d20</title></svelte:head>

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if !session.me?.ready}
	<h1>fights</h1>
	<p>Your game isn't here yet. Make a key on the <a href="/accounts">accounts page</a>, and enter it in the desktop app.</p>
{:else if !id}
	<h1>fights</h1>
	{#if parties && !parties.length}
		<p>No party is online. Choose which in the desktop app, where it's connected to this server.</p>
	{:else if parties}
		{#if parties.length > 1}
			<select aria-label="which party" value={picked} onchange={(e) => look(e.currentTarget.value)}>
				{#each parties as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
			</select>
		{:else}
			<p>{parties[0].name}</p>
		{/if}
		<form class="row" onsubmit={(e) => { e.preventDefault(); create(); }}>
			<input class="grow" aria-label="name of a new fight" placeholder="a new fight" maxlength="100" autocomplete="off" bind:value={name} />
			<button>start planning</button>
		</form>
		{#if list}
			{#each list as l (l.id)}
				<div class="line">
					<span class="grow"><a href="/fights?id={l.id}"><b>{l.name}</b></a> <span class="dim">{l.state}</span></span>
					{#if deleting === l.id}
						<button onclick={() => remove(l)}>yes, delete</button>
						<button onclick={() => (deleting = '')}>keep</button>
					{:else}
						<button aria-label="delete {l.name}" onclick={() => (deleting = l.id)}>delete</button>
					{/if}
				</div>
			{:else}
				<p class="dim">no fights yet</p>
			{/each}
		{/if}
	{/if}
{:else}
	<p><a href="/fights">&lt; fights</a></p>
	{#if play}
		<div aria-live="polite">
			{#if play.waiting}<p class="bad">can't reach the server{play.unsent ? ': your changes are sent when it answers' : ''}</p>{/if}
			{#if play.error}<p class="bad">{play.error}</p>{/if}
			{#each play.notes as note, i (i)}
				<p class="card row">{note} <button class="push" onclick={() => play?.notes.splice(i, 1)}>ok</button></p>
			{/each}
		</div>
		{#if !f && !play.error}<p class="dim">loading...</p>{/if}
	{/if}
	{#if play && f}
		<h1>{f.name} <span class="dim">{f.party}</span></h1>
		<div class="bar">
			{#if f.ended}
				<span>ended</span>
				<button onclick={() => play!.do({ do: 'reopen' })}>reopen</button>
			{:else if f.started}
				<span class="grow"><b>{f.turn ? f.turn.name : 'nobody'}</b> <span class="dim">{f.state}</span></span>
				<button class="main" disabled={play.unsent} onclick={() => play!.do({ do: 'next', round: f.round, current: f.turn?.id ?? null })}>next turn</button>
			{:else}
				<span class="grow dim">{f.who.length ? 'not started' : 'nobody in the fight yet'}</span>
			{/if}
			<button onclick={() => (adding = true)}>add</button>
		</div>

		{#if !f.started && !f.ended && f.who.length}
			<section class="card" aria-label="start the fight">
				<label>
					who started it?
					<select bind:value={first}>
						<option value="">nobody: straight to round 1</option>
						{#each f.who.filter((c) => c.kind !== 'vehicle') as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
					</select>
				</label>
				<label class="row"><input type="checkbox" checked={f.variable} onchange={(e) => play!.do({ do: 'variable', on: e.currentTarget.checked, advantage: f.advantage })} /> variable initiative: everyone rolls combat dice</label>
				{#if f.variable}
					<select aria-label="advantage" value={f.advantage ?? ''} onchange={(e) => play!.do({ do: 'variable', on: true, advantage: e.currentTarget.value || null })}>
						<option value="">no advantage</option>
						<option value="party">the party has the advantage</option>
						<option value="enemies">the enemies have the advantage</option>
					</select>
				{/if}
				{#if f.budget}<p class="dim">{f.budget}</p>{/if}
				<button class="main" disabled={play.unsent} onclick={() => play!.do({ do: 'start', first: f.who.some((c) => c.id === first) ? first : null })}>start the fight</button>
			</section>
		{/if}

		<div class="sides">
			<div>
				{#if f.turn}
					<section class="card" aria-label="this turn">
						<h2>{f.turn.name}'s turn</h2>
						<Attack {play} fight={f} />
					</section>
				{/if}
				{#if f.who.some((c) => c.kind !== 'vehicle')}
					<section class="card" aria-label="damage">
						<h2>damage</h2>
						<label>
							to
							<select bind:value={() => target?.id ?? '', (v) => (play!.form.target = v)}>
								<option value="">pick somebody</option>
								{#each f.who.filter((c) => c.kind !== 'vehicle') as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
							</select>
						</label>
						<div class="form">
							<label>damage <input type="number" inputmode="numeric" min="0" max="999" bind:value={play.form.amount} /></label>
							<label>type <select bind:value={play.form.kind}>{#each f.damage_types as d, i (d)}<option value={i}>{d}</option>{/each}</select></label>
							<label>ignores DR <input type="number" inputmode="numeric" min="0" max="99" bind:value={play.form.piercing} /></label>
						</div>
						{#if target}
							<div class="row where">
								<select class="grow" aria-label="hit location" bind:value={() => place, (v) => (play!.form.place = v)}>{#each target.places as p (p)}<option>{p}</option>{/each}</select>
								<button disabled={play.unsent} onclick={() => play!.do({ do: 'place', target: target.id })}>roll d20</button>
								<button class="main" disabled={play.unsent || !whole(play.form.amount) || !whole(play.form.piercing)} onclick={strike}>apply</button>
							</div>
						{/if}
						{#if play.struck}<p aria-live="polite">{play.struck}</p>{/if}
					</section>
				{/if}
				<details class="card">
					<summary>range</summary>
					<div class="row">
						<button aria-pressed={!f.pairs} class={{ main: !f.pairs }} onclick={() => play!.do({ do: 'pairs', on: false })}>by zones</button>
						<button aria-pressed={f.pairs} class={{ main: f.pairs }} onclick={() => play!.do({ do: 'pairs', on: true })}>pair by pair</button>
					</div>
					{#if f.pairs}
						<label>
							from
							<select value={near?.id} onchange={(e) => (from = e.currentTarget.value)}>
								{#each f.who.filter((c) => !c.aboard) as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
							</select>
						</label>
						{#each f.who.filter((c) => near && c.id !== near.id && !c.aboard) as c (c.id)}
							<label class="line">
								<span class="grow">to {c.name}</span>
								<select class="short" value={band(near!.id, c.id)} onchange={(e) => play!.do({ do: 'range', a: near!.id, b: c.id, band: Number(e.currentTarget.value) })}>
									<option value="" disabled>?</option>
									{#each f.bands as b, i (b)}<option value={i}>{b}</option>{/each}
								</select>
							</label>
						{/each}
					{:else}
						<p class="dim">Same zone is Close, 1 zone apart Medium, 2 Long, 3 or more Extreme. Who's where is in the turn order.</p>
						<form class="row" onsubmit={(e) => { e.preventDefault(); addZone(); }}>
							<input class="grow" aria-label="name of a new zone" placeholder="a new zone" maxlength="100" autocomplete="off" bind:value={zone} />
							<button>add zone</button>
						</form>
						{#each f.zones as [id, name] (id)}
							<div class="line"><span class="grow">{name}</span> <button aria-label="remove {name}" onclick={() => play!.do({ do: 'remove_zone', id })}>remove</button></div>
						{/each}
						{#each f.apart as [a, b, n] (a + b)}
							<label class="line">
								<span class="grow">{f.zones.find((z) => z[0] === a)?.[1]} to {f.zones.find((z) => z[0] === b)?.[1]}</span>
								<select class="short" value={n} onchange={(e) => play!.do({ do: 'apart', a, b, zones: Number(e.currentTarget.value) })}>
									<option value={1}>1 zone</option><option value={2}>2 zones</option><option value={3}>3 or more</option>
								</select>
							</label>
						{/each}
					{/if}
				</details>
				<details class="card">
					<summary>notes and name</summary>
					<label>name <input maxlength="100" autocomplete="off" value={f.name} onchange={(e) => play!.do({ do: 'name', name: e.currentTarget.value })} /></label>
					<label>notes, for you only <textarea rows="4" value={f.notes} onchange={(e) => notes(f.notes, e.currentTarget.value)}></textarea></label>
				</details>
				{#if f.started}<button onclick={() => play!.do({ do: 'end' })}>end the fight</button>{/if}
				{#if f.ended}<p class="dim">XP for the NPCs, and what's on the bodies, are in the desktop app.</p>{/if}
			</div>
			<div class="order" role="group" aria-label="turn order">
				{#each f.who as c (c.id)}<Fighter {play} fight={f} {c} />{/each}
			</div>
		</div>
		{#if adding}<AddTo {play} fight={f} close={() => (adding = false)} />{/if}
	{/if}
{/if}

<style>
	h1 { margin-bottom: 0.4rem; }
	h2 { margin: 0 0 0.5rem; }
	form { max-width: none; }
	.bar { position: sticky; top: 0; z-index: 1; display: flex; align-items: center; gap: 0.6rem; background: var(--back); border-bottom: 1px solid var(--line); padding: 0.4rem 0; margin-bottom: 0.6rem; }
	.sides { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr)); gap: 0.6rem; align-items: start; }
	.sides > div { min-width: 0; }
	.sides .card:first-child { margin-top: 0; }
	.order { display: grid; gap: 0.6rem; }
	.form { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.6fr) minmax(0, 1fr); gap: 0.5rem; align-items: end; }
	.form label { margin: 0; }
	.where { margin-top: 0.6rem; flex-wrap: nowrap; }
	.where select { width: auto; }
	.short { width: auto; }
	.line { margin: 0; }
	p { overflow-wrap: anywhere; }
</style>
