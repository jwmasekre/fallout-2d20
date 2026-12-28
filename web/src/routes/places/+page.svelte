<script lang="ts">
	import { onMount } from 'svelte';
	import { beforeNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import Search from '#lib/Search.svelte';
	import Standing from '#lib/Standing.svelte';
	import Town from '#lib/Town.svelte';
	import { api, words, type Named } from '#lib/api.ts';
	import { session } from '#lib/me.svelte.ts';
	import { FactionTable, TownTable, type PlaceLine, type Places } from '#lib/places.svelte.ts';
	import { PlaceTable, type Searchable } from '#lib/rolls.svelte.ts';

	/** The last party looked at, in this browser (the party page's). */
	const LAST = 'fallout.party';
	let parties = $state<Named[] | null>(null);
	let picked = $state('');
	let list = $state.raw<Places | null>(null);
	let sites = $state.raw<Searchable | null>(null);
	let error = $state('');
	let name = $state('');
	let start = $state(0);
	let key = $state('faction');
	let called = $state('');
	let town = $state.raw<TownTable | null>(null);
	let faction = $state.raw<FactionTable | null>(null);
	let site = $state.raw<PlaceTable | null>(null);
	let fresh = $state({ name: '', kind: '', scale: 1, degree: 1, problems: true });
	let book = $state('');
	let deleting = $state('');

	const settlement = $derived(page.url.searchParams.get('settlement') ?? '');
	const other = $derived(page.url.searchParams.get('faction') ?? '');
	const search = $derived(page.url.searchParams.get('search') ?? '');
	const open = $derived(settlement || other || search);
	const play = $derived(town ?? faction ?? site);
	const shown = $derived(town?.town ?? faction?.faction ?? site?.place);

	$effect(() => {
		if (!session.me?.ready) return;
		if (!open) {
			load();
			return;
		}
		const p = settlement ? new TownTable(settlement) : other ? new FactionTable(other) : new PlaceTable(search);
		if (p instanceof TownTable) town = p;
		else if (p instanceof FactionTable) faction = p;
		else site = p;
		p.start();
		return () => {
			p.stop();
			town = faction = null;
			site = null;
		};
	});
	onMount(() => {
		const again = setInterval(() => {
			if (!open && picked && !document.hidden) look(picked);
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
		if (picked !== party) list = sites = null;
		picked = party;
		localStorage.setItem(LAST, party);
		try {
			const of = `/api/gm/parties/${encodeURIComponent(party)}`;
			const [now, there] = await Promise.all([api<Places>('GET', `${of}/places`), api<Searchable>('GET', `${of}/scavenging`)]);
			if (picked === party) [list, sites] = [now, there];
			error = '';
		} catch (e) {
			error = words(e);
		}
	}
	async function make(what: 'settlements' | 'factions', body: object) {
		try {
			const made = await api<{ id: string }>('POST', `/api/gm/parties/${encodeURIComponent(picked)}/${what}`, body);
			name = called = '';
			await goto(`/places?${what.slice(0, -1)}=${made.id}`);
		} catch (e) {
			error = words(e);
		}
	}
	async function scavenge(body: object) {
		try {
			const made = await api<{ id: string }>('POST', `/api/gm/parties/${encodeURIComponent(picked)}/scavenging`, body);
			fresh.name = '';
			await goto(`/places?search=${made.id}`);
		} catch (e) {
			error = words(e);
		}
	}
	function add() {
		const own = key === 'faction' || key === 'place';
		make('factions', { key: own ? '' : key, name: called, place: key === 'place' });
	}
	async function remove(what: 'settlements' | 'factions' | 'scavenging', l: { id: string }) {
		deleting = '';
		try {
			await api('DELETE', `/api/gm/${what}/${encodeURIComponent(l.id)}`);
		} catch (e) {
			error = words(e);
		}
		await look(picked);
	}
</script>

{#snippet line(what: 'settlements' | 'factions', l: PlaceLine)}
	<div class="line">
		<span class="grow">
			<a href="/places?{what.slice(0, -1)}={l.id}"><b>{l.name}</b></a> <span class="dim">{l.text}</span>
			{#if l.news}<span class="bad">{l.news}</span>{/if}
			{#if !l.visible}<span class="dim">(hidden)</span>{/if}
		</span>
		{#if deleting === l.id}
			<button onclick={() => remove(what, l)}>yes, delete</button>
			<button onclick={() => (deleting = '')}>keep</button>
		{:else}
			<button aria-label="delete {l.name}" onclick={() => (deleting = l.id)}>delete</button>
		{/if}
	</div>
{/snippet}

<svelte:head><title>{shown?.name ?? 'places'} - fallout 2d20</title></svelte:head>

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if !session.me?.ready}
	<h1>places</h1>
	<p>Your game isn't here yet. Make a key on the <a href="/accounts">accounts page</a>, and enter it in the desktop app.</p>
{:else if !open}
	<h1>places</h1>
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
		{#if list}
			<h2>settlements</h2>
			{#each list.settlements as l (l.id)}{@render line('settlements', l)}{:else}<p class="dim">none yet</p>{/each}
			<details>
				<summary>a new settlement</summary>
				<form onsubmit={(e) => { e.preventDefault(); make('settlements', { name, start }); }}>
					<label>begins as <select bind:value={start}><option value={0}>nothing: from scratch</option>{#each list.ruins as r, i (r)}<option value={i + 1}>{r}</option>{/each}</select></label>
					<label>name <input maxlength="100" autocomplete="off" bind:value={name} /></label>
					<button>make it</button>
				</form>
			</details>
			<h2>reputation</h2>
			{#each list.factions as l (l.id)}{@render line('factions', l)}{:else}<p class="dim">no factions yet</p>{/each}
			<details>
				<summary>another faction or place</summary>
				<form onsubmit={(e) => { e.preventDefault(); add(); }}>
					<label>
						which
						<select bind:value={key}>
							<option value="faction">your own faction</option>
							<option value="place">your own settlement</option>
							<optgroup label="factions">{#each list.known.filter((k) => !k.place) as k (k.key)}<option value={k.key}>{k.name}</option>{/each}</optgroup>
							<optgroup label="settlements">{#each list.known.filter((k) => k.place) as k (k.key)}<option value={k.key}>{k.name}</option>{/each}</optgroup>
						</select>
					</label>
					{#if key === 'faction' || key === 'place'}
						<label>name <input maxlength="100" autocomplete="off" bind:value={called} /></label>
					{:else}
						<p class="dim">{list.known.find((k) => k.key === key)?.text}</p>
					{/if}
					<button disabled={(key === 'faction' || key === 'place') && !called.trim()}>add</button>
				</form>
			</details>
			{#if sites}
				<h2>to scavenge</h2>
				{#each sites.places as l (l.id)}
					<div class="line" style:padding-left="{l.depth}rem">
						<span class="grow">
							<a href="/places?search={l.id}"><b>{l.name}</b></a> <span class="dim">{l.text}{l.found ? `, ${l.found}` : ''}</span>
							{#if l.news}<span class="bad">{l.news}</span>{/if}
						</span>
						{#if deleting === l.id}
							<button onclick={() => remove('scavenging', l)}>yes, with all inside</button>
							<button onclick={() => (deleting = '')}>keep</button>
						{:else}
							<button aria-label="delete {l.name}" onclick={() => (deleting = l.id)}>delete</button>
						{/if}
					</div>
				{:else}
					<p class="dim">none yet</p>
				{/each}
				<details>
					<summary>a new place to scavenge</summary>
					<form onsubmit={(e) => { e.preventDefault(); scavenge({ ...fresh, kind: fresh.kind || sites?.kinds[0].key }); }}>
						<label>name <input maxlength="100" autocomplete="off" bind:value={fresh.name} /></label>
						<label>kind <select value={fresh.kind || sites.kinds[0].key} onchange={(e) => (fresh.kind = e.currentTarget.value)}>{#each sites.kinds as k (k.key)}<option value={k.key}>{k.name}</option>{/each}</select></label>
						<label>size <select bind:value={fresh.scale}>{#each sites.scales as x, i (i)}<option value={i}>{x}</option>{/each}</select></label>
						<label>how searched <select bind:value={fresh.degree}>{#each sites.degrees as x, i (i)}<option value={i}>{x}</option>{/each}</select></label>
						<label class="row"><input type="checkbox" bind:checked={fresh.problems} /> something's in the way</label>
						<button>make it</button>
					</form>
				</details>
				{#if sites.books.length}
					<details>
						<summary>one from the books</summary>
						<form onsubmit={(e) => { e.preventDefault(); scavenge({ book }); }}>
							<label>which <select bind:value={book}><option value="" disabled>choose one</option>{#each sites.books as x (x.key)}<option value={x.key}>{x.name}</option>{/each}</select></label>
							<button disabled={!book}>add it</button>
						</form>
					</details>
				{/if}
			{/if}
		{/if}
	{/if}
{:else}
	<p><a href="/places">&lt; places</a></p>
	{#if play}
		<div aria-live="polite">
			{#if play.waiting}<p class="bad">can't reach the server{play.unsent ? ': your changes are sent when it answers' : ''}</p>{/if}
			{#if play.error}<p class="bad">{play.error}</p>{/if}
			{#each play.notes as note, i (i)}
				<p class="card row">{note} <button class="push" onclick={() => play?.notes.splice(i, 1)}>ok</button></p>
			{/each}
		</div>
		{#if !shown && !play.error}<p class="dim">loading...</p>{/if}
	{/if}
	{#if shown}<h1>{shown.name} <span class="dim">{shown.party}</span></h1>{/if}
	{#if town?.town}<Town play={town} t={town.town} />{/if}
	{#if site?.place}<Search play={site} l={site.place} />{/if}
	{#if faction?.faction}<Standing play={faction} f={faction.faction} />{/if}
{/if}

<style>
	h1 { margin-bottom: 0.4rem; }
	h2 { margin-top: 1.4rem; }
</style>
