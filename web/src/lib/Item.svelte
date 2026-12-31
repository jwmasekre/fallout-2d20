<script lang="ts">
	// one thing they have: its mods, its legendary effect, the pieces on a
	// frame, and throwing it away
	import Count from '#lib/Count.svelte';
	import Dialog from '#lib/Dialog.svelte';
	import ModList from '#lib/ModList.svelte';
	import Page from '#lib/Page.svelte';
	import { words } from '#lib/api.ts';
	import type { Play } from '#lib/play.svelte.ts';
	import { fits, type Item, type Slot, type Stack, type Weapon, type Worn } from '#lib/sheet.ts';

	export type Opened = { kind: 'weapon' | 'apparel' | 'module'; at: number; id: number };
	let { play, opened, close }: { play: Play; opened: Opened; close: () => void } = $props();

	const s = $derived(play.sheet!);
	const weapon = $derived<Weapon | undefined>(opened.kind === 'weapon' ? s.weapons.find((w) => w.at === opened.at && w.id === opened.id) : undefined);
	const worn = $derived<Worn | undefined>(
		opened.kind === 'weapon' ? undefined : (opened.kind === 'module' ? s.modules : s.apparel).find((w) => w.at === opened.at && w.id === opened.id)
	);
	const thing = $derived(weapon ?? worn);
	// a weapon or a piece of apparel
	const kind = $derived(opened.kind === 'weapon' ? 'weapon' : 'apparel');
	const where = $derived({ kind, at: opened.at, id: opened.id } as const);
	const LIMBS = ['Head', 'Torso', 'Left Arm', 'Right Arm', 'Left Leg', 'Right Leg'];
	const pieces = $derived(s.apparel.filter((a) => a.on_frame === opened.at));
	const free = $derived(s.apparel.filter((a) => a.power && a.on_frame === null));

	$effect(() => {
		// gone: thrown away, or changed somewhere else
		if (!thing) close();
	});

	let sure = $state(false);
	let find = $state('');
	let roll = $state<{ n: number; of: number; what: Item } | null>(null);
	function rolls(list: Item[]) {
		const n = crypto.getRandomValues(new Uint32Array(1))[0] % list.length;
		roll = { n: n + 1, of: list.length, what: list[n] };
	}
	const set = (legendary: number | null) => {
		play.do({ do: 'legendary', ...where, legendary });
		roll = null;
	};
	const found = (list: Item[]) => {
		const f = find.trim().toLowerCase();
		return list.filter((l) => !f || l.name.toLowerCase().includes(f) || l.text.toLowerCase().includes(f));
	};
</script>

