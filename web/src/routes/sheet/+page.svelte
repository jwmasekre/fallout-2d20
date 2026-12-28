<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { beforeNavigate } from '$app/navigation';
	import Add from '#lib/Add.svelte';
	import Count from '#lib/Count.svelte';
	import Dialog from '#lib/Dialog.svelte';
	import ItemWindow, { type Opened } from '#lib/Item.svelte';
	import Level from '#lib/Level.svelte';
	import Page from '#lib/Page.svelte';
	import Party from '#lib/Party.svelte';
	import Reading from '#lib/Reading.svelte';
	import { Play } from '#lib/play.svelte.ts';
	import { catalog, type Addictive, type Amount, type Carried, type Change, type Piece, type Played, type Rolled, type Stack, type Told, type Worn } from '#lib/sheet.ts';

	const id = page.url.searchParams.get('id') ?? '';
	const rarities = ['common', 'uncommon', 'rare'];
	type Tab = 'fight' | 'skills' | 'things' | 'party' | 'about';
	let picked = $state<Tab>('fight');

	// an addictive one was used: the roll
	let addictive = $state<Addictive | null>(null);
	let rolled = $state<Rolled | null>(null);
	let doses = $state(1);
	let rerolled = $state(false);

	let adding = $state(false);
	let reading = $state(false);
	let levelling = $state<'up' | 'down' | null>(null);
	let opened = $state<Opened | null>(null);
	let consumable = $state<number | null>(null);
	/** What generic junk is, by rarity. */
	let is = $state(['', '', '']);

	const play = new Play(id, (p: Played, of: Change) => {
		if (p.addictive) {
			addictive = p.addictive;
			rolled = null;
			rerolled = false;
		}
		if (p.rolled) rolled = p.rolled;
		// (refused: the window stays, and says why)
		if (of.do === 'level' && !p.refused) levelling = null;
		// the weapon has another place now
		if (p.at !== null && 'mod_id' in of && opened?.kind === of.kind && opened.at === of.at) opened = { ...opened, at: p.at };
		if (of.do === 'notes' && notes) {
			// refused: what's written stays, to be saved over the new ones
			if (p.refused) notes = { ...notes, was: play.sheet?.notes ?? '', clash: true };
			else notes = null;
		}
	});
	const s = $derived(play.sheet);
	// (only when somebody or something goes along, or knows them)
	const along = $derived(play.companions.length + play.vehicles.length + play.settlements.length + play.factions.length > 0);
	const tabs = $derived<Tab[]>(along ? ['fight', 'skills', 'things', 'party', 'about'] : ['fight', 'skills', 'things', 'about']);
	const tab = $derived(tabs.includes(picked) ? picked : 'fight');
	const eaten = $derived(s?.consumables.find((c) => c.id === consumable));

	onMount(() => {
		play.start();
		return () => play.stop();
	});
	beforeNavigate((to) => {
		// closing the page would lose it
		if (to.willUnload && play.unsent) to.cancel();
	});

	/** An amount as it is with the taps that are on their way. */
	const now = (value: number, c: Amount) => play.now(value, c);
	const by = (c: Amount) => (n: number) => play.do({ ...c, by: n });

	const groups = $derived.by(() => {
		const all = new Map<string, Worn[]>();
		for (const a of s?.apparel ?? []) all.set(a.kind, [...(all.get(a.kind) ?? []), a]);
		return [...all];
	});

	let notes = $state<{ was: string; text: string; clash: boolean } | null>(null);
	function saveNotes() {
		if (!notes) return;
		play.do({ do: 'notes', was: notes.was, text: notes.text });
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

{#snippet wearing(list: Worn[], what: 'wear' | 'module')}
	<ul>
		{#each list as a (a.at)}
			<li class="line">
				<button class="name grow" onclick={() => (opened = { kind: what === 'wear' ? 'apparel' : 'module', at: a.at, id: a.id })}>
					{a.name}{a.slots.some((x) => x.on) || a.legendary ? ' *' : ''}
				</button>
				{#if a.fixed}
					<span class="dim">on a frame</span>
				{:else if a.power}
					<span class="dim">goes on a frame</span>
				{:else}
					<button aria-pressed={a.on} class={{ main: a.on }} onclick={() => play.do({ do: what, at: a.at, id: a.id, on: !a.on })}>
						{a.frame ? (a.on ? 'get out' : 'get in') : a.on ? 'worn' : 'wear'}
					</button>
				{/if}
			</li>
		{/each}
	</ul>
{/snippet}

{#snippet counted(title: string, kind: string, list: (Stack | Carried)[], amount: (x: Stack | Carried) => Amount)}
	{#if list.length}
		<h2>{title}</h2>
		<ul class="steps">
			{#each list as x, i (i)}
				<li class="line">
					<span class="grow">{x.name} <span class="dim">{x.text}</span>{#if kind} <Page {kind} id={x.id} />{/if}</span>
					<Count label={x.name} show={false} value={now(x.have, amount(x))} change={by(amount(x))} />
				</li>
			{/each}
		</ul>
	{/if}
{/snippet}

{#snippet piece(p: Piece)}
	<p class="dim">{p.name}{p.max > 0 && p.health === 0 ? ' (broken)' : ''}</p>
	<Count
		label={p.name}
		show={false}
		value={now(p.health, { do: 'piece', at: p.at, id: p.id, by: 0 })}
		max={p.max}
		change={by({ do: 'piece', at: p.at, id: p.id, by: 0 })}
	/>
{/snippet}

{#snippet injury(slot: number, hurt: number, text: string)}
	{#if hurt > 0}<p class="bad">injured{hurt > 1 ? ` x${hurt}` : ''}: {text}</p>{/if}
	<div class="row">
		<button onclick={() => play.do({ do: 'injury', slot, by: 1 })}>+ injury</button>
		{#if hurt > 0}<button onclick={() => play.do({ do: 'injury', slot, by: -1 })}>treated</button>{/if}
	</div>
{/snippet}

<svelte:head><title>{s?.name || 'character'} - fallout 2d20</title></svelte:head>

{#if !s}
	{#if play.error}
		<p class="bad" role="alert">{play.error}</p>
		<p><a class="button" href="/">back to the characters</a></p>
	{:else}
		<p class="dim">loading...</p>
	{/if}
{:else}
	<div class="row">
		<h1>{s.name || '(no name)'}</h1>
		<a class="button push" data-sveltekit-reload href="/app/#{s.id}">full sheet</a>
	</div>
	<div class="row">
		<span class="dim">level {s.level} {s.origin.name}{s.party ? ` · ${s.party}` : ''}</span>
		{#if s.xp_left <= 0}<button class="main" onclick={() => (levelling = 'up')}>level up</button>{/if}
	</div>

	<div class="special">
		{#each s.special as a (a.name)}<span>{a.name}&nbsp;<b>{a.value}{a.changed ? '*' : ''}</b></span>{/each}
	</div>

	<div class="top">
		<div class="vitals">
			<Count tight label="health" value={now(s.health, { do: 'health', by: 0 })} max={s.max_health} change={by({ do: 'health', by: 0 })} />
			<Count tight label="luck" value={now(s.luck, { do: 'luck', by: 0 })} max={s.max_luck} change={by({ do: 'luck', by: 0 })} />
			<Count tight label="rads" value={now(s.rads, { do: 'rads', by: 0 })} change={by({ do: 'rads', by: 0 })} />
		</div>
		<div class="tabs" role="tablist">
			{#each tabs as t (t)}
				<button role="tab" aria-selected={tab === t} class={{ main: tab === t }} onclick={() => (picked = t)}>{t}</button>
			{/each}
		</div>
	</div>

	<div aria-live="polite">
		{#if play.waiting}<p class="bad">can't reach the server{play.unsent ? ': your changes are sent when it answers' : ''}</p>{/if}
		{#if play.error}<p class="bad">{play.error}</p>{/if}
		{#each play.notes as note, i (i)}
			<p class="card row">{note} <button class="push" onclick={() => play.notes.splice(i, 1)}>ok</button></p>
		{/each}
	</div>

	{#if addictive}
		<section class="card">
			<h2>{addictive.name}: addiction roll</h2>
			{#if addictive.immune}
				<p>No roll is needed. {addictive.immune}</p>
				<button onclick={() => (addictive = null)}>ok</button>
			{:else if rolled}
				<p>{rolled.faces.length ? `rolled ${rolled.faces.join('  ')} (${rolled.effects} Effects)` : 'no dice to roll'}</p>
				<p class={{ bad: rolled.addicted }}>{rolled.addicted ? `addicted to ${addictive.name}` : 'not addicted'}</p>
				<div class="row">
					<button
						onclick={() => {
							if (rolled?.addicted) play.do({ do: 'addicted', id: addictive!.id });
							addictive = null;
						}}>ok</button
					>
					{#if addictive.reroll && !rerolled}
						<button
							onclick={() => {
								rerolled = true;
								play.do({ do: 'roll_addiction', id: addictive!.id, doses });
							}}>roll again (Blood Cleanser)</button
						>
					{/if}
				</div>
			{:else}
				<p>
					A combat die for each {addictive.alcohol ? 'alcoholic drink' : 'dose'} this session; {addictive.rating} or more Effects means addicted.
					{#if addictive.fewer_dice}Chem Resistant: {addictive.fewer_dice} fewer.{/if}
				</p>
				<label>how many this session, this one included? <input type="number" min="1" max="50" bind:value={doses} /></label>
				<div class="row">
					<button class="main" disabled={!(doses >= 1 && doses <= 50)} onclick={() => play.do({ do: 'roll_addiction', id: addictive!.id, doses: Math.floor(doses) })}>roll for me</button>
					<button
						onclick={() => {
							play.do({ do: 'addicted', id: addictive!.id });
							addictive = null;
						}}>I rolled: addicted</button
					>
					<button onclick={() => (addictive = null)}>I rolled: not addicted</button>
				</div>
			{/if}
		</section>
	{/if}

	{#if tab === 'fight'}
		<p class="facts">
			<span>defense <b>{s.defense}</b></span><span>initiative <b>{s.initiative}</b></span><span>melee <b>+{s.melee} CD</b></span>
			<span>poison DR <b>{s.poison}</b></span>
			{#if play.ap}<span>party AP <b>{play.ap[0]}/{play.ap[1]}</b></span>{/if}
			{#if s.max_health < s.full_health}<span class="dim">{s.full_health} health without rads</span>{/if}
		</p>
		{#each s.states as state (state)}<p class="dim">{state}</p>{/each}
		{#if s.fatigue || s.addictions.length || s.diseases.length}
			{#if s.fatigue}<p class="bad">fatigue {s.fatigue}</p>{/if}
			{@render told([...s.addictions, ...s.diseases])}
		{/if}
		{#if s.effects.length}
			<h2>active effects</h2>
			<ul>
				{#each s.effects as e, i (i)}
					<li class="line">
						<span class="grow">{e.name} <span class="dim">{e.text}</span></span>
						<button onclick={() => play.do({ do: 'end_effect', at: i, name: e.name })}>end</button>
					</li>
				{/each}
			</ul>
		{/if}

		<h2>weapons</h2>
		{#each s.weapons as w (w.at)}
			<div class="card">
				<div class="row">
					<button class="name" onclick={() => (opened = { kind: 'weapon', at: w.at, id: w.id })}><b>{w.name}</b></button>
					<span class="push">{w.skill}{w.tagged ? '*' : ''} TN <b>{w.target}</b></span>
				</div>
				<p class="facts">
					<span><b>{w.damage}</b> {w.kind}</span>
					{#if w.rate && w.rate !== '0'}<span>rate {w.rate}</span>{/if}
					<span>{w.range}</span>
					{#if w.effects}<span>{w.effects}</span>{/if}
					{#if w.qualities}<span class="dim">{w.qualities}</span>{/if}
				</p>
				{#if w.against}<p class="dim">{w.against}</p>{/if}
				{#if w.loaded !== null}
					<div class="row">
						{#if w.fits.length}
							<select
								aria-label="{w.name}: ammunition"
								value={w.loaded}
								onchange={(e) => play.do({ do: 'load', at: w.at, id: w.id, ammo: Number(e.currentTarget.value) })}
							>
								{#each [...w.fits].sort((a, b) => Number(b.have > 0) - Number(a.have > 0)) as f (f.id)}
									<option value={f.id}>{f.name}{f.have ? ` (${f.have})` : ''}{f.text ? `: ${f.text}` : ''}</option>
								{/each}
							</select>
						{:else}
							<span>{w.ammo}</span>
						{/if}
						<div class="push">
							<Count
								label="{w.name}: {w.ammo}"
								show={false}
								value={now(w.have, { do: 'ammo', id: w.loaded, by: 0 })}
								change={by({ do: 'ammo', id: w.loaded, by: 0 })}
							/>
						</div>
					</div>
				{/if}
				{#if w.mods}<details><summary>mods and specials</summary><p class="text">{w.mods}</p></details>{/if}
			</div>
		{:else}
			<p class="dim">no weapons</p>
		{/each}

		<h2>damage resistance</h2>
		<div class="limbs">
			{#each s.limbs as l (l.name)}
				<div class="card">
					<b>{l.name}</b>
					<p class="facts"><span>phys <b>{l.physical}</b></span><span>energy <b>{l.energy}</b></span><span>rad <b>{l.radiation}</b></span></p>
					{#if l.piece}
						{@render piece(l.piece)}
					{:else}
						<p class="dim">{l.worn.join(', ') || '-'}</p>
					{/if}
					{#if l.slot !== null}
						{@render injury(l.slot, now(l.injuries, { do: 'injury', slot: l.slot, by: 0 }), l.injury)}
					{/if}
				</div>
			{/each}
		</div>
	{:else if tab === 'skills'}
		<table>
			<thead><tr><th>skill</th><th></th><th class="r">rank</th><th class="r">TN</th><th class="r">critical</th></tr></thead>
			<tbody>
				{#each s.skills as k (k.name)}
					<tr class={{ tagged: k.tagged }}>
						<td>{k.name}{k.tagged ? ' *' : ''}</td>
						<td class="dim">{k.attribute}</td>
						<td class="r">{k.rank}</td>
						<td class="r"><b>{k.target}</b></td>
						<td class="r dim">{k.critical > 1 ? `1-${k.critical}` : '1'}</td>
					</tr>
				{/each}
			</tbody>
		</table>
		<p class="dim">* tagged. TN is the target number with the usual attribute.</p>
	{:else if tab === 'things'}
		<ul class="steps">
			<li class="line">
				<span class="grow">caps</span>
				<Count label="caps" show={false} value={now(s.caps, { do: 'caps', by: 0 })} change={by({ do: 'caps', by: 0 })} />
			</li>
			{#if !s.specific_junk}
				{#each rarities as name, slot (name)}
					<li class="line">
						<span class="grow">{name} junk</span>
						<Count label="{name} junk" show={false} value={now(s.junk[slot], { do: 'junk', slot, by: 0 })} change={by({ do: 'junk', slot, by: 0 })} />
					</li>
				{/each}
			{/if}
			<li class="line">
				<span class="grow">weight</span>
				<span class={{ bad: s.weight > s.max_weight }}>{s.weight} / {s.max_weight}</span>
			</li>
		</ul>
		<p class="row"><button class="main" onclick={() => (adding = true)}>add things</button> <a class="button" href="/stores?id={s.id}">stores</a></p>
		{#if s.specific_junk}
			<h2>junk</h2>
			<ul class="steps">
				{#each s.materials as m (m.name)}
					<li class="line">
						<span class="grow">{m.name} <span class="dim">{rarities[m.rarity]}</span></span>
						<Count label={m.name} show={false} value={now(m.have, { do: 'material', name: m.name, by: 0 })} change={by({ do: 'material', name: m.name, by: 0 })} />
					</li>
				{/each}
				{#each rarities as name, slot (name)}
					{#if s.generic[slot] > 0}
						<li class="line sort">
							<span class="grow bad">{name}, unknown: {s.generic[slot]}</span>
							{#await catalog({ character: play.id }) then c}
								<select aria-label="what {name} junk is" bind:value={is[slot]}>
									<option value="">one of it is...</option>
									{#each c.materials.filter((m) => m.rarity === slot) as m (m.name)}<option>{m.name}</option>{/each}
								</select>
							{/await}
							<button disabled={!is[slot] || play.unsent} onclick={() => play.do({ do: 'identify', name: is[slot], n: 1 })}>say so</button>
							<button disabled={play.unsent} onclick={() => play.do({ do: 'guess', slot })}>all at random</button>
						</li>
					{/if}
				{/each}
			</ul>
			{#if s.generic.some((n) => n > 0)}<p class="dim">Unknown junk can't be used until you say what it is.</p>{/if}
		{/if}
		{#if s.weapons.length}
			<h2>weapons</h2>
			<ul>
				{#each s.weapons as w (w.at)}
					<li class="line"><button class="name grow" onclick={() => (opened = { kind: 'weapon', at: w.at, id: w.id })}>{w.name}</button></li>
				{/each}
			</ul>
		{/if}
		{#if s.consumables.length}
			<h2>consumables</h2>
			<ul>
				{#each s.consumables as c, i (i)}
					<li class="line">
						<span class="grow">
							<button class="name" onclick={() => (consumable = c.id)}>{c.name}{c.have > 1 ? ` x${c.have}` : ''}</button> <span class="dim">{c.text}</span>
						</span>
						<button disabled={c.have < 1 || play.unsent} onclick={() => play.do({ do: 'use', id: c.id })}>use</button>
					</li>
				{/each}
			</ul>
		{/if}
		{#each groups as [kind, list] (kind)}
			<h2>{kind}</h2>
			{@render wearing(list, 'wear')}
		{/each}
		{#if s.modules.length}
			<h2>modules</h2>
			{@render wearing(s.modules, 'module')}
		{/if}
		{@render counted('ammo', 'ammo', s.ammo, (x) => ({ do: 'ammo', id: x.id, by: 0 }))}
		{@render counted('gear', 'gear', s.gear, (x) => ({ do: 'stack', kind: 'gear', id: x.id, by: 0 }))}
		{@render counted('mods', '', s.mods, (x) => ({ do: 'carried_mod', kind: (x as Carried).kind, id: x.id, for_id: (x as Carried).for_id, by: 0 }))}
		{#if s.misc.length}
			<h2>misc</h2>
			{#each s.misc as m, i (i)}
				<details>
					<summary>{m.text}</summary>
					<div class="row">
						{#each m.ways as way, n (n)}
							<button disabled={play.unsent} onclick={() => play.do({ do: 'break_down', at: i, text: m.text, way: n })}>break down: {way}</button>
						{/each}
						<button disabled={play.unsent} onclick={() => play.do({ do: 'remove_misc', at: i, text: m.text })}>remove</button>
					</div>
				</details>
			{/each}
		{/if}
		<p class="dim">Tap a name for its mods and more. Crafting is in the <a data-sveltekit-reload href="/app/#{s.id}">full sheet</a>.</p>
	{:else if tab === 'party'}
		<Party {play} />
	{:else}
		<div class="row">
			<Count label="xp" value={now(s.xp, { do: 'xp', by: 0 })} change={by({ do: 'xp', by: 0 })} />
			{#if s.xp_left > 0}
				<span class="dim">{s.xp_left} to the next level</span>
			{:else}
				<button class="main" onclick={() => (levelling = 'up')}>level up</button>
			{/if}
			{#if s.level > 1 && s.xp < s.xp_level}<button onclick={() => (levelling = 'down')}>de-level</button>{/if}
		</div>
		<h2>notes</h2>
		{#if notes}
			{#if notes.clash || notes.was !== s.notes}
				<p class="bad">They were changed in the meantime. Now they are:</p>
				<p class="text dim">{s.notes}</p>
			{/if}
			<textarea aria-label="notes" rows="12" bind:value={notes.text}></textarea>
			<div class="row">
				<button class="main" disabled={play.unsent} onclick={saveNotes}>save</button>
				<button onclick={() => (notes = null)}>cancel</button>
			</div>
		{:else}
			{#if s.notes}<p class="text">{s.notes}</p>{:else}<p class="dim">nothing yet</p>{/if}
			<button onclick={() => (notes = { was: s.notes, text: s.notes, clash: false })}>change</button>
		{/if}
		<h2>origin and background</h2>
		{@render told([s.origin, s.background].filter((t) => t.name))}
		<h2>traits</h2>
		{@render told(s.traits)}
		<h2>perks</h2>
		{@render told(s.perks)}
		<p><button onclick={() => (reading = true)}>publications read: {s.reading.length}</button></p>
	{/if}
	{#if levelling}<Level {play} up={levelling === 'up'} close={() => (levelling = null)} />{/if}
	{#if reading}<Reading {play} close={() => (reading = false)} />{/if}
	{#if adding}<Add {play} close={() => (adding = false)} />{/if}
	{#if opened}<ItemWindow {play} {opened} close={() => (opened = null)} />{/if}
	{#if eaten}
		<Dialog title={eaten.name} {play} close={() => (consumable = null)}>
			<p>{eaten.text}</p>
			<p><Page kind="consumables" id={eaten.id} /></p>
			<div class="row">
				<Count label="how many" value={now(eaten.have, { do: 'stack', kind: 'consumable', id: eaten.id, by: 0 })} change={by({ do: 'stack', kind: 'consumable', id: eaten.id, by: 0 })} />
			</div>
		</Dialog>
	{/if}
{/if}

<style>
	h1 { margin: 0; }
	/* health and the tabs stay in reach */
	.top { position: sticky; top: 0; z-index: 1; background: var(--back); border-bottom: 1px solid var(--line); padding: 0.4rem 0; }
	.vitals { display: flex; flex-wrap: wrap; gap: 0.3rem 0.6rem; margin-bottom: 0.4rem; }
	section h2 { margin-top: 0; }
	.special { display: flex; flex-wrap: wrap; gap: 0 0.9rem; margin: 0.4rem 0; }
	.tabs { display: flex; gap: 0.25rem; }
	.tabs button { flex: 1 1 auto; padding: 0.3rem 0.15rem; }
	.facts { display: flex; flex-wrap: wrap; gap: 0 1.2rem; }
	.limbs { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 16rem), 1fr)); gap: 0.6rem; }
	.limbs .card { margin: 0; }
	.steps { --number: 5rem; }
	.text { white-space: pre-wrap; overflow-wrap: anywhere; }
	.sort { flex-wrap: wrap; }
	.sort .grow { flex-basis: 100%; }
	select { width: auto; max-width: 100%; flex: 1 1 10rem; }
	table { width: 100%; border-collapse: collapse; }
	th { text-align: left; font-weight: normal; color: var(--dim); }
	td, th { padding: 0.3rem 0.4rem; border-bottom: 1px solid var(--panel); }
	.r { text-align: right; }
	.tagged { background: var(--panel); }
</style>
