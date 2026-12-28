<script lang="ts">
	// making a character, a step at a time. The server says what there is to
	// choose (crates/db/src/making.rs); done steps are saved on the way
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { goto, replaceState } from '$app/navigation';
	import Count from '#lib/Count.svelte';
	import Page from '#lib/Page.svelte';
	import Perks from '#lib/Perks.svelte';
	import { api, words, type Named } from '#lib/api.ts';
	import { session } from '#lib/me.svelte.ts';
	import { steps, type Draft, type Making, type Offer, type Pick, type Step, type Told } from '#lib/sheet.ts';

	const begun = page.url.searchParams.get('id');
	/** The finished character this is a new version of. */
	const from = page.url.searchParams.get('from');
	/** That one isn't saved before the end: here it survives a reload. */
	const draftKey = `again ${from}`;
	type Begun = { name: string; player_id: string; party_id: string; draft: Draft };
	type Held = { id: string; name: string; player: string; party: string; step: Step; draft: Draft };
	const held = from ? read() : null;
	const id = begun ?? held?.id ?? made();
	function read(): Held | null {
		try {
			return JSON.parse(sessionStorage.getItem(draftKey) ?? 'null');
		} catch {
			return null;
		}
	}
	function hold() {
		if (!from) return;
		try {
			sessionStorage.setItem(draftKey, JSON.stringify({ id, name: original, player, party, step, draft } satisfies Held));
		} catch {
			// a full or closed store: then a reload starts over
		}
	}
	let original = $state(held?.name ?? '');
	let players = $state<Named[]>([]);
	let player = $state('');
	const gm = $derived(!!session.me?.user?.gm);
	/** (randomUUID is only there with https) */
	function made() {
		const b = crypto.getRandomValues(new Uint8Array(16));
		b[6] = (b[6] & 0x0f) | 0x40;
		b[8] = (b[8] & 0x3f) | 0x80;
		const h = [...b].map((x) => x.toString(16).padStart(2, '0')).join('');
		return [h.slice(0, 8), h.slice(8, 12), h.slice(12, 16), h.slice(16, 20), h.slice(20)].join('-');
	}

	let parties = $state<Named[] | null>(null);
	let party = $state('');
	let step = $state<Step>('origin');
	let draft = $state<Draft>({
		name: '',
		level: 1,
		origin: null,
		ghoul: false,
		traits: [],
		mode: 'balanced',
		values: Array(7).fill(null),
		gifted: [],
		tags: [],
		ranks: {},
		picks: [],
		flagged: [],
		background: null,
		again: null
	});
	let now = $state.raw<Making | null>(null);
	let notes = $state<string[]>([]);
	let error = $state('');
	let busy = $state(false);
	let asked = 0;
	let later: ReturnType<typeof setTimeout> | undefined;

	/** Sends the draft and shows the answer, unless it changed on the way. */
	async function ask(to: Step = step, more: { roll?: number[]; keep?: 'unfinished' | 'finished' } = {}): Promise<boolean> {
		clearTimeout(later);
		const mine = ++asked;
		busy = true;
		try {
			const answer = await api<Making>('POST', `/api/characters/${encodeURIComponent(id)}/making`, { party_id: party, draft: $state.snapshot(draft), step: to, from, player_id: gm && player ? player : null, ...more });
			if (answer.saved && !page.url.searchParams.has('id')) replaceState(`/new?id=${id}`, {});
			if (mine !== asked) return false;
			now = answer;
			draft = answer.draft;
			notes.push(...answer.notes.filter((n) => !notes.includes(n)));
			error = '';
			if (step !== to) {
				step = to;
				scrollTo(0, 0);
			}
			hold();
		} catch (e) {
			if (mine !== asked) return false;
			error = words(e);
		}
		busy = false;
		return !error;
	}
	/** After typing, or many taps. */
	function soon() {
		asked++;
		busy = true;
		clearTimeout(later);
		later = setTimeout(() => ask(), 350);
	}
	function go(to: Step) {
		notes = [];
		ask(to, { keep: 'unfinished' });
	}
	async function finish() {
		if (!(await ask('review', { keep: 'finished' }))) return;
		if (from) sessionStorage.removeItem(draftKey);
		goto(`/sheet?id=${id}`, { replaceState: true });
	}

	async function start() {
		error = '';
		try {
			parties = await api<Named[]>('GET', '/api/parties');
			if (gm) players = await api<Named[]>('GET', '/api/gm/players');
			if (held) {
				({ player, party, draft } = held);
			} else if (begun || from) {
				const b = await api<Begun>('GET', `/api/characters/${encodeURIComponent(from ?? id)}/${from ? 'again' : 'making'}`);
				player = b.player_id;
				party = b.party_id;
				draft = b.draft;
				original = b.name;
			} else {
				player = session.me?.user?.player_id ?? players.find((p) => /^[0-]+$/.test(p.id))?.id ?? '';
				// their own party before "no party"
				party = (parties.find((p) => !/^[0-]+$/.test(p.id)) ?? parties[0])?.id ?? '';
			}
		} catch (e) {
			error = words(e);
			return;
		}
		if (!(await ask()) || !(begun || held)) return;
		// on to the first thing that's left
		const left = now!.done.indexOf(false);
		const to = left < 0 ? steps.length - 1 : left;
		if (to !== 0) await ask(steps[held ? Math.min(to, steps.indexOf(held.step)) : to]);
	}
	onMount(() => {
		start();
		return () => clearTimeout(later);
	});

	const v = $derived(now?.step);
	const s = $derived(v?.at === 'review' ? v.sheet : null);
	const chosen = $derived(draft.background);
	const at = $derived(steps.indexOf(step));
	const open = (i: number) => i === 0 || !!now?.done[i - 1];
	const has = <T,>(list: T[], x: T) => list.includes(x);
	const toggled = <T,>(list: T[], x: T) => (list.includes(x) ? list.filter((y) => y !== x) : [...list, x]);
	const books = (list: Offer[]) => [...new Set(list.map((o) => o.book))];

	const handed = $derived(draft.values.reduce<number>((n, x) => n + (x ?? 0), 0));
	const spent = $derived(Object.values(draft.ranks).reduce((n, x) => n + x, 0));

	function setLevel(by: number) {
		draft.level = Math.min(100, Math.max(1, draft.level + by));
		soon();
	}
	function add(i: number, by: number, min: number, max: number, points: number) {
		const was = draft.values[i] ?? min;
		draft.values[i] = Math.max(min, Math.min(max, was + Math.min(by, points - handed)));
		soon();
	}
	function rank(key: string, by: number, max: number, points: number) {
		const was = draft.ranks[key] ?? 0;
		draft.ranks[key] = Math.max(0, Math.min(max, was + Math.min(by, Math.max(0, points - spent))));
		soon();
	}
	function take(pick: Pick) {
		draft.picks.push(pick);
		ask();
	}
	function back(i: number) {
		draft.picks.splice(i, 1);
		ask();
	}
	function flag(perk: number, on: boolean) {
		draft.flagged = on ? [...draft.flagged, perk] : draft.flagged.filter((p) => p !== perk);
	}
	function background(chosen: number) {
		draft.background = { id: chosen, kept: false, picks: [[], [], [], []], rolls: [], ammo: 0 };
		ask();
	}
