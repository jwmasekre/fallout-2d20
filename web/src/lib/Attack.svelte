<script lang="ts">
	// whose turn it is: what they attack with, rolled here or by hand
	import type { Fight, FightTable } from '#lib/fight.svelte.ts';

	let { play, fight }: { play: FightTable; fight: Fight } = $props();
	let who = $state('');
	let weapon = $state(-1);
	let target = $state('');
	let dice = $state(2);
	let more = $state(0);
	let extra = $state(0);
	let cd = $state(0);
	let ammo = $state(true);

	const turn = $derived(fight.turn);
	const actor = $derived(turn?.actors.find((a) => a.id === who) ?? turn?.actors[0]);
	const w = $derived(actor?.weapons[weapon]);
	const aim = $derived(w?.at.find((a) => a.id === target));
	const difficulty = $derived(w ? Math.max(0, (aim?.difficulty ?? w.difficulty) + more) : 0);
	const left = $derived(!w?.ammo || w.ammo[1] || !ammo);
	const shots = $derived(Math.min(extra, w?.most ?? 0));
	const AP = ['', '', '', '1 AP', '3 AP', '6 AP'];

	function pick(id: string, at: number) {
		who = id;
		weapon = at;
		again();
	}
	function again() {
		play.again();
		more = extra = cd = 0;
		dice = 2;
	}
	const by = () => ({ who: actor!.id, at: weapon, weapon: w!.name, target: aim ? target : null });
	const hit = () => play.do({ do: 'hit', ...by(), dice, more, critical: null, ammo });
	const hurt = () => play.do({ do: 'damage', ...by(), extra: shots, more: cd, ammo, paid: play.hit?.paid ?? 0 });
	const step = (n: number, d: number, low: number, high: number) => Math.min(high, Math.max(low, n + d));
</script>

{#snippet number(label: string, value: number, low: number, high: number, set: (n: number) => void, off = false)}
	<span class="number" role="group" aria-label={label}>
		<span class="dim">{label}</span>
		<button aria-label="{label}: less" disabled={off || value <= low} onclick={() => set(step(value, -1, low, high))}>-</button>
		<b>{value}</b>
		<button aria-label="{label}: more" disabled={off || value >= high} onclick={() => set(step(value, 1, low, high))}>+</button>
	</span>
{/snippet}

{#if turn}
	{#if turn.dying}
		<p class="bad">dying: {turn.dying}</p>
		<button onclick={() => play.do({ do: 'dead', id: turn.id, on: true })}>failed: dies</button>
	{/if}
	{#if turn.group}
		<p><b>a group of {turn.group[0]}</b>, one turn between them</p>
		{#each turn.group[1] as line, i (i)}<p class="dim">{line}</p>{/each}
	{/if}
	{#each turn.actors as a (a.id)}
		{#if a.weapons.length}
			{#if turn.actors.length > 1}<p class="dim">{a.name}</p>{/if}
			<div class="row">
				{#each a.weapons as x, i (i)}
					<button aria-pressed={actor?.id === a.id && weapon === i} class={{ main: actor?.id === a.id && weapon === i }} onclick={() => pick(a.id, i)}>{x.name}</button>
				{/each}
			</div>
		{/if}
	{/each}
	{#if w && actor}
		<p class="dim">{w.text}</p>
		{#if w.note}<p class="dim">{w.note}</p>{/if}
		<label>
			at
			<select bind:value={() => (aim ? target : ''), (v) => (target = v)}>
				<option value="">nobody picked</option>
				{#each w.at as a (a.id)}<option value={a.id}>{fight.who.find((x) => x.id === a.id)?.name} (difficulty {a.difficulty})</option>{/each}
			</select>
		</label>
		<p>
			{#if w.target === null}<span class="bad">no target number: the GM decides</span>{:else}<b>TN {w.target}</b>{/if},
			<b>difficulty {difficulty}</b>
			<span class="dim">{aim ? `(${aim.why}${more ? `, ${more > 0 ? '+' : ''}${more}` : ''})` : ''}, critical {w.critical > 1 ? `1-${w.critical}` : '1'}</span>
		</p>
		<div class="row">
			{@render number('difficulty', more, -5, 5, (n) => (more = n), play.hit !== null)}
			<label class="dice">
				<select aria-label="dice to hit with" bind:value={dice}>
					{#each [1, 2, 3, 4, 5] as n (n)}<option value={n}>{n}d20{AP[n] ? ` (${AP[n]})` : ''}</option>{/each}
				</select>
			</label>
			<button disabled={w.target === null || !left || play.hit !== null || play.hurt !== null || play.unsent} onclick={hit}>roll to hit</button>
		</div>
		{#if w.ammo}
			<label class="row"><input type="checkbox" bind:checked={ammo} /> use up ammo <span class={left ? 'dim' : 'bad'}>{w.ammo[0]}</span></label>
		{/if}
		{#if play.hit}<p aria-live="polite"><span class="faces">{play.hit.dice.join('  ')}</span> <b>{play.hit.text}</b></p>{/if}
		<div class="row">
			{#if w.most > 0}{@render number('extra shots', shots, 0, w.most, (n) => (extra = n), play.hurt !== null)}{/if}
			{@render number('more CD', cd, -10, 20, (n) => (cd = n), play.hurt !== null)}
			<button disabled={(!left && !play.hit) || play.hurt !== null || play.unsent} onclick={hurt}>roll damage: {Math.max(0, w.dice + shots * w.step + cd)} CD</button>
		</div>
		{#if play.hurt}
			<p aria-live="polite"><span class="faces">{play.hurt.dice.join('  ')}</span> <b>{play.hurt.text}</b></p>
			<p class="dim">{play.hurt.place ? `It's in the damage form below, for ${fight.who.find((x) => x.id === play.form.target)?.name}: look at it, then apply.` : 'Nobody picked: put it in the damage form by hand.'}</p>
		{/if}
		{#if play.hit || play.hurt}<button onclick={again}>new attack</button>{/if}
	{/if}
{/if}

<style>
	.number { display: inline-flex; align-items: center; gap: 0.4rem; }
	.number button { min-width: 2.75rem; padding: 0; touch-action: manipulation; }
	.number b { min-width: 1.6rem; text-align: center; }
	.dice { margin: 0; }
	.dice select { width: auto; }
	.faces { white-space: pre-wrap; border: 1px solid var(--line); padding: 0.1rem 0.4rem; }
	label.row { margin: 0.4rem 0; }
</style>
