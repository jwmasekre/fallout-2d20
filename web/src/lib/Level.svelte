<script lang="ts">
	// a level up or down: a skill, the perks, and what it comes to. The server
	// says what there is to choose (crates/db/src/level.rs)
	import { untrack } from 'svelte';
	import Dialog from '#lib/Dialog.svelte';
	import { api, words } from '#lib/api.ts';
	import type { Play } from '#lib/play.svelte.ts';
	import type { LevelChange, Levelling, PerkCard } from '#lib/sheet.ts';

	let { play, up, close }: { play: Play; up: boolean; close: () => void } = $props();
	const s = $derived(play.sheet!);
	const special = ['STR', 'PER', 'END', 'CHA', 'INT', 'AGI', 'LCK'];
	let skill = $state<string | null>(null);
	let picks = $state<LevelChange['picks']>([]);
	let now = $state.raw<Levelling | null>(null);
	let error = $state('');
	let asking = $state(false);
	let asked = 0;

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

	async function ask() {
		const mine = ++asked;
		asking = true;
		try {
			const answer = await api<Levelling>('POST', `/api/characters/${encodeURIComponent(s.id)}/level`, { up, skill, picks: $state.snapshot(picks) });
			if (mine !== asked) return;
			now = answer;
			error = '';
		} catch (e) {
			if (mine !== asked) return;
			error = words(e);
		}
		asking = false;
	}
	// again when the character has changed on the way: another device, or the GM
	$effect(() => {
		void [s.level, s.xp_left > 0, s.perks.length, s.reading.length];
		untrack(ask);
	});

	const one = $derived(now?.skills.find((k) => k.key === skill));
	const step = $derived(!now ? '' : !one ? 'skill' : picks.length < now.count ? 'perks' : 'review');
	const flagged = (p: PerkCard) => flags[p.id] ?? p.flagged;
	/** They can take a perk from something they read: only then there's a box for it. */
	const publications = $derived(!!now?.perks.some((p) => p.read && !p.why.length));
	const shown = $derived.by(() => {
		const f = find.trim().toLowerCase();
		return (now?.perks ?? []).filter(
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
	function take(p: PerkCard) {
		const d = detail(p);
		if (d === null || asking) return;
		picks.push({ id: p.id, detail: d });
		show(null);
		ask();
	}
	function undo() {
		picks.pop();
		show(null);
		ask();
	}
	function choose(key: string | null) {
		skill = key;
		show(null);
		ask();
	}
	function flag(p: PerkCard) {
		flags[p.id] = !flagged(p);
		play.do({ do: 'flag', id: p.id, on: flags[p.id] });
	}
	const accept = () => play.do({ do: 'level', from: now!.from, change: { up, skill, picks: $state.snapshot(picks) } });
</script>

<Dialog title={now ? `level ${now.from} -> ${now.to}` : up ? 'level up' : 'de-level'} {play} {close}>
	{#if error}
		<p class="bad" role="alert">{error}</p>
		<button onclick={ask}>try again</button>
	{:else if !now}
		<p class="dim">loading...</p>
	{:else}
		{#if one}
			<div class="line">
				<span class="grow">{one.name} {one.now} -&gt; {one.after}</span>
				<button aria-label="another skill" onclick={() => choose(null)}>change</button>
			</div>
		{/if}
		{#each now.picked as p, i (i)}
			<div class="line">
				<span class="grow">{up ? '+' : '-'} {p}</span>
				{#if i === now.picked.length - 1}<button aria-label="undo {p}" disabled={asking} onclick={undo}>undo</button>{/if}
			</div>
		{/each}
		{#if now.problem}<p class="bad" role="alert">{now.problem}</p>{/if}

		{#if step === 'skill'}
			<h2>skill to {up ? 'raise' : 'lower'} by one rank</h2>
			<ul>
				{#each now.skills as k (k.key)}
					<li><button class="pick" onclick={() => choose(k.key)}><span class="grow">{k.name}</span> {k.now} -&gt; {k.after} <span class="dim">max {k.max}</span></button></li>
				{:else}
					<li class="bad">
						{up ? 'no skill can be raised at this level' : 'no single rank less fits under the lower level\'s maximum: this needs the GM'}
					</li>
				{/each}
			</ul>
		{:else if step === 'perks'}
			<h2>{up ? 'perk' : 'perk to give back'}{now.count > 1 ? ` ${picks.length + 1} of ${now.count}` : ''}</h2>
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
							{#if up}<button aria-pressed={flagged(p)} class={{ main: flagged(p) }} aria-label="flag {p.name}" onclick={() => flag(p)}>{flagged(p) ? 'flagged' : 'flag'}</button>{/if}
						</div>
						{#each p.why as w (w)}<p class="bad">{w}</p>{/each}
						<p class={{ text: true, dim: true, short: open !== p.id }}>{p.text}</p>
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
							<p><button class="main" disabled={asking || detail(p) === null} onclick={() => take(p)}>{up ? 'take' : 'give back'} {p.name}</button></p>
						{/if}
					</li>
				{:else}
					<li class="dim">{now.perks.length ? 'no perks match' : up ? 'no perk can be taken' : 'no perk can be given back'}</li>
				{/each}
			</ul>
		{:else}
			{#if now.changes.length}
				<h2>what changes</h2>
				<ul>
					{#each now.changes as c (c.name)}<li class="line"><span class="grow">{c.name}</span> {c.from} -&gt; <b>{c.to}</b></li>{/each}
				</ul>
				<p class="dim">{up ? 'The health and luck points you have now stay as they are.' : 'Your xp stays as it is.'}</p>
			{/if}
			<p><button class="main" disabled={asking || !!now.problem || play.unsent} onclick={accept}>{up ? 'level up' : 'de-level'}</button></p>
		{/if}
	{/if}
</Dialog>

<style>
	.pick { width: 100%; gap: 0.8rem; justify-content: flex-start; text-align: left; margin: 0.15rem 0; }
	.check { margin: 0.3rem 0; }
	.card { background: none; }
	.open { border-color: var(--text); }
	.text { white-space: pre-wrap; overflow-wrap: anywhere; }
	.short { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
	select { width: auto; max-width: 100%; flex: 1 1 10rem; }
	.pick:hover:enabled .dim { color: inherit; }
</style>
