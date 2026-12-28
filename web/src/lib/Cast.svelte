<script lang="ts">
	// somebody who turns up, and how many
	import type { Who } from '#lib/rolls.svelte.ts';

	let { w, busy, change }: { w: Who; busy: boolean; change: (c: { n?: number; pick?: number }) => void } = $props();
	function number(input: HTMLInputElement) {
		const n = Math.trunc(input.valueAsNumber);
		if (n >= 0 && n <= 60) {
			if (n !== w.n) change({ n });
		} else input.value = String(w.n);
	}
</script>

<input class="many" type="number" inputmode="numeric" min="0" max="60" aria-label="how many {w.name}" value={w.n} disabled={busy} onchange={(e) => number(e.currentTarget)} />
<span class="grow">
	{#if w.choices.length}
		<select aria-label="which of them" value={w.pick} disabled={busy} onchange={(e) => change({ pick: Number(e.currentTarget.value) })}>{#each w.choices as c, i (i)}<option value={i}>{c}</option>{/each}</select>
	{:else}
		{w.name} <span class="dim">{w.text}</span>
	{/if}
	{#if w.remark}<span class="dim">({w.remark})</span>{/if}
</span>

<style>
	.many { width: 5rem; }
</style>
