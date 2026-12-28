<script lang="ts">
	// a GM's players and parties: add, rename and delete them, which
	// sourcebooks a party uses, and whose each character is
	import { onMount } from 'svelte';
	import Place from '#lib/Place.svelte';
	import { api, words, type Character, type Named } from '#lib/api.ts';
	import { session } from '#lib/me.svelte.ts';

	type Player = Named & { account: boolean };
	type Party = Named & { sourcebooks: number[] };
	type Book = { id: number; name: string };
	type People = { players: Player[]; parties: Party[]; sourcebooks: Book[] };
	const NOBODY = '00000000-0000-0000-0000-000000000000';

	let all = $state<People | null>(null);
	let characters = $state<Character[]>([]);
	let error = $state('');
	let done = $state('');
	let busy = $state(false);
	let newPlayer = $state('');
	let newParty = $state('');
	let newBooks = $state<number[] | null>(null);
	let placing = $state<Character | null>(null);

	const inParty = (id: string) => characters.filter((c) => c.party.id === id);
	const ofPlayer = (id: string) => characters.filter((c) => c.player.id === id);
	const loose = $derived(characters.filter((c) => c.party.id === NOBODY || c.player.id === NOBODY));
	const count = (list: Character[]) => (list.length === 1 ? '1 character' : `${list.length} characters`);

	async function load() {
		[all, characters] = await Promise.all([api<People>('GET', '/api/gm/people'), api<Character[]>('GET', '/api/characters')]);
		// a new party starts with every sourcebook
		newBooks ??= all.sourcebooks.map((b) => b.id);
	}
	async function attempt(what: () => Promise<unknown>, says = '') {
		error = done = '';
		busy = true;
		let fine = true;
		try {
			await what();
			done = says;
		} catch (e) {
			error = words(e);
			fine = false;
		}
		// also after a problem: show what's really stored
		await load().catch((e) => (error ||= words(e)));
		busy = false;
		return fine;
	}
	onMount(() => {
		if (session.me?.ready) attempt(async () => {});
	});

	async function addPlayer(e: SubmitEvent) {
		e.preventDefault();
		const name = newPlayer.trim();
		if (await attempt(() => api('POST', '/api/gm/players', { name }), `added ${name}`)) newPlayer = '';
	}
	async function addParty(e: SubmitEvent) {
		e.preventDefault();
		const name = newParty.trim();
		if (await attempt(() => api('POST', '/api/gm/parties', { name, sourcebooks: newBooks }), `added ${name}`)) {
			newParty = '';
			newBooks = all?.sourcebooks.map((b) => b.id) ?? null;
		}
	}
	const rename = (kind: 'players' | 'parties', of: Named) => {
		const name = prompt(`Another name for ${of.name}:`, of.name)?.trim();
		if (name && name !== of.name) attempt(() => api('PUT', `/api/gm/${kind}/${of.id}`, { name }), `renamed to ${name}`);
	};
	const remove = (kind: 'players' | 'parties', of: Named) => {
		const also = kind === 'parties' ? ' Its fights, stores, settlements, vehicles and everything else it has go too, here and in the desktop app.' : '';
		if (confirm(`Delete ${of.name}?${also}`)) attempt(() => api('DELETE', `/api/gm/${kind}/${of.id}`), `deleted ${of.name}`);
	};
	const toggled = (list: number[], id: number, on: boolean) => (on ? [...list, id] : list.filter((x) => x !== id));
	const books = (p: Party, id: number, on: boolean) => attempt(() => api('PUT', `/api/gm/parties/${p.id}`, { sourcebooks: toggled(p.sourcebooks, id, on) }), `saved ${p.name}'s sourcebooks`);
</script>

{#snippet people(list: Character[], other: 'player' | 'party')}
	{#each list as c (c.id)}
		<div class="row one">
			<div>{c.name || '(no name)'} <span class="dim">level {c.level} {c.origin} · {c[other].name}</span></div>
			<button class="push" disabled={busy} onclick={() => (placing = c)}>player / party</button>
		</div>
	{:else}
		<p class="dim">no characters</p>
	{/each}
{/snippet}

<h1>players and parties</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if done}<p role="status">{done}</p>{/if}

{#if !session.me?.ready}
	<p>Your game isn't here yet. Make a key on the <a href="/accounts">accounts page</a>, and enter it in the desktop app.</p>
{:else if all}
	<h2>parties</h2>
	<ul>
		{#each all.parties as p (p.id)}
			<li class="card">
				<div class="row">
					<div>{p.name}<div class="dim">{count(inParty(p.id))}</div></div>
					<div class="row push">
						<button disabled={busy} onclick={() => rename('parties', p)}>rename</button>
						{#if !inParty(p.id).length}<button disabled={busy} onclick={() => remove('parties', p)}>delete</button>{/if}
					</div>
				</div>
				<details>
					<summary>characters</summary>
					{@render people(inParty(p.id), 'player')}
				</details>
				<details>
					<summary>sourcebooks</summary>
					<p class="dim">Characters keep what they have; new choices follow these.</p>
					{#each all.sourcebooks as b (b.id)}
						<label class="check">
							<input type="checkbox" disabled={busy} checked={p.sourcebooks.includes(b.id)} onchange={(e) => books(p, b.id, e.currentTarget.checked)} />
							{b.name}
						</label>
					{/each}
				</details>
			</li>
		{:else}
			<p class="dim">no party is online yet</p>
		{/each}
	</ul>
	<form onsubmit={addParty}>
		<label>a new party <input required maxlength="100" bind:value={newParty} /></label>
		<details>
			<summary>its sourcebooks</summary>
			{#each all.sourcebooks as b (b.id)}
				<label class="check">
					<input type="checkbox" checked={newBooks?.includes(b.id)} onchange={(e) => (newBooks = toggled(newBooks ?? [], b.id, e.currentTarget.checked))} />
					{b.name}
				</label>
			{/each}
		</details>
		<button class="main" disabled={busy}>add the party</button>
	</form>

	<h2>players</h2>
	<ul>
		{#each all.players as p (p.id)}
			<li class="card">
				<div class="row">
					<div>{p.name}<div class="dim">{count(ofPlayer(p.id))} here · {p.account ? 'has an account' : 'no account'}</div></div>
					<div class="row push">
						<button disabled={busy} onclick={() => rename('players', p)}>rename</button>
						{#if !ofPlayer(p.id).length && !p.account}<button disabled={busy} onclick={() => remove('players', p)}>delete</button>{/if}
					</div>
				</div>
				<details>
					<summary>characters</summary>
					{@render people(ofPlayer(p.id), 'party')}
				</details>
			</li>
		{:else}
			<p class="dim">no players yet</p>
		{/each}
	</ul>
	<form onsubmit={addPlayer}>
		<label>a new player <input required maxlength="100" bind:value={newPlayer} /></label>
		<button class="main" disabled={busy}>add the player</button>
	</form>
	<p class="dim">Send them a link to sign in with from the <a href="/accounts">accounts page</a>. A player or party with characters can be deleted once those are someone else's.</p>

	{#if loose.length}
		<h2>without a player or party</h2>
		<div class="card">{@render people(loose, 'player')}</div>
	{/if}
	{#if placing}
		<Place
			character={placing}
			done={(changed) => {
				placing = null;
				if (changed) attempt(async () => {}, 'saved');
			}}
		/>
	{/if}
{:else if !error}
	<p class="dim">loading...</p>
{/if}

<style>
	.one { margin: 0.4rem 0; }
	details { margin-top: 0.5rem; }
</style>