</script>

{#snippet told(list: Told[])}
	{#each list as t, i (i)}
		{#if t.text}
			<details><summary>{t.name}</summary><p class="text">{t.text}</p>{#if t.of}<p><Page kind={t.of[0]} id={t.of[1]} /></p>{/if}</details>
		{:else}
			<p>{t.name}</p>
		{/if}
	{/each}
{/snippet}

{#snippet offers(list: Offer[])}
	{#each books(list) as b (b)}
		<optgroup label={b}>
			{#each list.filter((o) => o.book === b) as o (o.id)}<option value={o.id} disabled={!o.allowed}>{o.name}{o.allowed ? '' : ' (not in your party)'}</option>{/each}
		</optgroup>
	{/each}
{/snippet}

<svelte:head><title>{draft.name || 'new character'} - fallout 2d20</title></svelte:head>

<h1>{draft.name || 'new character'}</h1>

{#if from && original}
	<p class="dim">A new version of {original}: change what you like. Nothing is saved until you finish it, and {original} stays as they are.</p>
{/if}

<nav class="steps" aria-label="steps">
	{#each steps as s, i (s)}
		<button aria-current={step === s ? 'step' : undefined} class={{ main: step === s }} disabled={!now || !open(i) || (busy && step !== s)} onclick={() => step !== s && go(s)}>
			{s}{now?.done[i] ? ' ✓' : ''}
		</button>
	{/each}
</nav>

<div aria-live="polite">
	{#if error}
		<p class="bad">{error}</p>
		<div class="row">
			<button onclick={() => (now ? ask() : start())}>try again</button>
			<a class="button" href="/">back to the characters</a>
		</div>
	{/if}
	{#each notes as note, i (i)}
		<p class="card row"><span class="grow">{note}</span> <button onclick={() => notes.splice(i, 1)}>ok</button></p>
	{/each}
</div>

{#if !v}
	{#if !error}<p class="dim">loading...</p>{/if}
{:else if v.at === 'origin'}
	<label>name <input autocomplete="off" maxlength="100" bind:value={draft.name} oninput={soon} /></label>
	{#if players.length}
		<label>
			player
			<select bind:value={player} onchange={() => ask()}>
				{#each players as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
			</select>
		</label>
	{/if}
	{#if parties && parties.length > 1}
		<label>
			party
			<select bind:value={party} onchange={() => ask()}>
				{#if !parties.some((p) => p.id === party)}<option value={party}>(as it was)</option>{/if}
				{#each parties as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
			</select>
		</label>
	{/if}
	<div class="line"><span class="grow">starting level</span><Count label="starting level" show={false} value={draft.level} min={1} max={100} change={setLevel} /></div>
	<label>
		origin
		<select bind:value={draft.origin} onchange={() => ask()}>
			<option value={null} disabled>choose...</option>
			{@render offers(v.origins)}
		</select>
	</label>
	{#if v.problem}<p class="bad">{v.problem}</p>{/if}
	{#if v.can_ghoul}
		<label class="check"><input type="checkbox" bind:checked={draft.ghoul} onchange={() => ask()} /> a ghoul</label>
	{/if}
	{#if v.text}<p class="text">{v.text}</p>{/if}
	{#if draft.origin !== null}<p><Page kind="origins" id={draft.origin} /></p>{/if}
	{#if v.given.length}
		<h2>traits</h2>
		{@render told(v.given)}
	{/if}
	{#if v.picks}
		<h2>choose {v.picks} trait{v.picks === 1 ? '' : 's'} ({draft.traits.length} of {v.picks})</h2>
		{#each v.options as t (t.id)}
			<div class="card">
				<label class="check">
					<input
						type="checkbox"
						checked={has(draft.traits, t.id)}
						disabled={!has(draft.traits, t.id) && draft.traits.length >= v.picks && v.picks > 1}
						onchange={() => {
							draft.traits = v.picks === 1 && !has(draft.traits, t.id) ? [t.id] : toggled(draft.traits, t.id);
							ask();
						}}
					/>
					{t.name}
				</label>
				<p class="text dim">{t.text}</p>
				<p><Page kind="traits" id={t.id} /></p>
				{#if t.pack.length}
					<details><summary>its equipment</summary><ul>{#each t.pack as line, i (i)}<li class="dim">{line}</li>{/each}</ul></details>
				{/if}
			</div>
		{/each}
	{/if}
{:else if v.at === 'special'}
	<label>
		values
		<select
			bind:value={draft.mode}
			onchange={() => {
				draft.values = Array(7).fill(null);
				ask();
			}}
		>
			{#each v.modes as m (m.key)}<option value={m.key}>{m.name}{m.values.length ? `: ${m.values.join(' ')}` : ''}</option>{/each}
		</select>
	</label>
	{#if v.points !== null}
		<p class={{ bad: handed !== v.points }}>{v.points - handed} points left</p>
	{:else}
		<p class={{ bad: v.left.length > 0 }}>{v.left.length ? `left: ${v.left.join(' ')}` : 'every value is handed out'}</p>
	{/if}
	{#each v.lines as a, i (a.key)}
		<div class="line">
			<details class="grow">
				<summary>{a.name}{#if a.bonus}<span class="dim">{` +${a.bonus}`}</span>{/if}{#if a.result !== null}{' '}<b>{a.result}</b>{/if}</summary>
				<p class="text dim">{a.text}{a.text ? '\n' : ''}at most {a.best}</p>
			</details>
			{#if v.points !== null}
				<Count label={a.name} show={false} value={draft.values[i] ?? a.min} min={a.min} max={a.max} change={(by) => add(i, by, a.min, a.max, v.points!)} />
			{:else}
				<select class="small" aria-label={a.name} bind:value={draft.values[i]} onchange={() => ask()}>
					<option value={null}>-</option>
					{#each a.options as o (o)}<option value={o}>{o}</option>{/each}
				</select>
			{/if}
		</div>
	{/each}
	{#if v.gifted}
		<h2>gifted: raise {v.gifted} ({draft.gifted.length} of {v.gifted})</h2>
		<div class="row">
			{#each v.lines as a (a.key)}
				<button
					aria-pressed={has(draft.gifted, a.key)}
					class={{ main: has(draft.gifted, a.key) }}
					disabled={!has(draft.gifted, a.key) && draft.gifted.length >= v.gifted}
					onclick={() => {
						draft.gifted = toggled(draft.gifted, a.key);
						ask();
					}}>{a.name}</button
				>
			{/each}
		</div>
	{/if}
{:else if v.at === 'skills'}
	{#each v.slots as slot, i (i)}
		<label>
			{slot.name}
			<select bind:value={draft.tags[i]} disabled={slot.fixed || slot.locked} onchange={() => ask()}>
				<option value={null}>{slot.locked ? 'the ones from traits come first' : 'choose...'}</option>
				{#each slot.options as o (o.key)}<option value={o.key}>{o.name}</option>{/each}
			</select>
		</label>
	{/each}
	<p class={{ points: true, bad: spent !== v.points }}>{v.points - spent} of {v.points} skill points left</p>
	{#each v.lines as k (k.key)}
		<div class="line">
			<details class="grow">
				<summary>{k.name}{k.tagged ? ' *' : ''} <b>{(draft.ranks[k.key] ?? 0) + k.bonus}</b> <span class="dim tn">{k.attribute} TN {k.value + (draft.ranks[k.key] ?? 0) + k.bonus}</span></summary>
				<p class="text dim">{k.text}</p>
			</details>
			<Count label={k.name} show={false} value={draft.ranks[k.key] ?? 0} max={k.max} change={(by) => rank(k.key, by, k.max, v.points)} />
		</div>
	{/each}
{:else if v.at === 'perks'}
	<p>{v.picked.length} of {v.count} perk{v.count === 1 ? '' : 's'} taken</p>
	{#if v.problem}<p class="bad">{v.problem}</p>{/if}
	{#each v.picked as p, i (i)}
		<div class="line">
			<span class="grow">{p}</span>
			<button aria-label="take back {p}" disabled={busy} onclick={() => back(i)}>take back</button>
		</div>
	{/each}
	{#if v.picked.length < v.count}
		{#key draft.picks.length}<Perks cards={v.cards} up {busy} {take} {flag} />{/key}
	{/if}
{:else if v.at === 'background'}
	{#if draft.again}
		<label class="check"><input type="checkbox" bind:checked={draft.again.carry} disabled={busy} onchange={() => ask()} /> keep what they carry</label>
		<p class="dim">
			{draft.again.carry ? 'Weapons, gear, caps and junk come along.' : 'They start over with the background\'s equipment.'}
			Notes and known recipes come along either way; injuries, radiation, addictions and diseases don't.
		</p>
	{/if}
	<label>
		background
		<select value={chosen?.id ?? null} disabled={busy} onchange={(e) => background(Number(e.currentTarget.value))}>
			<option value={null} disabled>choose...</option>
			{@render offers(v.list)}
		</select>
	</label>
	{#if chosen}<p><Page kind="backgrounds" id={chosen.id} /></p>{/if}
	{#if v.text}<p class="text">{v.text}</p>{/if}
	{#if chosen?.kept && draft.again}
		<!-- what they carry is on the review -->
	{:else if chosen?.kept}
		<p>Its equipment is chosen and saved.</p>
		<button disabled={busy} onclick={() => background(chosen.id)}>choose it again</button>
	{:else if chosen}
		{#if v.given.length}
			<h2>they start with</h2>
			<ul>{#each v.given as g, i (i)}<li>{g}</li>{/each}</ul>
		{/if}
		{#if v.choices.length}
			<h2>choose</h2>
			{#each v.choices as c (`${c.part} ${c.at}`)}
				<label>
					{c.name}
					<select bind:value={chosen.picks[c.part][c.at]} disabled={busy} onchange={() => ask()}>
						<option value={null} disabled>choose...</option>
						{#each c.options as o, i (i)}<option value={i}>{o}</option>{/each}
					</select>
				</label>
			{/each}
		{/if}
		{#if v.ammo.length}
			<h2>ammunition</h2>
			<ul>{#each v.ammo as a, i (i)}<li>{a}</li>{/each}</ul>
		{/if}
		{#if v.rolls.length}
			<h2>rolls</h2>
			{#if v.rolls.some((r) => !r.result)}
				<button class="main" disabled={busy} onclick={() => ask('background', { roll: v.rolls.flatMap((r, i) => (r.result ? [] : [i])) })}>roll everything</button>
			{/if}
			{#each v.rolls as r, i (i)}
				<div class="line">
					<span class="grow">{r.name}: <span class={{ dim: !r.result }}>{r.result ?? 'not rolled yet'}</span></span>
					<button aria-label="{r.result ? 'roll again' : 'roll'}: {r.name}" disabled={busy} onclick={() => ask('background', { roll: [i] })}>{r.result ? 'again' : 'roll'}</button>
				</div>
			{/each}
		{/if}
	{/if}
{:else if s}
	<p class="dim">level {s.level} {s.origin.name}, {s.background.name}</p>
	<p class="facts">{#each s.special as a (a.name)}<span>{a.name} <b>{a.value}</b></span>{/each}</p>
	<p class="facts">
		<span>health <b>{s.max_health}</b></span><span>luck <b>{s.max_luck}</b></span><span>defense <b>{s.defense}</b></span><span>initiative <b>{s.initiative}</b></span>
		<span>melee <b>+{s.melee} CD</b></span><span>carries <b>{s.max_weight}</b></span>
	</p>
	<h2>skills</h2>
	<p class="facts">{#each s.skills.filter((k) => k.rank > 0) as k (k.name)}<span>{k.name}{k.tagged ? '*' : ''} <b>{k.rank}</b></span>{/each}</p>
	<h2>traits and perks</h2>
	{@render told([...s.traits, ...s.perks])}
	<h2>equipment</h2>
	<ul>
		{#each s.weapons as w (w.at)}<li>{w.name} <span class="dim">TN {w.target}, {w.damage}</span></li>{/each}
		{#each s.apparel as a (a.at)}<li>{a.name}{#if a.on}{' '}<span class="dim">worn</span>{/if}</li>{/each}
		{#each s.modules as m (m.at)}<li>{m.name}</li>{/each}
		{#each [...s.consumables, ...s.ammo, ...s.gear] as x, i (i)}<li>{x.name} x{x.have}</li>{/each}
		{#each s.misc as m, i (i)}<li>{m.text}</li>{/each}
		<li>{s.caps} caps</li>
	</ul>
	<p class="dim">{s.weight} of {s.max_weight} lbs carried</p>
{:else}
	<p>Finish the steps before this one first.</p>
{/if}

{#if now}
	<div class="row foot">
		{#if at > 0}<button disabled={busy} onclick={() => go(steps[at - 1])}>back</button>{/if}
		{#if step === 'review'}
			<button class="main push" disabled={busy || v?.at !== 'review'} onclick={finish}>finish</button>
		{:else}
			<button class="main push" disabled={busy || !now.done[at]} onclick={() => go(steps[at + 1])}>next: {steps[at + 1]}</button>
		{/if}
	</div>
	{#if !from}<p class="dim">Each step is saved when you go to another one.</p>{/if}
{/if}

<style>
	.steps { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.3rem; margin-bottom: 1rem; }
	.steps button { padding: 0.3rem 0; white-space: nowrap; }
	.facts { display: flex; flex-wrap: wrap; gap: 0.2rem 1rem; }
	.text { white-space: pre-wrap; overflow-wrap: anywhere; }
	.tn { white-space: nowrap; }
	.small { width: 5rem; }
	.points { position: sticky; top: 0; background: var(--back); padding: 0.5rem 0; z-index: 1; }
	.foot { margin-top: 1.5rem; }
	li { overflow-wrap: anywhere; }
	@media (min-width: 40rem) { .steps { grid-template-columns: repeat(6, 1fr); } }
</style>
