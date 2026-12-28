<script lang="ts">
	import { onMount } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import Count from '#lib/Count.svelte';
	import Give from '#lib/Give.svelte';
	import { api, words, type Character, type Named } from '#lib/api.ts';
	import { session } from '#lib/me.svelte.ts';
	import { PartyTable, type Fellow, type Member } from '#lib/party.svelte.ts';
	import type { Told } from '#lib/sheet.ts';

	/** The last party looked at, in this browser. */
	const LAST = 'fallout.party';
	let parties = $state<Named[] | null>(null);
	let error = $state('');
	let play = $state.raw<PartyTable | null>(null);
	let picked = $state('');
	/** Left out of what's handed out. */
	let without = $state<string[]>([]);
	let xp = $state('');
	let caps = $state('');
	let giving = $state<{ who: string[]; names: string } | null>(null);

	const t = $derived(play?.table);
	const who = $derived((t?.members ?? []).filter((m) => !without.includes(m.id)));
	const amount = (text: string) => (/^-?\d{1,7}$/.test(text.trim()) ? Number(text) : 0);

	function look(id: string) {
		play?.stop();
		picked = id;
		without = [];
		play = null;
		if (!id) return;
		localStorage.setItem(LAST, id);
		play = new PartyTable(id);
		play.start();
	}
	async function load() {
		try {
			const all = (await api<Named[]>('GET', '/api/parties')).filter((p) => !/^0[0-]*$/.test(p.id));
			const characters = await api<Character[]>('GET', '/api/characters');
			parties = all;
			const has = (id: string | null) => all.some((p) => p.id === id);
			const last = localStorage.getItem(LAST);
			look(has(last) ? last! : (all.find((p) => characters.some((c) => c.party.id === p.id)) ?? all[0])?.id ?? '');
		} catch (e) {
			error = words(e);
		}
	}
	onMount(() => {
		if (session.me?.ready) load();
		return () => play?.stop();
	});
	beforeNavigate((to) => {
		if (to.willUnload && play?.unsent) to.cancel();
	});

	function award(what: 'xp' | 'caps', text: string) {
		play!.do({ who: who.map((m) => m.id), do: what, by: amount(text) });
		if (what === 'xp') xp = '';
		else caps = '';
	}
	const tick = (id: string, on: boolean) => (without = on ? without.filter((x) => x !== id) : [...without, id]);
	const hurt = (m: Member) => m.limbs.filter((l) => l.slot !== null && play!.now(l.injuries, { who: [m.id], do: 'injury', slot: l.slot, by: 0 }) > 0);
</script>

