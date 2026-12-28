<script lang="ts">
	// what was found, to hand out
	import type { Find, FindAct, Taker, Thing } from '#lib/rolls.svelte.ts';

	let { finds, takers, busy, act }: { finds: Find[]; takers: Taker[]; busy: boolean; act: (a: FindAct) => void } = $props();
	let to = $state('');
	let clearing = $state(false);
	const who = $derived(takers.find((t) => t.id === to) ?? takers[0]);
	const some = $derived(finds.some((f) => f.items.some((i) => i.can && !i.given)));

	function number(f: Find, item: number, i: Thing, input: HTMLInputElement) {
		const n = Math.trunc(input.valueAsNumber);
		if (n >= 1 && n <= 9999) {
			if (n !== i.quantity) act({ do: 'number', at: f.at, table: f.table, item, n });
		} else input.value = String(i.quantity);
	}
</script>

{#if finds.length}
	{#if who}
		<label>give things to <select value={who.id} onchange={(e) => (to = e.currentTarget.value)}>{#each takers as t (t.id)}<option value={t.id}>{t.name}</option>{/each}</select></label>
		{#each who.perks as p (p)}<p class="dim">{p}</p>{/each}
	{/if}
	<div class="row">
		{#if who}<button disabled={busy || !some} onclick={() => act({ do: 'give_all', who: who.id })}>give {who.name} all of it</button>{/if}
		{#if clearing}
			<button disabled={busy} onclick={() => { clearing = false; act({ do: 'clear' }); }}>yes, clear the list</button>
			<button onclick={() => (clearing = false)}>keep it</button>
		{:else}
			<button disabled={busy} onclick={() => (some ? (clearing = true) : act({ do: 'clear' }))}>clear the list</button>
		{/if}
	</div>
	{#each finds as f (f.at)}
		<div class="find">
			<div class="row">
				<span class="grow"><b>{f.name}</b>{#if f.roll}{' '}{f.roll}{/if}</span>
				{#if f.down || f.up}
					<button aria-label="one lower on {f.name}, for a Luck point" title="a Luck point" disabled={busy || !f.down} onclick={() => act({ do: 'move', at: f.at, table: f.table, by: -1 })}>-1</button>
					<button aria-label="one higher on {f.name}, for a Luck point" title="a Luck point" disabled={busy || !f.up} onclick={() => act({ do: 'move', at: f.at, table: f.table, by: 1 })}>+1</button>
				{/if}
				<button aria-label="take off: {f.name}" disabled={busy} onclick={() => act({ do: 'discard', at: f.at, table: f.table })}>x</button>
			</div>
			{#if f.then.length}<p class="dim">{f.then.join(' > ')}</p>{/if}
			{#each f.items as i, k (k)}
				<div class="line">
					{#if !i.given && i.can}<input class="many" type="number" inputmode="numeric" min="1" max="9999" aria-label="how many {i.name}" value={i.quantity} disabled={busy} onchange={(e) => number(f, k, i, e.currentTarget)} />{/if}
					<span class="grow">
						{i.name}{#if i.piece}: {i.piece}{/if}
						{#if i.remark}<span class="dim">{i.remark}</span>{/if}
						{#if i.given}<span class="dim">({i.given} has it)</span>{/if}
					</span>
					{#if who && i.can && !i.given}<button aria-label="give {who.name} {i.name}" disabled={busy} onclick={() => act({ do: 'give', at: f.at, table: f.table, item: k, who: who.id })}>give</button>{/if}
				</div>
			{:else}
				<p class="dim">nothing</p>
			{/each}
		</div>
	{/each}
{:else}
	<p class="dim">nothing yet</p>
{/if}

<style>
	.find { margin: 0.8rem 0; }
	.many { width: 5.5rem; }
	p { margin: 0.2rem 0; }
</style>