{#snippet on(m: Stack)}
	<li class="line">
		<span class="grow"><b>{m.name}</b> <span class="dim">{m.text}</span></span>
		<button disabled={play.unsent} aria-label="take off {m.name}" onclick={() => play.do({ do: 'detach', ...where, mod_id: m.id })}>take off</button>
	</li>
{/snippet}

{#snippet mods(slots: Slot[], stray: Stack[])}
	{#each slots as slot (slot.id)}
		<h2>{slot.name}</h2>
		{#if slot.closed}<p class="dim">closed: needs {slot.needs.join(' or ')} on first</p>{/if}
		<ul>
			{#if slot.on}{@render on(slot.on)}{/if}
			{#each slot.carried as m, i (i)}
				<li class="line">
					<span class="grow">{m.name}{m.have > 1 ? ` x${m.have}` : ''} <span class="dim">{m.text}</span></span>
					<button
						disabled={slot.closed || play.unsent}
						aria-label="{slot.on ? 'swap in' : 'put on'} {m.name}"
						onclick={() => play.do({ do: 'attach', ...where, mod_id: m.id, for_id: m.for_id })}>{slot.on ? 'swap in' : 'put on'}</button
					>
				</li>
			{/each}
		</ul>
		<details><summary class="dim">mods for this slot</summary><ModList {play} {kind} item={opened.id} slot={slot.id} /></details>
	{/each}
	{#if stray.length}
		<h2>other mods on it</h2>
		<ul>{#each stray as m, i (i)}{@render on(m)}{/each}</ul>
	{/if}
{/snippet}

{#if thing}
	<Dialog title={thing.name} {play} {close}>
		{#if weapon}
			<p>
				{weapon.skill}, target number {weapon.target}: <b>{weapon.damage}</b>
				{weapon.kind}, {weapon.range}{weapon.effects ? `, ${weapon.effects}` : ''}
				<span class="dim">{weapon.qualities}</span>
			</p>
			{#each weapon.why as line (line)}<p class="dim">{line}</p>{/each}
		{:else if worn && opened.kind === 'apparel' && !worn.frame}
			<p>{worn.resists || 'no damage resistance'} <span class="dim">{worn.covers.join(', ')}</span></p>
			{#if worn.max > 0}
				<Count
					label="health"
					value={play.now(worn.health, { do: 'piece', at: worn.at, id: worn.id, by: 0 })}
					max={worn.max}
					change={(by) => play.do({ do: 'piece', at: worn.at, id: worn.id, by })}
				/>
			{/if}
		{/if}

		<p><Page kind={{ weapon: 'weapons', apparel: 'apparel', module: 'robot_modules' }[opened.kind]} id={opened.id} /></p>

		{#if worn?.frame}
			<div class="row">
				<button class={{ main: !worn.on }} disabled={play.unsent} onclick={() => play.do({ do: 'wear', at: worn.at, id: worn.id, on: !worn.on })}>{worn.on ? 'get out' : 'get in'}</button>
				<button disabled={play.unsent || !pieces.some((p) => p.health < p.max)} onclick={() => play.do({ do: 'repair_frame', at: worn.at, id: worn.id })}>repair all</button>
			</div>
			<p class="dim">While in power armor, its pieces count instead of the apparel you wear.</p>
			{#if !pieces.length && !free.length}<p>You have no pieces for it: they're under "add things", apparel, power armor.</p>{/if}
			{#each LIMBS as limb (limb)}
				<h2>{limb}</h2>
				<ul class="steps">
					{#each pieces.filter((p) => p.covers.includes(limb)) as p (p.at)}
						<li class="line wrap">
							<span class="grow"><b>{p.name}</b> <span class={p.health === 0 && p.max > 0 ? 'bad' : 'dim'}>{p.health === 0 && p.max > 0 ? 'broken, ' : ''}{p.resists}</span></span>
							<Count
								label="{p.name}: health"
								show={false}
								value={play.now(p.health, { do: 'piece', at: p.at, id: p.id, by: 0 })}
								max={p.max}
								change={(by) => play.do({ do: 'piece', at: p.at, id: p.id, by })}
							/>
							<button disabled={play.unsent} aria-label="take off {p.name}" onclick={() => play.do({ do: 'off_frame', at: p.at, id: p.id })}>take off</button>
						</li>
					{:else}
						<li class="dim">nothing</li>
					{/each}
					{#each free.filter((p) => p.covers.includes(limb)) as p (p.at)}
						<li class="line">
							<span class="grow">{p.name} <span class="dim">{p.resists}{p.max ? `, health ${p.health}/${p.max}` : ''}</span></span>
							<button disabled={play.unsent} aria-label="put on {p.name}" onclick={() => play.do({ do: 'on_frame', at: p.at, id: p.id, frame: worn.at })}>put on</button>
						</li>
					{/each}
				</ul>
			{/each}
		{/if}

		{@render mods(thing.slots ?? [], thing.stray ?? [])}

		{#if opened.kind !== 'module' && !worn?.frame}
			<h2>legendary effect</h2>
			{#if thing.legendary}
				<div class="line">
					<span class="grow"><b>{thing.legendary.name}</b> <span class="dim">{thing.legendary.text}</span>{#if thing.legendary.of} <Page kind={thing.legendary.of[0]} id={thing.legendary.of[1]} />{/if}</span>
					<button disabled={play.unsent} onclick={() => set(null)}>remove</button>
				</div>
			{:else}
				<p class="dim">none</p>
			{/if}
			<details>
				<summary class="dim">choose or roll one</summary>
				{#await fits(kind, opened.id, play.id)}
					<p class="dim">loading...</p>
				{:then f}
					<div class="row">
						<button disabled={!f.legendary.length} onclick={() => rolls(f.legendary)}>roll (1 in {f.legendary.length})</button>
						{#if roll}
							<span>rolled {roll.n} of {roll.of}: <b>{roll.what.name}</b> <span class="dim">{roll.what.text}</span></span>
							<button class="main" onclick={() => set(roll!.what.id)}>set</button>
						{/if}
					</div>
					<label>search <input type="search" autocomplete="off" bind:value={find} /></label>
					<ul>
						{#each found(f.legendary) as l (l.id)}
							<li class="line">
								<span class="grow">{l.name} <span class="dim">{l.text}</span></span>
								<button disabled={play.unsent} aria-label="set {l.name}" onclick={() => set(l.id)}>set</button>
							</li>
						{/each}
					</ul>
				{:catch e}
					<p class="bad">{words(e)}</p>
				{/await}
			</details>
		{/if}

		<h2>duplicate</h2>
		<p>
			<button disabled={play.unsent} onclick={() => play.do({ do: 'copy', kind: opened.kind, at: opened.at, id: opened.id })}>one more just like it</button>
			{#if thing.slots.some((x) => x.on) || thing.legendary}<span class="dim">with its mods and legendary effect</span>{/if}
		</p>

		<h2>remove</h2>
		{#if sure}
			<p>
				Remove {thing.name}?{thing.slots.some((x) => x.on) || thing.stray.length ? ' Its mods stay in the inventory.' : ''}{pieces.length && worn?.frame ? ' The pieces on it stay too.' : ''}
			</p>
			<div class="row">
				<button disabled={play.unsent} onclick={() => play.do({ do: 'remove', kind: opened.kind, at: opened.at, id: opened.id })}>yes, remove it</button>
				<button onclick={() => (sure = false)}>keep it</button>
			</div>
		{:else}
			<button onclick={() => (sure = true)}>remove from the inventory</button>
		{/if}
	</Dialog>
{/if}

<style>
	.wrap { flex-wrap: wrap; }
	.wrap .grow { flex-basis: 12rem; }
	.steps { --number: 3.6rem; }
</style>
