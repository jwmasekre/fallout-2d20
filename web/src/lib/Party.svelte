<script lang="ts">
	// their companion and allies, and the party's vehicles, settlements and reputation
	import Count from '#lib/Count.svelte';
	import type { Play } from '#lib/play.svelte.ts';
	import type { Amount, Companion, Rank, Told } from '#lib/sheet.ts';

	let { play }: { play: Play } = $props();
	/** What's picked, by companion. */
	let place = $state<Record<string, string>>({});
	let skill = $state<Record<string, string>>({});
	let perk = $state<Record<string, string>>({});

	const by = (c: Amount) => (n: number) => play.do({ ...c, by: n });
	const health = (c: Companion): Amount => ({ do: 'companion_health', id: c.id, by: 0 });
	const luck = (c: Companion): Amount => ({ do: 'companion_luck', id: c.id, by: 0 });
	const points = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'} to spend`;
	const grows = (c: Companion) => c.level_to !== null || c.attribute_points > 0 || c.skill_points > 0 || c.perk_points > 0;
	/** Each place once, with how often. */
	const hurt = (c: Companion) => [...new Set(c.injuries)].map((name) => ({ name, n: c.injuries.filter((i) => i === name).length }));
</script>

{#snippet facts(list: Told[])}
	<p class="facts">
		{#each list as f, i (i)}<span>{f.name} <b>{f.text}</b></span>{/each}
	</p>
{/snippet}

{#snippet told(title: string, list: Told[])}
	{#if list.length}
		<h3>{title}</h3>
		{#each list as t, i (i)}<p><b>{t.name}</b>{t.name && t.text ? ': ' : ''}<span class="text">{t.text}</span></p>{/each}
	{/if}
{/snippet}

{#each play.companions as c (c.id)}
	<section class="card" aria-label={c.name}>
		<div class="row"><b>{c.name}</b> <span class="dim push">{c.role}</span></div>
		<p class="dim">{c.line}</p>
		<ul class="steps">
			<li class="line">
				<span class="grow">health</span>
				<Count label="health" show={false} value={play.now(c.health, health(c))} max={c.max_health} change={by(health(c))} />
			</li>
			<li class="line">
				<span class="grow">luck</span>
				<Count label="luck" show={false} value={play.now(c.luck, luck(c))} change={by(luck(c))} />
			</li>
		</ul>
		{#if c.health <= 0}<p class="bad">defeated: back at 1 health after the fight</p>{/if}
		{#each hurt(c) as h (h.name)}
			<div class="row">
				<span class="bad">injured: {h.name}{h.n > 1 ? ` x${h.n}` : ''}</span>
				<button class="push" disabled={play.unsent} onclick={() => play.do({ do: 'companion_injury', id: c.id, place: h.name, by: -1 })}>treated</button>
			</div>
		{/each}
		<div class="row pick">
			<select aria-label="{c.name}: where it's injured" bind:value={() => place[c.id] ?? '', (v) => (place[c.id] = v)}>
				<option value="">injured at...</option>
				{#each c.places as p (p)}<option>{p}</option>{/each}
			</select>
			<button
				disabled={!place[c.id] || play.unsent}
				onclick={() => {
					play.do({ do: 'companion_injury', id: c.id, place: place[c.id], by: 1 });
					place[c.id] = '';
				}}>+ injury</button
			>
		</div>

		{#if grows(c)}
			<div class="grow-up">
				{#if c.level_to !== null}
					<p><button class="main" disabled={play.unsent} onclick={() => play.do({ do: 'companion_level', id: c.id })}>level up to {c.level_to}</button></p>
				{/if}
				{#if c.attribute_points > 0}
					<p>{points(c.attribute_points, 'attribute point')}</p>
					<div class="row">
						{#each c.attributes as a (a.at)}
							<button disabled={!a.open || play.unsent} onclick={() => play.do({ do: 'companion_attribute', id: c.id, at: a.at })}>+{a.name} ({a.value})</button>
						{/each}
					</div>
				{/if}
				{#if c.skill_points > 0}
					<p>{points(c.skill_points, 'skill rank')}</p>
					<div class="row pick">
						<select aria-label="{c.name}: skill" bind:value={() => skill[c.id] ?? '', (v) => (skill[c.id] = v)}>
							<option value="">skill...</option>
							{#each c.skills.filter((k) => k.open) as k (k.at)}<option value={String(k.at)}>{k.name} ({k.value})</option>{/each}
						</select>
						<button disabled={!skill[c.id] || play.unsent} onclick={() => play.do({ do: 'companion_skill', id: c.id, at: Number(skill[c.id]) })}>+1</button>
					</div>
				{/if}
				{#if c.perk_points > 0}
					<p>{points(c.perk_points, 'companion perk')}</p>
					<div class="row pick">
						<select aria-label="{c.name}: perk" bind:value={() => perk[c.id] ?? '', (v) => (perk[c.id] = v)}>
							<option value="">perk...</option>
							{#each c.perks as p (p.name)}<option>{p.name}</option>{/each}
						</select>
						<button
							disabled={!perk[c.id] || play.unsent}
							onclick={() => {
								play.do({ do: 'companion_perk', id: c.id, name: perk[c.id] });
								perk[c.id] = '';
							}}>take it</button
						>
					</div>
					{#each c.perks.filter((p) => p.name === perk[c.id]) as p (p.name)}<p class="text">{p.text}</p>{/each}
				{/if}
			</div>
		{/if}

		{@render told('attacks', c.attacks)}
		<details>
			<summary>stat block</summary>
			{#if c.about}<p class="text">{c.about}</p>{/if}
			{@render facts(c.attributes.map((a) => ({ name: a.name, text: String(a.value) })))}
			{#if c.skills.some((k) => k.value > 0 || k.tagged)}
				{@render facts(c.skills.filter((k) => k.value > 0 || k.tagged).map((k) => ({ name: k.name + (k.tagged ? '*' : ''), text: String(k.value) })))}
			{/if}
			{@render facts(c.facts)}
			{#each c.remarks as r, i (i)}<p class="dim">{r}</p>{/each}
			{@render told('special abilities', c.abilities)}
			{#if c.items}<h3>inventory</h3><p>{c.items}</p>{/if}
		</details>
	</section>
{/each}
{#if play.companions.length}
	<p class="dim">They act on your turn. The GM adds them, and puts armor on a dog.</p>
{/if}

{#if play.vehicles.length}<h2>vehicles</h2>{/if}
{#each play.vehicles as v (v.id)}
	<section class="card" aria-label={v.name}>
		<div class="row"><b>{v.name}</b> <span class="dim push">{v.owner ? `${v.owner}'s` : "the party's"}</span></div>
		{#if v.kind !== v.name}<p class="dim">{v.kind}</p>{/if}
		<p class="facts">
			<span>health <b>{v.health}/{v.max_health}</b></span><span>fuel <b>{v.fuel}/{v.max_fuel}</b></span>
			{#if !v.wrecked}<span>goes <b>{v.reach}</b> more miles</span>{/if}
		</p>
		{#if v.wrecked}<p class="bad">destroyed</p>{/if}
		{#each v.places.filter((p) => p.injured) as p (p.name)}<p class="bad">{p.name} injured: {p.injured}</p>{/each}
		<p>{v.trunk.length ? `in the trunk: ${v.trunk.join(', ')}` : 'nothing in the trunk'}</p>
		<details>
			<summary>stat block</summary>
			{#each v.about as a, i (i)}<p class="text">{a}</p>{/each}
			{@render facts(v.facts)}
			<table>
				<thead><tr><th>d20</th><th>location</th><th class="r">phys</th><th class="r">energy</th></tr></thead>
				<tbody>
					{#each v.places as p (p.name)}
						<tr class={{ bad: p.injured }}><td>{p.d20}</td><td>{p.name}</td><td class="r">{p.physical}</td><td class="r">{p.energy}</td></tr>
					{/each}
				</tbody>
			</table>
			{@render told('qualities', v.qualities)}
			{@render told('weapons', v.weapons)}
			{@render told('mods', v.mods)}
		</details>
	</section>
{/each}
{#if play.vehicles.length}<p class="dim">The GM looks after the vehicles.</p>{/if}

{#if play.settlements.length}<h2>settlements</h2>{/if}
{#each play.settlements as p (p.id)}
	<section class="card" aria-label={p.name}>
		<div class="row"><b>{p.name}</b> <span class="dim push">day {p.day}</span></div>
		<p class="dim">{p.leader ? `led by ${p.leader}, ` : ''}you're {p.reputation} here</p>
		{#if p.about}<p class="text">{p.about}</p>{/if}
		<p class="facts">
			{#each p.numbers as [name, value, short] (name)}<span class={{ bad: short }}>{name.toLowerCase()} <b>{value}</b></span>{/each}
		</p>
		{#each p.building as b, i (i)}<p>under construction: {b}</p>{/each}
		{#each p.actions.filter((a) => a.who.length) as a (a.name)}<p>today: {a.who.join(', ')} on {a.name.toLowerCase()}</p>{/each}
		<details>
			<summary>what you can do there</summary>
			<p class="dim">One a day: tell the GM.</p>
			{#each p.actions as a (a.name)}
				<p><b>{a.name}</b>: {a.what}{#if a.people > 0}{' '}<span class="dim">({a.people} settler{a.people === 1 ? '' : 's'} on it)</span>{/if}</p>
			{/each}
			{#if p.tasks.length}
				<h3>odd jobs for friends</h3>
				{#each p.tasks as [name, attribute, what] (name)}<p><b>{name}</b> ({attribute}): {what}</p>{/each}
			{/if}
		</details>
		<details>
			<summary>what's there, and who</summary>
			<h3>built</h3>
			<p>{p.built.join(', ') || 'nothing'}</p>
			<h3>stockpile</h3>
			<p>{p.stockpile.join(', ') || 'nothing'}</p>
			{#if p.residents.length}<h3>people</h3>{/if}
			{#each p.residents as [name, about], i (i)}<p><b>{name}</b>{about ? `: ${about}` : ''}</p>{/each}
		</details>
	</section>
{/each}

{#snippet standing(whose: string, r: Rank)}
	<p><span class="dim">{whose}</span> <b class={{ bad: r.rank < 2 }}>{r.rank} {r.word}</b>: {r.meaning}</p>
{/snippet}

{#if play.factions.length}
	<h2>reputation</h2>
	<p class="dim">When they know of you, you can ask to roll an attribute + your rank (0 to 5) instead of a skill.</p>
{/if}
{#each play.factions as f, i (i)}
	<section class="card" aria-label={f.name}>
		<div><b>{f.name}</b></div>
		{#if f.own}{@render standing('you:', f.own)}{/if}
		{@render standing('the party:', f.party)}
		{#if f.about}<p class="text">{f.about}</p>{/if}
	</section>
{/each}

<style>
	h3 { font-size: 1rem; font-weight: normal; margin: 0.8rem 0 0.2rem; color: var(--dim); }
	.steps { --number: 5rem; }
	.facts { display: flex; flex-wrap: wrap; gap: 0 1.2rem; }
	.text { white-space: pre-wrap; overflow-wrap: anywhere; }
	.pick { flex-wrap: nowrap; margin-top: 0.5rem; }
	.pick select { flex: 1; min-width: 0; }
	.pick button { white-space: nowrap; }
	.grow-up { border-top: 1px solid var(--line); margin-top: 0.8rem; }
	table { width: 100%; border-collapse: collapse; }
	th { text-align: left; font-weight: normal; color: var(--dim); }
	td, th { padding: 0.2rem 0.4rem; border-bottom: 1px solid var(--line); }
	.r { text-align: right; }
</style>
