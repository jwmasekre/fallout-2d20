<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import Count from '#lib/Count.svelte';
	import { api, ApiError, words } from '#lib/api.ts';
	import { kinds, youPay, type Inside, type Stores, type Sum, type Trade } from '#lib/shop.ts';

	const id = page.url.searchParams.get('id') ?? '';
	const path = `/api/characters/${encodeURIComponent(id)}`;
	const LOOK = 5000;

	let all = $state<Stores | null>(null);
	let inside = $state<Inside | null>(null);
	let side = $state<'buy' | 'sell'>('buy');
	let buy = $state<Record<string, number>>({});
	let sell = $state<Record<string, number>>({});
	let find = $state('');
	let note = $state('');
	let sum = $state<Sum | null>(null);
	let error = $state('');
	let told = $state('');
	let sending = $state(false);
	/** This trade's own name, until it's known to have arrived. */
	let once = '';
	let summing: ReturnType<typeof setTimeout> | undefined;

	const store = $derived(page.url.searchParams.get('store'));
	const trades = $derived(inside?.trades ?? all?.trades ?? []);
	const picked = (from: Record<string, number>) => Object.entries(from).filter(([, n]) => n > 0);
	const any = $derived(picked(buy).length + picked(sell).length > 0);
	const wanted = $derived(find.trim().toLowerCase());
	const goods = $derived.by(() => {
		const lines =
			side === 'buy'
				? (inside?.shop.lines ?? []).map((l) => ({ ...l, about: `${l.price} caps${l.quantity > 1 ? `, ${l.quantity} left` : ''}` }))
				: (inside?.mine ?? []).map((m) => ({ ...m, about: `worth ${m.value}${m.quantity > 1 ? `, ${m.quantity} held` : ''}` }));
		const found = lines.filter((l) => l.name.toLowerCase().includes(wanted));
		return kinds.map(([kind, label]) => ({ label, lines: found.filter((l) => l.kind === kind) })).filter((g) => g.lines.length);
	});

	/** No more than there is now. */
	function fit(from: Record<string, number>, there: { key: string; quantity: number }[]) {
		for (const [key, n] of Object.entries(from)) {
			const most = there.find((t) => t.key === key)?.quantity ?? 0;
			if (n > most) from[key] = most;
		}
	}

	async function look() {
		const now = store;
		try {
			if (now) {
				const seen = await api<Inside>('GET', `${path}/stores/${encodeURIComponent(now)}`);
				if (now !== store || sending) return;
				const changed = JSON.stringify([seen.shop, seen.mine, seen.caps]) !== JSON.stringify([inside?.shop, inside?.mine, inside?.caps]);
				inside = seen;
				fit(buy, seen.shop.lines);
				fit(sell, seen.mine);
				if (changed) price();
			} else {
				const seen = await api<Stores>('GET', `${path}/stores`);
				if (now === store) all = seen;
			}
			if (error === lost) error = '';
		} catch (e) {
			if (now !== store) return;
			if (e instanceof ApiError && e.status === 404) inside = null;
			error = lost = words(e);
		}
	}
	/** What the last look said was wrong, which the next one can take back. */
	let lost = '';

	$effect(() => {
		// another store, or the list again
		void store;
		inside = null;
		buy = {};
		sell = {};
		sum = null;
		error = find = note = once = '';
		side = 'buy';
		look();
	});
	onMount(() => {
		const looking = setInterval(() => {
			if (!document.hidden) look();
		}, LOOK);
		return () => {
			clearInterval(looking);
			clearTimeout(summing);
		};
	});

	const asked = () => ({ buy: picked($state.snapshot(buy)), sell: picked($state.snapshot(sell)) });

	function pick(key: string, by: number) {
		const [from, most] = side === 'buy' ? [buy, inside?.shop.lines.find((l) => l.key === key)?.quantity] : [sell, inside?.mine.find((m) => m.key === key)?.quantity];
		from[key] = Math.min(Math.max((from[key] ?? 0) + by, 0), most ?? 0);
		told = '';
		once = '';
		price();
	}

	/** The server adds it up, a moment after the last tap. */
	function price() {
		clearTimeout(summing);
		sum = null;
		if (!any) return;
		summing = setTimeout(async () => {
			const what = asked();
			try {
				const now = await api<Sum>('POST', `${path}/stores/${encodeURIComponent(store!)}`, what);
				if (JSON.stringify(what) === JSON.stringify(asked())) sum = now;
			} catch (e) {
				error = words(e);
			}
		}, 250);
	}

	async function send() {
		if (!sum || sending) return;
		sending = true;
		error = '';
		once ||= Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join('');
		try {
			const done = await api<Sum>('POST', `${path}/stores/${encodeURIComponent(store!)}`, { ...asked(), note, once, caps: sum.caps });
			if (done.trade?.state === 'approved') told = `bought: ${done.trade.summary.replace(/^buy /, '')}`;
			else told = 'your GM has been asked';
			buy = {};
			sell = {};
			sum = null;
			note = once = '';
		} catch (e) {
			// (a lost answer: the same name again is the same trade)
			if (!(e instanceof ApiError && (e.status === 0 || e.status >= 500))) once = '';
			error = words(e);
		}
		sending = false;
		await look();
		if (any && !sum) price();
	}

	async function takeBack(t: Trade) {
		error = '';
		try {
			await api('DELETE', `${path}/trades/${t.id}`);
			told = '';
		} catch (e) {
			error = words(e);
		}
		await look();
	}
</script>

