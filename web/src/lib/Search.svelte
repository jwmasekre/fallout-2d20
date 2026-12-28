<script lang="ts">
	// a place to scavenge, for the GM
	import { goto } from '$app/navigation';
	import Cast from '#lib/Cast.svelte';
	import Finds from '#lib/Finds.svelte';
	import { api, words } from '#lib/api.ts';
	import { codex, type CodexLine } from '#lib/fight.svelte.ts';
	import type { Place, PlaceAct, PlaceTable, Trouble } from '#lib/rolls.svelte.ts';

	let { play, l }: { play: PlaceTable; l: Place } = $props();
	let leader = $state('');
	let many = $state(2);
	let help = $state<string[]>([]);
	let line = $state('');
	let find = $state('');
	let joining = $state<number | null>(null);
	let npcs = $state.raw<CodexLine[]>([]);
	let error = $state('');
	const busy = $derived(play.unsent);
	const lead = $derived(l.searchers.find((s) => s.id === leader) ?? l.searchers[0]);
	const helpers = $derived(help.filter((h) => h !== lead?.id && l.searchers.some((s) => s.id === h)));
	const s = $derived(play.search);
	const wanted = $derived(find.trim().toLowerCase());
	const who = $derived(wanted ? npcs.filter((n) => n.name.toLowerCase().includes(wanted)).slice(0, 20) : []);

	function number(input: HTMLInputElement, was: number, low: number, high: number, act: (n: number) => PlaceAct) {
		const n = Math.trunc(input.valueAsNumber);
		if (n >= low && n <= high) {
			if (n !== was) play.do(act(n));
		} else input.value = String(was);
	}
	/** Rolls, but for the dice that stay. */
	function search(again?: { die?: number; helper?: string }) {
		if (!lead) return;
		play.do({
			do: 'search',
			leader: lead.id,
			dice: again && s ? s.dice.map((d, i) => (i === again.die ? null : d)) : Array.from({ length: many }, () => null),
			help: helpers.map((id) => [id, (again && id !== again.helper && s?.help.find((h) => h[0] === id)?.[2]) || null])
		});
	}
	function helps(id: string, on: boolean) {
		help = on ? [...help, id] : help.filter((h) => h !== id);
		play.search = null;
	}
	function add(what: string) {
		const [from, which] = what.split(' ');
		play.do({ do: 'problem', from, which: Number(which) });
	}
	async function join(at: number) {
		joining = joining === at ? null : at;
		find = '';
		try {
			npcs = await codex();
		} catch (e) {
			error = words(e);
		}
	}
	async function make(body: object) {
		try {
			const made = await api<{ id: string }>('POST', `/api/gm/parties/${encodeURIComponent(l.party_id)}/scavenging`, body);
			await goto(`/places?search=${made.id}`);
		} catch (e) {
			error = words(e);
		}
	}
</script>

