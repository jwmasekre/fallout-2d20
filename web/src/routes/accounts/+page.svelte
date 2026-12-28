<script lang="ts">
	import { onMount } from 'svelte';
	import { api, when, words, type Deleted, type Overview } from '#lib/api.ts';
	import { session } from '#lib/me.svelte.ts';

	type Line = Overview['accounts'][number];
	let all = $state<Overview | null>(null);
	let gone = $state<Deleted[]>([]);
	let error = $state('');
	let made = $state<{ what: string; text: string } | null>(null);
	let copied = $state(false);
	let player = $state('');
	let party = $state('');
	let gm = $state(false);
	let keyName = $state('');

	const free = $derived(all?.players.filter((p) => !all!.accounts.some((a) => a.player_id === p.id)) ?? []);
	const name = (list: { id: string; name: string }[] | undefined, id: string | null) => list?.find((x) => x.id === id)?.name;

	async function load() {
		all = await api<Overview>('GET', '/api/gm/accounts');
		if (session.me?.ready) gone = await api<Deleted[]>('GET', '/api/gm/deleted');
	}
	async function attempt(what: () => Promise<unknown>) {
		error = '';
		try {
			await what();
		} catch (e) {
			error = words(e);
		}
		// also after a problem: show what's really stored
		await load().catch((e) => (error ||= words(e)));
	}
	onMount(() => attempt(async () => {}));

	const show = (what: string, text: string) => {
		made = { what, text };
		copied = false;
		scrollTo({ top: 0 });
	};
	const invite = (e: SubmitEvent) => {
		e.preventDefault();
		attempt(async () => {
			const { url } = await api<{ url: string }>('POST', '/api/gm/invites', { gm, player_id: player || null, party_id: party || null });
			show(`Send this link to ${name(all?.players, player) ?? 'the new GM'}. It works once, for ${gm ? '2 days' : '2 weeks'}:`, url);
			player = party = '';
			gm = false;
		});
	};
	const reset = (a: Line) =>
		attempt(async () => {
			const { url } = await api<{ url: string }>('POST', `/api/gm/accounts/${a.id}/reset`);
			show(`Send this link to ${a.name} to choose a new password. It works once, for 2 days:`, url);
		});
	const change = (a: Line, to: Partial<Line>) => attempt(() => api('PUT', `/api/gm/accounts/${a.id}`, { ...a, ...to }));
	const remove = (a: Line) => {
		if (confirm(`Delete the account ${a.name}? The characters stay.`)) attempt(() => api('DELETE', `/api/gm/accounts/${a.id}`));
	};
	const newKey = (e: SubmitEvent) => {
		e.preventDefault();
		attempt(async () => {
			const { key } = await api<{ key: string }>('POST', '/api/gm/keys', { name: keyName });
			show(`The key for ${keyName}. Enter it in the desktop app; it isn't shown again:`, key);
			keyName = '';
		});
	};
	async function copy() {
		await navigator.clipboard.writeText(made!.text);
		copied = true;
	}
</script>

<h1>accounts</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if made}
	<div class="card" role="status">
		<p>{made.what}</p>
		<p class="code">{made.text}</p>
		<div class="row"><button onclick={copy}>{copied ? 'copied' : 'copy'}</button><button onclick={() => (made = null)}>done</button></div>
	</div>
{/if}

