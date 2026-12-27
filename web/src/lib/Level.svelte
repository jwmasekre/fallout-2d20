<script lang="ts">
	// a level up or down: a skill, the perks, and what it comes to. The server
	// says what there is to choose (crates/db/src/level.rs)
	import { untrack } from 'svelte';
	import Dialog from '#lib/Dialog.svelte';
	import Perks from '#lib/Perks.svelte';
	import { api, words } from '#lib/api.ts';
	import type { Play } from '#lib/play.svelte.ts';
	import type { LevelChange, Levelling, Pick } from '#lib/sheet.ts';

	let { play, up, close }: { play: Play; up: boolean; close: () => void } = $props();
	const s = $derived(play.sheet!);
	let skill = $state<string | null>(null);
	let picks = $state<LevelChange['picks']>([]);
	let now = $state.raw<Levelling | null>(null);
	let error = $state('');
	let asking = $state(false);
	let asked = 0;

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
	function take(pick: Pick) {
		picks.push(pick);
		ask();
	}
	function undo() {
		picks.pop();
		ask();
	}
	function choose(key: string | null) {
		skill = key;
		ask();
	}
	const flag = (id: number, on: boolean) => play.do({ do: 'flag', id, on });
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
			{#key picks.length}<Perks cards={now.perks} {up} busy={asking} {take} {flag} />{/key}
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
	.pick:hover:enabled .dim { color: inherit; }
</style>
