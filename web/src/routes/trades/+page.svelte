<script lang="ts">
	import { onMount } from 'svelte';
	import { api, words } from '#lib/api.ts';
	import { paid, type Request } from '#lib/shop.ts';

	let list = $state<Request[] | null>(null);
	let error = $state('');
	let busy = $state(false);
	/** The GM's price and words, by request. */
	let prices = $state<Record<number, string>>({});
	let messages = $state<Record<number, string>>({});

	async function look() {
		try {
			list = await api<Request[]>('GET', '/api/gm/trades');
		} catch (e) {
			error = words(e);
		}
	}
	onMount(() => {
		look();
		const looking = setInterval(() => {
			if (!document.hidden && !busy) look();
		}, 5000);
		return () => clearInterval(looking);
	});

	/** Below 0 the store pays; null while it isn't a number. */
	function price(t: Request) {
		const own = prices[t.id]?.trim();
		if (own === undefined || own === '') return t.prices[0]?.caps ?? null;
		return /^-?\d{1,7}$/.test(own) ? Number(own) : null;
	}
	function wrong(t: Request) {
		const caps = price(t);
		if (t.problem) return t.problem;
		if (caps === null) return "that isn't a number of caps";
		if (caps > t.character_caps) return `they only have ${t.character_caps} caps`;
		if (-caps > t.store_caps) return `the store only has ${t.store_caps} caps`;
		return '';
	}

	async function answer(t: Request, caps: number | null) {
		busy = true;
		error = '';
		try {
			await api('POST', `/api/gm/trades/${t.id}`, { caps, message: messages[t.id] ?? '' });
		} catch (e) {
			error = words(e);
		}
		busy = false;
		await look();
	}
</script>

<svelte:head><title>trades - fallout 2d20</title></svelte:head>

<h1>trades</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}

{#if list}
	{#each list as t (t.id)}
		<section class="card" aria-label="{t.character} at {t.store}">
			<p><b>{t.character}</b> <span class="dim">({t.player})</span> at {t.store}</p>
			{#if t.note}<p>"{t.note}"</p>{/if}
			{#if t.lines.length}
				<ul>
					{#each t.lines as l, i (i)}
						<li class="line">
							<span class="grow">{l.buying ? 'buys' : 'sells'} {l.count} {l.name}</span>
							<span class="dim">{l.buying ? `${l.each * l.count} caps` : `worth ${l.each * l.count}`}</span>
						</li>
					{/each}
				</ul>
			{:else}
				<p>{t.summary}</p>
			{/if}
			{#if !t.problem}
				<p class="dim">they have {t.character_caps} caps, the store has {t.store_caps}</p>
				<details>
					<summary>haggling</summary>
					{#each t.haggling as h (h)}<p>{h}</p>{/each}
				</details>
				<div class="row">
					{#each t.prices as p (p.name)}
						<button aria-pressed={price(t) === p.caps} class={{ main: price(t) === p.caps }} onclick={() => (prices[t.id] = String(p.caps))}>{p.name}: {p.caps}</button>
					{/each}
				</div>
				<label>caps they pay (below 0, the store pays) <input autocomplete="off" value={prices[t.id] ?? String(t.prices[0]?.caps ?? 0)} oninput={(e) => (prices[t.id] = e.currentTarget.value)} /></label>
			{/if}
			<label>a word to the player <input maxlength="300" autocomplete="off" bind:value={() => messages[t.id] ?? '', (v) => (messages[t.id] = v)} /></label>
			{#if wrong(t)}<p class="bad">{wrong(t)}</p>{:else}<p>{t.character} {paid(price(t)!)}</p>{/if}
			<div class="row">
				<button class="main" disabled={busy || !!wrong(t)} onclick={() => answer(t, price(t))}>make the trade</button>
				<button class="push" disabled={busy} onclick={() => answer(t, null)}>decline</button>
			</div>
		</section>
	{:else}
		<p class="dim">Nobody is waiting. What players ask for in a store shows up here, and in the desktop app.</p>
	{/each}
{:else if !error}
	<p class="dim">loading...</p>
{/if}