{#if all}
	<ul>
		{#each all.accounts as a (a.id)}
			<li class="card">
				<div class="row">
					<div>
						{a.name}{a.gm ? ' (GM)' : ''}{#if a.disabled}&nbsp;<span class="bad">switched off</span>{/if}
						<div class="dim">
							{name(all.players, a.player_id) ?? 'no player'} · signs in with {[a.password && 'a password', a.google && 'Google'].filter(Boolean).join(' or ') || 'nothing yet'}
						</div>
					</div>
					<div class="row push">
						<button onclick={() => reset(a)}>reset password</button>
						{#if a.id !== session.me?.user?.id}
							<button onclick={() => change(a, { disabled: !a.disabled })}>switch {a.disabled ? 'on' : 'off'}</button>
							<button onclick={() => remove(a)}>delete</button>
						{/if}
					</div>
				</div>
				<details>
					<summary>player, parties and books</summary>
					<label>
						player
						<select value={a.player_id ?? ''} onchange={(e) => change(a, { player_id: e.currentTarget.value || null })}>
							<option value="">no player</option>
							{#each all.players.filter((p) => p.id === a.player_id || free.includes(p)) as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
						</select>
					</label>
					{#if a.gm}
						<p class="dim">A GM can always open the sourcebook PDFs.</p>
					{:else}
						<label class="check"><input type="checkbox" checked={a.books} onchange={(e) => change(a, { books: e.currentTarget.checked })} /> may open the <a href="/books">sourcebook PDFs</a></label>
					{/if}
					<p class="dim">Parties they can make characters in, besides the ones they already have some in:</p>
					{#each all.parties as p (p.id)}
						<label class="check">
							<input
								type="checkbox"
								checked={a.parties.includes(p.id)}
								onchange={(e) => change(a, { parties: e.currentTarget.checked ? [...a.parties, p.id] : a.parties.filter((x) => x !== p.id) })}
							/>
							{p.name}
						</label>
					{/each}
				</details>
			</li>
		{/each}
	</ul>

	<h2>invite someone</h2>
	<form onsubmit={invite}>
		<label>
			for which player
			<select bind:value={player} required={!gm}>
				<option value="">{gm ? 'no player' : 'choose...'}</option>
				{#each free as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
			</select>
		</label>
		{#if !all.players.length}
			<p class="dim">Your players show up here once your desktop app has connected.</p>
		{:else}
			<p class="dim">Someone new? Add them on the <a href="/players">players page</a> first.</p>
		{/if}
		<label>
			a party they can make characters in
			<select bind:value={party}>
				<option value="">only the ones they have characters in</option>
				{#each all.parties as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
			</select>
		</label>
		<label class="check"><input type="checkbox" bind:checked={gm} /> a GM: sees and changes everything here</label>
		<button class="main">make a link</button>
	</form>
	{#if all.invites.length}
		<p class="dim">links not used yet:</p>
		<ul>
			{#each all.invites as i (i.id)}
				<li class="card row">
					<div>
						{i.reset ? `new password for ${name(all.accounts, i.user_id)}` : (name(all.players, i.player_id) ?? 'a GM')}
						<span class="dim">until {when(i.expires)}</span>
					</div>
					<button class="push" onclick={() => attempt(() => api('DELETE', `/api/gm/invites/${i.id}`))}>cancel</button>
				</li>
			{/each}
		</ul>
	{/if}

	<h2>desktop app</h2>
	<p class="dim">Your desktop app needs a key to keep its characters the same as here.</p>
	<ul>
		{#each all.keys as k (k.id)}
			<li class="card row">
				<div>{k.name} <span class="dim">{k.last_used ? `last used ${when(k.last_used)}` : 'not used yet'}</span></div>
				<button class="push" onclick={() => attempt(() => api('DELETE', `/api/gm/keys/${k.id}`))}>delete</button>
			</li>
		{/each}
	</ul>
	<form onsubmit={newKey}>
		<label>name of the computer <input required maxlength="100" bind:value={keyName} /></label>
		<button>make a key</button>
	</form>

	{#if gone.length}
		<h2>deleted characters</h2>
		<ul>
			{#each gone as d (d.id)}
				<li class="card row">
					<div>{d.name || '(no name)'} <span class="dim">by {d.author}, {when(d.deleted)}</span></div>
					<button class="push" onclick={() => attempt(() => api('POST', `/api/gm/deleted/${d.id}/restore`))}>bring back</button>
				</li>
			{/each}
		</ul>
	{/if}
{:else if !error}
	<p class="dim">loading...</p>
{/if}
