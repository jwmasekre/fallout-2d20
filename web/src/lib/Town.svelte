<script lang="ts">
	// a settlement, run by the GM: who does what today, building, trade, the stockpile
	import About from '#lib/About.svelte';
	import Count from '#lib/Count.svelte';
	import { api, words } from '#lib/api.ts';
	import type { Needs, Thing, Town, TownAct, TownTable } from '#lib/places.svelte.ts';

	let { play, t }: { play: TownTable; t: Town } = $props();
	const path = $derived(`/api/gm/settlements/${encodeURIComponent(t.id)}`);
	const MATERIALS = ['common', 'uncommon', 'rare'];

	// building
	let object = $state('small_shack');
	let label = $state('');
	let count = $state(1);
	let half = $state(false);
	let needs = $state.raw<Needs | null>(null);
	const o = $derived(t.buildable.find((b) => b.key === object));
	const many = $derived(Number.isInteger(count) && count >= 1 && count <= 50 ? count : 0);
	$effect(() => {
		// (again when there's more in the stockpile)
		const ask = `${path}/plan?object=${object}&count=${many || 1}&half=${half && t.contractor}&${t.rev}`;
		let late = false;
		api<Needs>('GET', ask).then((n) => !late && (needs = n), () => {});
		return () => (late = true);
	});
	const groups = $derived([...new Set(t.buildable.map((b) => b.group))]);
	const kinds = $derived([...new Set(t.built.map((b) => b.group))]);

	// trade
	let sell = $state([0, 0]);
	let buy = $state([0, 0]);
	let away = $state(false);
	let days = $state(3);
	const all = $derived([...sell, ...buy].every((n) => Number.isInteger(n) && n >= 0));
	const can = $derived(all && sell[0] <= t.food && sell[1] <= t.water && buy[0] + buy[1] <= t.income && (away ? days >= 1 : [...sell, ...buy].some((n) => n > 0)));
	function trade() {
		play.do({ do: 'trade', food: sell[0], water: sell[1], for_food: buy[0], for_water: buy[1], away: away && t.caravan ? days : null });
		sell = [0, 0];
		buy = [0, 0];
	}

	// the stockpile
	let who = $state('');
	let bag = $state.raw<Thing[]>([]);
	let trouble = $state('');
	let amounts = $state<Record<string, number>>({});
	const person = $derived(t.characters.find((c) => c.id === who));
	$effect(() => {
		if (!person || play.moved < 0) return;
		let late = false;
		api<Thing[]>('GET', `${path}/bag/${encodeURIComponent(person.id)}`).then((b) => !late && ((bag = b), (trouble = '')), (e) => (trouble = words(e)));
		return () => (late = true);
	});
	const amount = (key: string, most: number) => Math.min(most, Math.max(1, Math.trunc(amounts[key] || 1)));

	// reputation, caps, people
	let good = $state(1);
	let bad = $state(0);
	let dice = $state(2);
	let ap = $state(0);
	let name = $state('');
	let about = $state('');
	let sure = $state('');

	const number = (what: string): TownAct & { by: number } => ({ do: 'number', what, by: 0 });
	function settle() {
		const to = play.standing?.to ?? null;
		if (to !== null) play.do({ do: 'reputation', to });
		play.standing = null;
	}
	const small = (n: number) => Math.min(9, Math.max(0, Math.trunc(n || 0)));
	function does(id: string, value: string) {
		const [kind, x] = [value.slice(0, 1), value.slice(1)];
		play.do({ do: 'does', who: id, action: kind === 'a' ? x : null, project: kind === 'p' ? Number(x) : null });
	}
</script>

