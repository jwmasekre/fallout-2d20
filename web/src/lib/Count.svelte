<script lang="ts">
	// [-] 7 / 12 [+], where the number asks for an amount
	let {
		label,
		value,
		max,
		min = 0,
		change,
		show = true,
		tight = false
	}: { label: string; value: number; max?: number; min?: number; change: (by: number) => void; show?: boolean; tight?: boolean } = $props();

	let dialog = $state<HTMLDialogElement>();
	let amount = $state('');
	const shown = $derived(Math.max(min, max === undefined ? value : Math.min(value, Math.max(max, min))));
	const n = $derived(/^\d{1,6}$/.test(amount.trim()) ? Number(amount) : 0);

	function done(sign: number) {
		change(sign * n);
		dialog?.close();
	}
</script>

<div class="count" role="group" aria-label={label}>
	{#if show && !tight}<span class="dim label">{label}</span>{/if}
	<button aria-label="{label}: one less" disabled={shown <= min} onclick={() => change(-1)}>-</button>
	<button
		class="number"
		aria-label="{label}: {shown}{max === undefined ? '' : ` of ${max}`}, change by an amount"
		onclick={() => {
			amount = '';
			dialog?.showModal();
		}}>{#if tight}<span class="dim over">{label}</span>{/if}<span>{shown}{#if max !== undefined}<span class="dim">/{max}</span>{/if}</span></button
	>
	<button aria-label="{label}: one more" disabled={max !== undefined && shown >= max} onclick={() => change(1)}>+</button>
</div>

<dialog bind:this={dialog} aria-label={label}>
	<form method="dialog" onsubmit={(e) => e.preventDefault()}>
		<label>{label}: {shown}, by how much? <input inputmode="numeric" autocomplete="off" bind:value={amount} /></label>
		<div class="row">
			<button type="button" disabled={!n} onclick={() => done(-1)}>remove</button>
			<button type="button" disabled={!n} onclick={() => done(1)}>add</button>
			<button type="button" class="push" onclick={() => dialog?.close()}>cancel</button>
		</div>
	</form>
</dialog>

<style>
	.count { display: inline-flex; align-items: center; gap: 0.25rem; }
	.label { margin-right: 0.3rem; }
	.count button { padding: 0; min-width: 2.75rem; }
	/* lists set --number, so that their buttons line up */
	.count .number { min-width: var(--number, 2.75rem); }
	.over { font-size: 0.8rem; }
	.count button { touch-action: manipulation; }
	.number { display: inline-flex; flex-direction: column; justify-content: center; align-items: center; line-height: 1.2; border-color: transparent; background: none; padding: 0 0.3rem; }
</style>