<svelte:head><title>{inside?.shop.name ?? 'stores'} - fallout 2d20</title></svelte:head>

{#snippet asking(list: Trade[])}
	{#each list as t (t.id)}
		<div class="card">
			<p>{t.store}: {t.summary}</p>
			{#if t.state === 'pending'}
				<div class="row"><span class="dim">waiting for the GM</span> <button class="push" onclick={() => takeBack(t)}>take it back</button></div>
			{:else if t.state === 'approved'}
				<p class="dim">done: {youPay(t.caps).replace('pay ', 'paid ').replace('get ', 'got ')}</p>
			{:else}
				<p class="bad">the GM said no</p>
			{/if}
			{#if t.message}<p>"{t.message}"</p>{/if}
		</div>
	{/each}
{/snippet}

<div class="row">
	{#if store}<a class="button" href="/stores?id={encodeURIComponent(id)}">&lt; stores</a>{/if}
	<h1>{inside?.shop.name ?? 'stores'}</h1>
	<a class="button push" href="/sheet?id={encodeURIComponent(id)}">sheet</a>
</div>
<div aria-live="polite">
	{#if error}<p class="bad">{error}</p>{/if}
	{#if told}<p class="card">{told}</p>{/if}
</div>

{#if store && inside}
	<p class="dim">{inside.shop.about}{inside.shop.keeper ? `, run by ${inside.shop.keeper}` : ''}</p>
	<p>{inside.name} has <b>{inside.caps}</b> caps <span class="dim">· the store has {inside.shop.caps}</span></p>
	<p class="dim">
		{inside.shop.free ? 'buying goes through at once; selling waits for the GM' : 'the GM plays it out and has the last word on the price'}
	</p>
	{@render asking(inside.trades.filter((t) => t.state === 'pending'))}

	<div class="tabs" role="tablist">
		<button role="tab" aria-selected={side === 'buy'} class={{ main: side === 'buy' }} onclick={() => (side = 'buy')}>buy</button>
		<button role="tab" aria-selected={side === 'sell'} class={{ main: side === 'sell' }} onclick={() => (side = 'sell')}>sell</button>
	</div>
	<label>find <input type="search" autocomplete="off" bind:value={find} /></label>
	{#if side === 'sell'}
		<p class="dim">A store pays a quarter of what things are worth. Worn, installed, damaged and legendary things aren't listed.</p>
	{/if}
	{#each goods as g (g.label)}
		<h2>{g.label}</h2>
		<ul class="steps">
			{#each g.lines as l (l.key)}
				<li class="line">
					<span class="grow">{l.name}<br /><span class="dim">{l.about}</span></span>
					<Count label={l.name} show={false} value={(side === 'buy' ? buy : sell)[l.key] ?? 0} max={l.quantity} change={(n) => pick(l.key, n)} />
				</li>
			{/each}
		</ul>
	{:else}
		<p class="dim">{wanted ? 'nothing by that name' : side === 'buy' ? 'sold out' : 'nothing to sell'}</p>
	{/each}

	{#if any}
		<section class="basket" aria-label="the trade">
			{#if sum}
				<p>
					{#if sum.buying}buying for {sum.buying}{/if}{sum.buying && sum.selling ? ', ' : ''}{#if sum.selling}selling for {sum.selling}{/if}
				</p>
				<p><b>{youPay(sum.caps)}</b>{sum.free ? '' : ' before haggling'}</p>
				{#if sum.problem}<p class="bad">{sum.problem}</p>{/if}
			{:else}
				<p class="dim">adding it up...</p>
			{/if}
			{#if !(inside.shop.free && !picked(sell).length)}
				<input aria-label="a word to the GM" placeholder="a word to the GM" maxlength="300" autocomplete="off" bind:value={note} />
			{/if}
			{#if trades.some((t) => t.state === 'pending' && t.store === inside?.shop.name)}
				<p class="dim">asking again replaces what's waiting here</p>
			{/if}
			<div class="row">
				<button class="main" disabled={!sum || !!sum.problem || sending} onclick={send}>
					{inside.shop.free && !picked(sell).length ? 'buy' : 'ask to trade'}
				</button>
				<button
					class="push"
					onclick={() => {
						buy = {};
						sell = {};
						price();
					}}>empty it</button
				>
			</div>
		</section>
	{/if}
{:else if !store && all}
	<p class="dim">{all.name}</p>
	<ul>
		{#each all.stores as s (s.id)}
			<li class="card row">
				<div>
					<div>{s.name}</div>
					<div class="dim">{s.about}{s.keeper ? `, run by ${s.keeper}` : ''}</div>
				</div>
				<a class="button main push" href="/stores?id={encodeURIComponent(id)}&store={encodeURIComponent(s.id)}">visit</a>
			</li>
		{:else}
			<p class="dim">No store is open to you now. Your GM opens them.</p>
		{/each}
	</ul>
	{#if trades.length}
		<h2>trades</h2>
		{@render asking(trades)}
	{/if}
{:else if !error}
	<p class="dim">loading...</p>
{/if}

<style>
	.tabs { display: flex; gap: 0.4rem; margin: 0.8rem 0; }
	.tabs button { flex: 1; }
	.basket { position: sticky; bottom: 0; background: var(--panel); border: 1px solid var(--line); border-radius: 3px; padding: 0.6rem 0.8rem; margin-top: 1rem; }
	.basket p { margin: 0 0 0.3rem; }
	.basket input { margin-bottom: 0.5rem; }
	.steps { --number: 3.4rem; }
</style>