{#snippet things(list: Thing[], out: boolean)}
	{#each list as x (x.key)}
		<div class="line">
			<span class="grow">{x.name} <span class="dim">x{x.quantity}</span></span>
			{#if person}
				{#if x.quantity > 1}<input class="few" type="number" inputmode="numeric" min="1" max={x.quantity} aria-label="how many {x.name}" bind:value={() => amounts[`${out}${x.key}`] ?? 1, (v) => (amounts[`${out}${x.key}`] = v)} />{/if}
				<button
					aria-label="{out ? 'take' : 'put in'} {x.name}"
					disabled={play.unsent}
					onclick={() => play.do({ do: out ? 'take' : 'put', who: person.id, key: x.key, n: amount(`${out}${x.key}`, x.quantity) })}>{out ? 'take' : 'put in'}</button
				>
			{/if}
		</div>
	{/each}
{/snippet}

<div class="bar">
	<span class="grow"><b>day {t.day}</b> <span class="dim">{t.busy > t.hands ? `${t.busy - t.hands} more at work than there are` : `${t.hands - t.busy} of ${t.hands} settlers free`}</span></span>
	<button class="main" disabled={play.unsent} onclick={() => play.do({ do: 'end_day', day: t.day })}>end the day</button>
</div>
<p class="facts">{#each t.today as [name, value, short] (name)}<span class={{ bad: short }}>{name} <b>{value}</b></span>{/each}</p>
{#if t.attack_in !== null}<p class="bad">an attack is coming in {t.attack_in} day{t.attack_in === 1 ? '' : 's'} (players don't see this)</p>{/if}
{#if t.trader}<p>a trader from the caravan post is here today</p>{/if}
{#if play.fight}<p><a href="/fights?id={play.fight}">the fight is set up</a>: add whoever attacks</p>{/if}

<div class="sides">
	<div>
		{#if t.log.length}
			<section class="card" aria-label="yesterday">
				<h2>day {t.log[0][0]} is over</h2>
				{#each t.log[0][1] as l, i (i)}<p>{l}</p>{:else}<p class="dim">nothing worth telling</p>{/each}
				<button disabled={play.unsent} onclick={() => play.do({ do: 'attack' })}>set up a fight: they're attacked</button>
			</section>
		{/if}
		<section class="card" aria-label="work">
			<h2>who does what today</h2>
			{#each t.work as w (w.key)}
				<div class="line">
					<span class="grow"><b>{w.name}</b>{w.who.length ? `: ${w.who.join(', ')}` : ''} <span class="dim small">{w.what}</span></span>
					<Count tight label="settlers" value={play.now(w.people, { do: 'settlers', action: w.key, by: 0 })} change={(by) => play.do({ do: 'settlers', action: w.key, by })} />
				</div>
			{/each}
			{#each t.sites as s, at (at)}
				<div class="line">
					<span class="grow"><b>build: {s.name}</b>{s.who.length ? `: ${s.who.join(', ')}` : ''} <span class="dim small">{s.text}</span></span>
					<Count tight label="settlers" value={play.now(s.people, { do: 'builders', at, object: s.object, by: 0 })} change={(by) => play.do({ do: 'builders', at, object: s.object, by })} />
				</div>
			{/each}
			<h3>characters, one thing a day</h3>
			{#each t.characters as c (c.id)}
				<label class="line">
					<span class="grow">{c.name}</span>
					<select class="job" value="now" onchange={(e) => does(c.id, e.currentTarget.value)}>
						<option value="now" hidden>{c.does ?? '-'}</option>
						<option value="">nothing here</option>
						{#each t.work as w (w.key)}<option value="a{w.key}">{w.name.toLowerCase()}</option>{/each}
						{#each t.sites as s, i (i)}<option value="p{i}">build: {s.name.toLowerCase()}</option>{/each}
					</select>
				</label>
			{/each}
			{#if t.tasks.length}
				<details>
					<summary>odd jobs for friends</summary>
					{#each t.tasks as x (x.name)}<p><b>{x.name}</b>: {x.text}</p>{/each}
				</details>
			{/if}
		</section>
		<section class="card" aria-label="building">
			<h2>build</h2>
			<label>what <select bind:value={object}>{#each groups as g (g)}<optgroup label={g}>{#each t.buildable.filter((b) => b.group === g) as b (b.key)}<option value={b.key}>{b.name}</option>{/each}</optgroup>{/each}</select></label>
			<div class="two">
				<label>how many <input type="number" inputmode="numeric" min="1" max="50" bind:value={count} /></label>
				{#if o?.store}
					<label>of what <select bind:value={() => (t.specialties.some((s) => s[0] === label) ? label : 'general'), (v) => (label = v)}>{#each t.specialties as [key, name] (key)}<option value={key}>{name}</option>{/each}</select></label>
				{:else}
					<label>which, where <input maxlength="100" autocomplete="off" bind:value={label} /></label>
				{/if}
			</div>
			{#if t.contractor}<label class="row"><input type="checkbox" bind:checked={half} /> half the materials (Contractor): happiness -2</label>{/if}
			{#if needs}
				<p class={{ bad: needs.short }}>{needs.needs}</p>
				{#if needs.effect}<p class="dim">{needs.effect}</p>{/if}
				{#if needs.lacks.length}<p class="bad">nobody in the party has {needs.lacks.join(', ')}; a settler might</p>{/if}
			{/if}
			<button disabled={!many || play.unsent} onclick={() => play.do({ do: 'build', object, label: o?.store && !t.specialties.some((s) => s[0] === label) ? 'general' : label, count: many, half })}>{needs?.short ? 'start building anyway' : 'start building'}</button>
			{#each t.sites as s, at (at)}
				<div class="line"><span class="grow">{s.name} <span class="dim">{s.text}</span></span> <button aria-label="give up {s.name}" disabled={play.unsent} onclick={() => play.do({ do: 'give_up', at, object: s.object })}>give up</button></div>
			{/each}
		</section>
		<section class="card" aria-label="trade">
			<h2>trade</h2>
			{#if t.kept[0] + t.kept[1]}<p class="dim">kept from trading: {t.kept[0]} Food, {t.kept[1]} Water</p>{/if}
			{#each t.trips as d, i (i)}<p class="dim">someone is out trading: back in {d} day{d === 1 ? '' : 's'}</p>{/each}
			<div class="two">
				<label>sell Food <span class="dim">({Math.max(0, t.food - t.need)} to spare)</span> <input type="number" inputmode="numeric" min="0" max={t.food} bind:value={sell[0]} /></label>
				<label>sell Water <span class="dim">({Math.max(0, t.water - t.need)} to spare)</span> <input type="number" inputmode="numeric" min="0" max={t.water} bind:value={sell[1]} /></label>
				<label>Income for Food <input type="number" inputmode="numeric" min="0" max={t.income} bind:value={buy[0]} /></label>
				<label>Income for Water <input type="number" inputmode="numeric" min="0" max={t.income} bind:value={buy[1]} /></label>
			</div>
			{#if t.caravan}
				<label class="row"><input type="checkbox" bind:checked={away} /> send someone out</label>
				{#if away}<label>days <input type="number" inputmode="numeric" min="1" max="60" bind:value={days} /></label>{/if}
			{/if}
			<button disabled={!can || play.unsent} onclick={trade}>{away && t.caravan ? 'off they go' : 'trade'}</button> <span class="dim">Income: {t.income}</span>
		</section>
	</div>
	<div>
		<section class="card" aria-label="stockpile">
			<h2>stockpile <span class={t.weight > t.storage ? 'bad' : 'dim'}>{t.weight} of {t.storage} lbs</span></h2>
			<div class="row">
				<button disabled={!t.use_up[0] || play.unsent} onclick={() => play.do({ do: 'eat' })}>eat 2: +1 Food</button>
				<button disabled={!t.use_up[1] || play.unsent} onclick={() => play.do({ do: 'drink' })}>drink 2: +1 Water</button>
				{#if t.use_up[2]}<button disabled={play.unsent} onclick={() => play.do({ do: 'fertilize' })}>fertilize 6 crops</button>{/if}
			</div>
			<label>move things with <select bind:value={who}><option value="">nobody</option>{#each t.characters as c (c.id)}<option value={c.id}>{c.name}</option>{/each}</select></label>
			{@render things(t.stock, true)}
			{#if !t.stock.length}<p class="dim">empty</p>{/if}
			{#if person}
				<details open>
					<summary>what {person.name} has</summary>
					{#if trouble}<p class="bad">{trouble}</p>{/if}
					{@render things(bag, false)}
				</details>
			{/if}
			<p class="dim">materials found elsewhere</p>
			<div class="row">{#each MATERIALS as m, slot (m)}<button onclick={() => play.do({ do: 'materials', slot, by: 10 })}>+10 {m}</button>{/each}</div>
		</section>
		<section class="card" aria-label="what's there">
			<h2>what's there <span class={t.rooms[0] > t.rooms[1] ? 'bad' : 'dim'}>{t.rooms[0]} of {t.rooms[1]} rooms used</span></h2>
			{#each kinds as g (g)}
				<h3>{g}</h3>
				{#each t.built.filter((b) => b.group === g) as b (b.at)}
					<div class="line">
						<input type="checkbox" aria-label="{b.name}: working" checked={b.on} onchange={(e) => play.do({ do: 'working', at: b.at, object: b.object, on: e.currentTarget.checked })} />
						<span class="grow">{b.name} {#if b.dark}<span class="bad">not enough power</span>{/if} <span class="dim small">{b.effect}</span></span>
						{#if b.office !== null}<label class="row own"><input type="checkbox" checked={b.office} onchange={(e) => play.do({ do: 'office', at: b.at, object: b.object, on: e.currentTarget.checked })} /> office</label>{/if}
						{#if sure === `${b.at}${b.object}`}
							<button disabled={play.unsent} onclick={() => { play.do({ do: 'take_down', at: b.at, object: b.object }); sure = ''; }}>yes, one less</button>
						{:else}
							<button aria-label="take down {b.name}" onclick={() => (sure = `${b.at}${b.object}`)}>x</button>
						{/if}
					</div>
				{/each}
			{:else}
				<p class="dim">nothing yet</p>
			{/each}
		</section>
		<section class="card" aria-label="reputation and caps">
			<h2>reputation and caps</h2>
			<label>the party is <select value={t.reputation} onchange={(e) => play.do({ do: 'reputation', to: Number(e.currentTarget.value) })}>{#each t.ranks as r, i (r)}<option value={i}>{i} {r}</option>{/each}</select></label>
			<div class="two">
				<label>good influences <input type="number" inputmode="numeric" min="0" max="9" bind:value={good} /></label>
				<label>bad influences <input type="number" inputmode="numeric" min="0" max="9" bind:value={bad} /></label>
			</div>
			<button disabled={play.unsent} onclick={() => play.do({ do: 'standing', good: small(good), bad: small(bad) })}>reputation test</button>
			{#if play.standing}
				<p aria-live="polite"><span class="faces">{play.standing.dice.join('  ')}</span> {play.standing.text}</p>
				{#if play.standing.to !== null}<button class="main" onclick={settle}>make it {play.standing.to} {t.ranks[play.standing.to]}</button>{/if}
			{/if}
			{#if t.cashing !== null}
				<h3>cash out Income: CHA + Barter, difficulty {t.cashing}</h3>
				{#if person}
					<div class="row">
						<select class="dice" aria-label="dice" bind:value={dice}>{#each [2, 3, 4, 5] as n (n)}<option value={n}>{n}d20</option>{/each}</select>
						<button disabled={play.unsent} onclick={() => { ap = 0; play.do({ do: 'ask_cash', who: person.id, dice }); }}>{person.name} asks</button>
					</div>
					{#if play.cash}
						<p aria-live="polite"><span class="faces">{play.cash.dice.join('  ')}</span> {play.cash.text}</p>
						{#if play.cash.passed}
							<Count label="AP to spend on more" value={ap} max={Math.max(0, t.income - 1)} change={(by) => (ap = Math.min(Math.max(0, t.income - 1), Math.max(0, ap + by)))} />
							<button class="main" onclick={() => { play.do({ do: 'cash', who: person.id, income: 1 + ap }); play.cash = null; }}>cash out {1 + ap} Income</button>
						{/if}
					{/if}
				{:else}
					<p class="dim">pick a character at the stockpile</p>
				{/if}
			{/if}
		</section>
		<section class="card" aria-label="who lives there">
			<h2>who lives there</h2>
			<p>led by {t.leader || 'nobody'}</p>
			<label class="line">
				<span class="grow">a character leads it</span>
				<select class="job" value="" onchange={(e) => { play.do({ do: 'leader', name: '', who: e.currentTarget.value }); e.currentTarget.value = ''; }}>
					<option value="" hidden>pick</option>
					{#each t.characters as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
				</select>
			</label>
			<label>or somebody else <input maxlength="100" autocomplete="off" value={t.leader} onchange={(e) => play.do({ do: 'leader', name: e.currentTarget.value, who: null })} /></label>
			{#each t.residents as r, at (at)}
				<div class="card">
					<div class="row name">
						<input class="grow" aria-label="name" maxlength="100" value={r.name} onchange={(e) => play.do({ do: 'resident', at, was: r.name, name: e.currentTarget.value, about: r.about })} />
						<button aria-label="{r.name || 'they'} left" disabled={play.unsent} onclick={() => play.do({ do: 'leaves', at, name: r.name })}>x</button>
					</div>
					<textarea rows="2" aria-label="what players know of {r.name}" value={r.about} onchange={(e) => play.do({ do: 'resident', at, was: r.name, name: r.name, about: e.currentTarget.value })}></textarea>
				</div>
			{/each}
			<form onsubmit={(e) => { e.preventDefault(); play.do({ do: 'resident', at: null, was: '', name, about }); name = about = ''; }}>
				<label>somebody new <input maxlength="100" autocomplete="off" bind:value={name} /></label>
				<label>what players know of them <input maxlength="500" autocomplete="off" bind:value={about} /></label>
				<button disabled={!name.trim()}>add</button>
			</form>
		</section>
		<details class="card">
			<summary>numbers, and what the place itself gives</summary>
			<div class="steps">
				{#each t.numbers as [what, now, low, high] (what)}
					<div class="line"><span class="grow">{what}</span> <Count show={false} label={what} value={play.now(now, number(what))} min={low} max={high} change={(by) => play.do({ do: 'number', what, by })} /></div>
				{/each}
			</div>
			{#each t.ticks as [what, about, on] (what)}
				<label class="row"><input type="checkbox" checked={on} onchange={(e) => play.do({ do: 'tick', what, on: e.currentTarget.checked })} /> {what} <span class="dim small">{about}</span></label>
			{/each}
		</details>
		<details class="card">
			<summary>name and notes</summary>
			<About of={t} {play} />
		</details>
		{#if t.log.length > 1}
			<details class="card">
				<summary>the last days</summary>
				{#each t.log as [day, lines], i (i)}<p><b>day {day}</b> <span class="dim">{lines.join('; ') || 'nothing worth telling'}</span></p>{/each}
			</details>
		{/if}
	</div>
</div>

<style>
	h2 { margin: 0 0 0.5rem; }
	h3 { font-size: 1rem; font-weight: normal; margin: 0.8rem 0 0.2rem; color: var(--dim); }
	.bar { position: sticky; top: 0; z-index: 1; display: flex; align-items: center; gap: 0.6rem; background: var(--back); border-bottom: 1px solid var(--line); padding: 0.4rem 0; }
	.facts { display: flex; flex-wrap: wrap; gap: 0 1.2rem; }
	.sides { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr)); gap: 0.6rem; align-items: start; }
	.sides > div { min-width: 0; }
	.two { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0 0.6rem; align-items: end; }
	.two label { margin: 0.4rem 0; }
	.small { font-size: 0.85rem; }
	label.line { margin: 0; }
	.job { width: 50%; }
	.few { width: 4.5rem; }
	.dice { width: auto; }
	.own { margin: 0; gap: 0.3rem; }
	.name { flex-wrap: nowrap; margin-bottom: 0.4rem; }
	.steps { --number: 4.5rem; }
	.faces { white-space: pre-wrap; border: 1px solid var(--line); padding: 0.1rem 0.4rem; }
	p { overflow-wrap: anywhere; }
	form { max-width: none; }
</style>