{#snippet told(list: Told[])}
	{#each list as x, i (i)}<p><b>{x.name}</b>{x.text ? `: ${x.text}` : ''}</p>{/each}
{/snippet}

{#snippet vitals(m: Member, p: PartyTable)}
	<div class="vitals">
		<Count tight label="health" value={p.now(m.health, { who: [m.id], do: 'health', by: 0 })} max={m.max_health} change={(by) => p.do({ who: [m.id], do: 'health', by })} />
		<Count tight label="luck" value={p.now(m.luck, { who: [m.id], do: 'luck', by: 0 })} max={m.max_luck} change={(by) => p.do({ who: [m.id], do: 'luck', by })} />
		<Count tight label="rads" value={p.now(m.rads, { who: [m.id], do: 'rads', by: 0 })} change={(by) => p.do({ who: [m.id], do: 'rads', by })} />
	</div>
{/snippet}

{#snippet injuries(m: Member, name: string, slot: number, n: number, p: PartyTable)}
	<Count label="{name} injuries" show={false} value={p.now(n, { who: [m.id], do: 'injury', slot, by: 0 })} change={(by) => p.do({ who: [m.id], do: 'injury', slot, by })} />
{/snippet}

{#snippet fellow(m: Member, c: Fellow, p: PartyTable)}
	<div class="fellow">
		<div>{c.name} <span class="dim">{c.role}</span>{#if c.injuries.length}<span class="bad"> injured: {c.injuries.join(', ')}</span>{/if}</div>
		<div class="vitals">
			<Count tight label="health" value={p.now(c.health, { who: [m.id], do: 'companion_health', id: c.id, by: 0 })} max={c.max_health} change={(by) => p.do({ who: [m.id], do: 'companion_health', id: c.id, by })} />
			<Count tight label="luck" value={p.now(c.luck, { who: [m.id], do: 'companion_luck', id: c.id, by: 0 })} change={(by) => p.do({ who: [m.id], do: 'companion_luck', id: c.id, by })} />
		</div>
	</div>
{/snippet}

<svelte:head><title>{t?.name ?? 'party'} - fallout 2d20</title></svelte:head>

<h1>party</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if !session.me?.ready}
	<p>Your game isn't here yet. Make a key on the <a href="/accounts">accounts page</a>, and enter it in the desktop app.</p>
{:else if parties && parties.length === 0}
	<p>No party is online. Choose which in the desktop app, where it's connected to this server.</p>
{:else if parties}
	{#if parties.length > 1}
		<select aria-label="which party" value={picked} onchange={(e) => look(e.currentTarget.value)}>
			{#each parties as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
		</select>
	{:else}
		<p>{parties[0].name}</p>
	{/if}
{/if}

{#if play}
	<div aria-live="polite">
		{#if play.waiting}<p class="bad">can't reach the server{play.unsent ? ': your changes are sent when it answers' : ''}</p>{/if}
		{#if play.error}<p class="bad">{play.error}</p>{/if}
		{#each play.notes as note, i (i)}
			<p class="card row">{note} <button class="push" onclick={() => play?.notes.splice(i, 1)}>ok</button></p>
		{/each}
	</div>
{/if}
{#if picked}<p class="dim"><a data-sveltekit-reload href="/app/#campaign/{picked}">The app's own page for this party</a> has XP and loot after a fight, and gambling.</p>{/if}
{#if play && !t && !play.error}<p class="dim">loading...</p>{/if}
{#if play && t}
	<div class="ap">
		<Count tight label="party AP" value={play.now(t.ap, { do: 'ap', by: 0 })} max={Math.max(t.max_ap, t.ap)} change={(by) => play!.do({ do: 'ap', by })} />
		<Count tight label="GM AP" value={play.now(t.gm_ap, { do: 'gm_ap', by: 0 })} change={(by) => play!.do({ do: 'gm_ap', by })} />
	</div>

	{#if t.members.length}
		<details class="card">
			<summary>hand out xp, caps and things</summary>
			<p class="dim">to {who.length === t.members.length ? 'everyone' : who.map((m) => m.name).join(', ') || 'nobody: tick somebody below'}. Below 0 takes away.</p>
			<div class="give">
				<label>xp <input inputmode="text" autocomplete="off" bind:value={xp} /></label>
				<button disabled={!amount(xp) || !who.length} onclick={() => award('xp', xp)}>give xp</button>
				<label>caps <input inputmode="text" autocomplete="off" bind:value={caps} /></label>
				<button disabled={!amount(caps) || !who.length} onclick={() => award('caps', caps)}>give caps</button>
			</div>
			<label>
				xp for...
				<select value="" onchange={(e) => { xp = e.currentTarget.value; e.currentTarget.value = ''; }}>
					<option value="">at the party's level, {t.level}</option>
					{#each t.rewards as r (r.name)}<option value={r.xp}>{r.name}: {r.xp} ({r.text})</option>{/each}
				</select>
			</label>
			<button disabled={!who.length} onclick={() => (giving = { who: who.map((m) => m.id), names: who.map((m) => m.name).join(', ') })}>give a thing</button>
		</details>
	{/if}

	<div class="members">
		{#each t.members as m (m.id)}
			<section class="card" aria-label={m.name}>
				<div class="row">
					<input type="checkbox" aria-label="{m.name} gets what's handed out" checked={!without.includes(m.id)} onchange={(e) => tick(m.id, e.currentTarget.checked)} />
					<a href="/sheet?id={m.id}"><b>{m.name || '(no name)'}</b></a>
					<span class="dim">{m.player}</span>
				</div>
				<p class="dim">
					level {m.level} {m.origin} · {play.now(m.xp, { who: [m.id], do: 'xp', by: 0 })} xp · {play.now(m.caps, { who: [m.id], do: 'caps', by: 0 })} caps
				</p>
				{#if m.xp_left <= 0}<p>ready to level up</p>{/if}
				{@render vitals(m, play)}
				{#if m.max_health < m.full_health}<p class="dim">{m.full_health} health without rads</p>{/if}
				<p class="facts">
					<span>defense <b>{m.defense}</b></span><span>initiative <b>{m.initiative}</b></span>
					{#if m.fatigue}<span class="bad">fatigue {m.fatigue}</span>{/if}
				</p>
				{#each hurt(m) as l (l.name)}<p class="bad">{l.name} injured: {l.injury}</p>{/each}
				{#each m.companions as c (c.id)}{@render fellow(m, c, play)}{/each}
				<details>
					<summary>combat</summary>
					<p class="facts"><span>melee <b>+{m.melee} CD</b></span><span>poison DR <b>{m.poison}</b></span></p>
					<table>
						<thead><tr><th></th><th>phys</th><th>en</th><th>rad</th><th>injuries</th></tr></thead>
						<tbody>
							{#each m.limbs as l (l.name)}
								<tr>
									<td>{l.name}</td><td>{l.physical}</td><td>{l.energy}</td><td>{l.radiation}</td>
									<td>
										{#if l.slot !== null}{@render injuries(m, l.name, l.slot, l.injuries, play)}{/if}
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
					{@render told(m.weapons)}
					{@render told(m.states)}
				</details>
				<details>
					<summary>special and skills</summary>
					<p class="facts">{#each m.special as a (a.name)}<span>{a.name} <b>{a.value}{a.changed ? '*' : ''}</b></span>{/each}</p>
					<p class="facts">{#each m.skills.filter((k) => k.rank > 0 || k.tagged) as k (k.name)}<span>{k.name}{k.tagged ? '*' : ''} {k.rank} <span class="dim">TN {k.target}</span></span>{/each}</p>
				</details>
				<details>
					<summary>things</summary>
					{@render told(m.things)}
					<button onclick={() => (giving = { who: [m.id], names: m.name })}>give a thing</button>
				</details>
			</section>
		{:else}
			<p class="dim">Nobody is playing in this party yet.</p>
		{/each}
	</div>
	{#if t.unfinished.length}<p class="dim">Not finished yet: {t.unfinished.map((n) => n || '(no name)').join(', ')}</p>{/if}
	{#if giving}<Give {play} who={giving.who} names={giving.names} close={() => (giving = null)} />{/if}
{/if}

<style>
	h1 { margin-bottom: 0.4rem; }
	.ap { position: sticky; top: 0; z-index: 1; display: flex; flex-wrap: wrap; gap: 0.3rem 0.6rem; background: var(--back); border-bottom: 1px solid var(--line); padding: 0.4rem 0; }
	.members { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 24rem), 1fr)); gap: 0.6rem; align-items: start; margin-top: 0.6rem; }
	.members .card { margin: 0; min-width: 0; }
	.vitals { display: flex; flex-wrap: wrap; gap: 0.3rem 0.6rem; }
	.facts { display: flex; flex-wrap: wrap; gap: 0 1.2rem; }
	.fellow { border-top: 1px solid var(--line); padding: 0.4rem 0; }
	.give { display: grid; grid-template-columns: 1fr auto; gap: 0.5rem; align-items: end; }
	.give label { margin: 0; }
	table { width: 100%; border-collapse: collapse; }
	th { text-align: left; font-weight: normal; color: var(--dim); }
	td, th { padding: 0.2rem 0.3rem 0.2rem 0; }
	p { overflow-wrap: anywhere; }
</style>
