<script lang="ts">
	// where the party stands with a faction or a place, for the GM
	import About from '#lib/About.svelte';
	import type { Faction, FactionTable, Roll, Side } from '#lib/places.svelte.ts';

	let { play, f }: { play: FactionTable; f: Faction } = $props();
	let doer = $state('');
	let what = $state('');
	let harder = $state(0);
	let asker = $state('');
	let supplies = $state(false);
	let offers = $state(true);
	let by_rank = $state(false);
	let dice = $state(2);
	const who = $derived(f.characters.some((c) => c.id === doer) ? doer : null);
	const asks = $derived(f.characters.find((c) => c.id === asker) ?? f.characters[0]);
	const hard = $derived(Math.min(9, Math.max(0, Math.trunc(harder || 0))));
	function did(good: boolean, text: string) {
		play.do({ do: 'deed', good, what: text, who });
	}
	function own(good: boolean) {
		did(good, what.trim());
		what = '';
	}
</script>

{#snippet result(s: Side, roll: Roll)}
	<p aria-live="polite"><span class="faces">{roll.dice.join('  ')}</span> {roll.text}</p>
	{#if roll.to !== null}<button class="main" disabled={play.unsent} onclick={() => play.do({ do: 'settle', who: s.who, to: roll.to! })}>make it {roll.to} {f.ranks[roll.to]}</button>{/if}
{/snippet}

{#if f.note}<p class="dim">{f.note}</p>{/if}
<div class="sides">
	<div>
		<section class="card" aria-label="where they stand">
			<h2>where they stand</h2>
			{#each f.sides as s (s.who ?? '')}
				<label class="line">
					<span class="grow"><b>{s.name}</b></span>
					<select class="rank" value={s.rank} onchange={(e) => play.do({ do: 'rank', who: s.who, to: Number(e.currentTarget.value) })}>{#each f.ranks as r, i (r)}<option value={i}>{i} {r}</option>{/each}</select>
				</label>
				<p class={s.rank < 2 ? 'bad' : 'dim'}>{s.meaning}</p>
			{/each}
			<details>
				<summary>a rank of their own</summary>
				{#each f.characters as c (c.id)}
					<label class="row"><input type="checkbox" checked={c.own} onchange={(e) => play.do({ do: 'own', who: c.id, on: e.currentTarget.checked })} /> {c.name}</label>
				{/each}
			</details>
		</section>
		<section class="card" aria-label="since the last test">
			<h2>since the last test</h2>
			<label>who did it <select value={who ?? ''} onchange={(e) => (doer = e.currentTarget.value)}><option value="">the party</option>{#each f.characters as c (c.id)}<option value={c.id}>{c.name}</option>{/each}</select></label>
			<h3>for them</h3>
			<div class="row">{#each f.good as g (g)}<button onclick={() => did(true, g)}>{g}</button>{/each}</div>
			<h3>against them</h3>
			<div class="row">{#each f.bad as b (b)}<button onclick={() => did(false, b)}>{b}</button>{/each}</div>
			<label>something else <input maxlength="100" autocomplete="off" bind:value={what} /></label>
			<div class="row"><button disabled={!what.trim()} onclick={() => own(true)}>for them</button> <button disabled={!what.trim()} onclick={() => own(false)}>against them</button></div>
			{#each f.deeds as d, at (at)}
				<div class="line">
					<span class="grow"><b class={{ bad: !d.good }}>{d.good ? '+' : '-'}</b> {d.who} {d.what}</span>
					<button aria-label="take off: {d.what}" disabled={play.unsent} onclick={() => play.do({ do: 'undo', at, what: d.what })}>x</button>
				</div>
			{/each}
			{#if f.deeds.length}<p><button disabled={play.unsent} onclick={() => play.do({ do: 'clear' })}>clear the list for the next quest</button></p>{/if}
		</section>
	</div>
	<div>
		<section class="card" aria-label="reputation test">
			<h2>reputation test</h2>
			<label>harder by <input class="few" type="number" inputmode="numeric" min="0" max="9" bind:value={harder} /></label>
			{#each f.sides as s (s.who ?? '')}
				<div class="test">
					<b>{s.name}</b>
					{#if s.owes}
						<p class="bad">got help at a cost: no test this time</p>
						<div class="row"><button onclick={() => play.do({ do: 'pay', who: s.who })}>pay with a rank</button> <button onclick={() => play.do({ do: 'let_go', who: s.who })}>let it go</button></div>
					{:else}
						<p class="dim">{s.test}{s.can_roll && hard ? ` + ${hard}` : ''}</p>
						{#if s.can_roll}<button disabled={play.unsent} onclick={() => play.do({ do: 'test', who: s.who, harder: hard })}>roll for {s.name}</button>{/if}
						{#if play.tests[s.who ?? '']}
							{@render result(s, play.tests[s.who ?? '']!)}
						{/if}
					{/if}
				</div>
			{/each}
		</section>
		{#if asks}
			<section class="card" aria-label="ask them for something">
				<h2>ask them for something</h2>
				<label>who asks <select value={asks.id} onchange={(e) => { asker = e.currentTarget.value; play.asked = null; }}>{#each f.characters as c (c.id)}<option value={c.id}>{c.name}</option>{/each}</select></label>
				<div class="two">
					<label>for <select bind:value={() => (supplies ? 's' : 'h'), (v) => (supplies = v === 's')}><option value="h">help</option><option value="s">supplies</option></select></label>
					<label>CHA + <select bind:value={() => (by_rank ? 'r' : 's'), (v) => (by_rank = v === 'r')}><option value="s">{supplies ? 'Barter' : 'Speech'}</option><option value="r">reputation</option></select></label>
				</div>
				<label class="row"><input type="checkbox" bind:checked={offers} /> offers something in return</label>
				<div class="row">
					<select class="few" aria-label="dice" bind:value={dice}>{#each [2, 3, 4, 5] as n (n)}<option value={n}>{n}d20</option>{/each}</select>
					<button disabled={play.unsent} onclick={() => play.do({ do: 'ask', who: asks.id, supplies, offers, by_rank, dice })}>roll</button>
				</div>
				{#if play.asked}
					<p aria-live="polite">{#if play.asked.dice.length}<span class="faces">{play.asked.dice.join('  ')}</span>{/if} {play.asked.text}</p>
					{#if !play.asked.passed}<p><button onclick={() => { play.do({ do: 'at_cost', who: asks.id }); play.asked = null; }}>get it at a cost: a rank after this quest</button></p>{/if}
				{/if}
				<p><button disabled={play.unsent} onclick={() => play.do({ do: 'refuse', who: asks.id })}>{asks.own ? asks.name : 'the party'} turned down their request: -1 rank</button></p>
			</section>
		{/if}
		{#if f.place}
			<section class="card" aria-label="what it's like">
				<h2>what it's like</h2>
				<label class="row"><input type="checkbox" checked={f.ratings !== null} onchange={(e) => play.do({ do: 'track', on: e.currentTarget.checked })} /> keep track of outlook, defenses and water</label>
				{#each f.ratings ?? [] as r, which (r.name)}
					<div class="line">
						<span class="grow">{r.name}: <b>{r.rank}</b> <span class={r.rank < 2 ? 'bad' : 'dim'}>{r.text}</span></span>
						<button aria-label="{r.name}: less" disabled={r.rank <= 0 || play.unsent} onclick={() => play.do({ do: 'rate', which, by: -1 })}>-</button>
						<button aria-label="{r.name}: more" disabled={r.rank >= 5 || play.unsent} onclick={() => play.do({ do: 'rate', which, by: 1 })}>+</button>
					</div>
				{/each}
			</section>
		{/if}
		<details class="card">
			<summary>name and notes</summary>
			<About of={f} {play} />
		</details>
		{#if f.log.length}
			<details class="card">
				<summary>how it got here</summary>
				{#each f.log as l, i (i)}<p class="dim">{l}</p>{/each}
			</details>
		{/if}
	</div>
</div>

<style>
	h2 { margin: 0 0 0.5rem; }
	h3 { font-size: 1rem; font-weight: normal; margin: 0.8rem 0 0.2rem; color: var(--dim); }
	.sides { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr)); gap: 0.6rem; align-items: start; }
	.sides > div { min-width: 0; }
	.two { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0 0.6rem; align-items: end; }
	label.line { margin: 0; border: 0; }
	.rank { width: 11rem; }
	.few { width: 6rem; }
	.test { border-top: 1px solid var(--line); padding: 0.5rem 0; }
	.faces { white-space: pre-wrap; border: 1px solid var(--line); padding: 0.1rem 0.4rem; }
	p { overflow-wrap: anywhere; }
	section .row button { text-align: left; }
</style>