{#snippet trouble(p: Trouble, at: number)}
	<div class="problem">
		<div class="row">
			<label class="row grow title"><input type="checkbox" checked={p.done} disabled={busy} onchange={(e) => play.do({ do: 'solved', at, title: p.title, on: e.currentTarget.checked })} /> <b class={{ dim: p.done }}>{p.title}</b></label>
			<button aria-label="take off: {p.title}" disabled={busy} onclick={() => play.do({ do: 'take_out', at, title: p.title })}>x</button>
		</div>
		<p class={{ dim: p.done }}>{p.text}</p>
		{#if p.dice}
			<div class="row">
				<button disabled={busy} onclick={() => play.do({ do: 'strike', at, title: p.title })}>roll {p.strike} CD</button>
				<span class="dim">{p.every ? `${p.dice} CD every ${p.every} minutes: this is for one search` : 'when it strikes'}</span>
				{#if play.struck?.title === p.title}<b aria-live="polite">{play.struck.text}</b>{/if}
			</div>
		{/if}
		{#each p.who as w, k (k)}
			<div class="line">
				<Cast {w} {busy} change={(c) => play.do({ do: 'who', at, title: p.title, who: k, ...c })} />
				<button aria-label="take off: {w.name}" disabled={busy} onclick={() => play.do({ do: 'leaves', at, title: p.title, who: k })}>x</button>
			</div>
		{/each}
		{#if p.worth}<p>{p.worth}</p>{/if}
		<div class="row">
			{#if p.who.length}<button disabled={busy} onclick={() => play.do({ do: 'fight', at, title: p.title })}>set up the fight</button>{/if}
			<button aria-expanded={joining === at} onclick={() => join(at)}>somebody else</button>
		</div>
		{#if joining === at}
			<label>from the codex <input type="search" autocomplete="off" bind:value={find} placeholder="radroach" /></label>
			{#each who as n (`${n.kind} ${n.id}`)}
				<div class="line"><span class="grow">{n.name} <span class="dim">{n.text}</span></span> <button aria-label="add {n.name}" disabled={busy} onclick={() => { joining = null; play.do({ do: 'joins', at, title: p.title, kind: n.kind, id: n.id }); }}>add</button></div>
			{/each}
		{/if}
		<details>
			<summary>change it</summary>
			<label>title <input maxlength="100" autocomplete="off" value={p.title} onchange={(e) => play.do({ do: 'reword', at, title: p.title, to: e.currentTarget.value, text: p.text })} /></label>
			<label>what it is <textarea rows="3" value={p.text} onchange={(e) => play.do({ do: 'reword', at, title: p.title, to: p.title, text: e.currentTarget.value })}></textarea></label>
			{#if p.kind === 'hazard'}
				<label>combat dice <input class="few" type="number" inputmode="numeric" min="0" max="20" value={p.dice} onchange={(e) => number(e.currentTarget, p.dice, 0, 20, (dice) => ({ do: 'danger', at, title: p.title, dice, every: p.every }))} /></label>
				{#if p.every}<label>every how many minutes <input class="few" type="number" inputmode="numeric" min="1" max="120" value={p.every} onchange={(e) => number(e.currentTarget, p.every, 1, 120, (every) => ({ do: 'danger', at, title: p.title, dice: p.dice, every }))} /></label>{/if}
			{/if}
		</details>
	</div>
{/snippet}

{#if error}<p class="bad" role="alert">{error}</p>{/if}
<p>{l.text}{#if l.outer}, inside <a href="/places?search={l.outer[0]}">{l.outer[1]}</a>{/if}</p>
{#if l.about}<p class="about">{l.about}</p>{/if}
{#if play.fight}<p class="card">The fight is set up: <a href="/fights?id={play.fight}">open it</a></p>{/if}
<div class="sides">
	<div>
		<section class="card" aria-label="search">
			<h2>search</h2>
			<p>PER + Survival, difficulty {l.difficulty}, {l.time}{l.searches ? `; searched ${l.searches === 1 ? 'once' : `${l.searches} times`}` : ''}</p>
			{#if l.empty}
				<p class="bad">There's nothing more to find here.</p>
			{:else if l.closed}
				<p class="bad">They can't search again until something changes.</p>
				<button disabled={busy} onclick={() => play.do({ do: 'closed', on: false })}>they can after all</button>
			{:else if lead}
				<label>who leads <select value={lead.id} onchange={(e) => { leader = e.currentTarget.value; play.search = null; }}>{#each l.searchers as x (x.id)}<option value={x.id}>{x.name} (TN {x.target})</option>{/each}</select></label>
				{#if l.searchers.length > 1}
					<p>who helps</p>
					{#each l.searchers.filter((x) => x.id !== lead.id) as x (x.id)}
						<label class="row"><input type="checkbox" checked={helpers.includes(x.id)} onchange={(e) => helps(x.id, e.currentTarget.checked)} /> {x.name} (TN {x.target})</label>
					{/each}
				{/if}
				<div class="row">
					<label class="row">dice <select bind:value={many}>{#each [2, 3, 4, 5] as d (d)}<option value={d}>{d}d20</option>{/each}</select></label>
					<button class={{ main: !s }} disabled={busy} onclick={() => search()}>roll</button>
				</div>
				{#if s}
					<div class="row">
						{#each s.dice as d, i (i)}<button class="die" aria-label="{d}: roll it again" title="roll it again" disabled={busy} onclick={() => search({ die: i })}>{d}</button>{/each}
					</div>
					{#each s.help as [id, name, die, got] (id)}
						<div class="row"><button class="die" aria-label="{name}'s {die}: roll it again" title="roll it again" disabled={busy} onclick={() => search({ helper: id })}>{die}</button> <span class="dim">{name}: {got}</span></div>
					{/each}
					<p aria-live="polite" class={{ bad: !s.passed }}>{s.text}</p>
					<p class="dim">Tap a die to roll it again.</p>
					{#if s.complications}
						<p class="bad">{s.complications === 1 ? 'a complication' : `${s.complications} complications`}, such as:</p>
						<ul>{#each s.trouble as x (x)}<li>- {x}</li>{/each}</ul>
						<button disabled={busy} onclick={() => play.do({ do: 'closed', on: true })}>they can't search again</button>
					{/if}
					{#if s.passed}<button class="main" disabled={busy} onclick={() => play.do({ do: 'take', searches: l.searches })}>find it: {l.left} roll{l.left === 1 ? '' : 's'}</button>{/if}
				{/if}
			{:else}
				<p class="dim">nobody's in the party</p>
			{/if}
			<details>
				<summary>what's here</summary>
				{#each l.lines as x, at (at)}
					<div class="line there">
						<span class="grow">{x.name} {#if x.text}<span class="dim">{x.text}</span>{/if}<br /><small class="dim">{x.taken} of {x.max} found</small></span>
						<button aria-label="one more roll on {x.name}" title="for an AP" disabled={busy || x.taken >= x.max} onclick={() => play.do({ do: 'more', at, table: x.table })}>+1 roll</button>
					</div>
				{:else}
					<p class="dim">nothing</p>
				{/each}
				<p class="dim">One more roll costs 1 AP after a good search.</p>
				<button disabled={busy} onclick={() => play.do({ do: 'fresh' })}>time has passed: there's more to find</button>
			</details>
		</section>
		<section class="card" aria-label="found here">
			<h2>found here</h2>
			<Finds finds={l.finds} takers={l.takers} {busy} act={(act) => play.do({ do: 'finds', act })} />
		</section>
	</div>
	<div>
		<section class="card" aria-label="in the way">
			<h2>in the way</h2>
			{#each l.problems as p, at (at)}{@render trouble(p, at)}{:else}<p class="dim">nothing</p>{/each}
			<label>
				add
				<select value="" disabled={busy} onchange={(e) => { add(e.currentTarget.value); e.currentTarget.value = ''; }}>
					<option value="" disabled>something in the way</option>
					{#if l.residents.length}<optgroup label="who lives there">{#each l.residents as x, i (i)}<option value="residents {i}">{x}</option>{/each}</optgroup>{/if}
					<optgroup label="obstacles">{#each l.obstacles as x, i (i)}<option value="obstacles {i}">{x}</option>{/each}</optgroup>
					<optgroup label="hazards">{#each l.hazards as x, i (i)}<option value="hazards {i}">{x}</option>{/each}</optgroup>
					<optgroup label="the books' traps and hazards">{#each l.listed as x, i (i)}<option value="listed {i}">{x}</option>{/each}</optgroup>
				</select>
			</label>
		</section>
		<section class="card" aria-label="inside it">
			<h2>inside it</h2>
			{#each l.inside as x (x.id)}
				<p style:margin-left="{x.depth}rem"><a href="/places?search={x.id}">{x.name}</a> <span class="dim">{x.text}{x.found ? `, ${x.found}` : ''}</span></p>
			{:else}
				<p class="dim">nothing</p>
			{/each}
			{#if l.scale > 0}<button onclick={() => make({ inside: l.id })}>{l.scale > 1 ? 'add a back room' : 'add a safe'}</button>{/if}
		</section>
		<section class="card" aria-label="what it's like">
			<h2>what it's like</h2>
			<details>
				<summary>change it</summary>
				<label>name <input maxlength="100" autocomplete="off" value={l.name} onchange={(e) => play.do({ do: 'name', name: e.currentTarget.value })} /></label>
				<label>about it <textarea rows="3" value={l.about} onchange={(e) => play.do({ do: 'about', was: l.about, text: e.currentTarget.value })}></textarea></label>
				<label>kind <select value={l.kind} onchange={(e) => play.do({ do: 'is', kind: e.currentTarget.value })}>{#each l.kinds as k (k.key)}<option value={k.key}>{k.name}</option>{/each}</select></label>
				<label>size <select value={l.scale} onchange={(e) => play.do({ do: 'is', scale: Number(e.currentTarget.value) })}>{#each l.scales as x, i (i)}<option value={i}>{x}</option>{/each}</select></label>
				<label>how searched <select value={l.degree} onchange={(e) => play.do({ do: 'is', degree: Number(e.currentTarget.value) })}>{#each l.degrees as x, i (i)}<option value={i}>{x}</option>{/each}</select></label>
				<div class="line">
					<span class="grow">level</span>
					<button aria-label="level down" onclick={() => play.do({ do: 'level', by: -1 })}>-</button>
					<b>{play.now(l.level, { do: 'level', by: 0 })}</b>
					<button aria-label="level up" onclick={() => play.do({ do: 'level', by: 1 })}>+</button>
					<button disabled={busy} onclick={() => play.do({ do: 'roll_level' })}>roll it</button>
				</div>
				<label>difficulty <input class="few" type="number" inputmode="numeric" min="0" max="5" value={l.difficulty} onchange={(e) => number(e.currentTarget, l.difficulty, 0, 5, (difficulty) => ({ do: 'is', difficulty }))} /></label>
				<label>complications from <input class="few" type="number" inputmode="numeric" min="10" max="20" value={l.complication} onchange={(e) => number(e.currentTarget, l.complication, 10, 20, (complication) => ({ do: 'is', complication }))} /></label>
				<label>minutes <input class="few" type="number" inputmode="numeric" min="1" max="1440" value={l.minutes} onchange={(e) => number(e.currentTarget, l.minutes, 1, 1440, (minutes) => ({ do: 'is', minutes }))} /></label>
				<h3>what can be found</h3>
				{#each l.lines as x, at (at)}
					<div class="kept">
						<div class="row"><span class="grow">{x.name} <span class="dim">{x.text}</span></span> <button aria-label="take off: {x.name}" disabled={busy} onclick={() => play.do({ do: 'drop_line', at, table: x.table })}>x</button></div>
						<div class="row">
							<label class="row">least <input class="few" type="number" inputmode="numeric" min="0" max="99" value={x.min} onchange={(e) => number(e.currentTarget, x.min, 0, 99, (min) => ({ do: 'line', at, table: x.table, min, max: x.max }))} /></label>
							<label class="row">most <input class="few" type="number" inputmode="numeric" min="1" max="99" value={x.max} onchange={(e) => number(e.currentTarget, x.max, 1, 99, (max) => ({ do: 'line', at, table: x.table, min: x.min, max }))} /></label>
						</div>
					</div>
				{/each}
				<label>another <select bind:value={line}><option value="" disabled>which table</option>{#each l.tables as t (t.key)}<option value={t.key}>{t.name}</option>{/each}</select></label>
				<div class="row">
					<button disabled={busy || !line} onclick={() => play.do({ do: 'add_line', table: line })}>add it</button>
					<button disabled={busy} onclick={() => play.do({ do: 'restock' })}>roll what's here again</button>
				</div>
			</details>
			<button onclick={() => make({ copy: l.id })}>make another like it</button>
		</section>
	</div>
</div>

<style>
	section h2 { margin-top: 0; }
	summary { min-height: 2.75rem; padding: 0.6rem 0; cursor: pointer; }
	.about { white-space: pre-wrap; }
	.few { width: 5rem; }
	label.row select { width: auto; }
	.die { min-width: 2.75rem; }
	.problem, .kept { padding: 0.4rem 0; border-bottom: 1px solid var(--line-faint, rgb(127 127 127 / 0.2)); }
	.title { margin: 0; }
	@media (min-width: 60rem) {
		.sides { display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; align-items: start; }
	}
</style>
