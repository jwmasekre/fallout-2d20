<script lang="ts">
	// the GM's sourcebook PDFs, to read; and for the GM, how their pages are
	// numbered
	import { onMount } from 'svelte';
	import { api, words, type Books } from '#lib/api.ts';
	import { session } from '#lib/me.svelte.ts';

	let all = $state<Books | null>(null);
	let error = $state('');
	const gm = $derived(!!session.me?.user?.gm);

	async function load() {
		try {
			all = await api<Books>('GET', '/api/books');
		} catch (e) {
			error = words(e);
		}
	}
	onMount(load);
	async function offset(id: number, value: number) {
		error = '';
		if (!Number.isInteger(value)) return load();
		try {
			await api('PUT', `/api/gm/books/${id}`, { offset: value });
		} catch (e) {
			error = words(e);
		}
		await load();
	}
</script>

<h1>sourcebooks</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if all}
	{#if gm}
		<p class="dim">
			The PDFs in <span class="code">{all.folder}</span> on the server, told apart by their file names. You can open them, and the accounts with "sourcebook PDFs" ticked on the
			<a href="/accounts">accounts page</a>.
		</p>
	{/if}
	<ul>
		{#each all.books as b (b.id)}
			<li class="card row">
				<div>{b.title}{#if b.file}<div class="dim file">{b.file}</div>{/if}</div>
				<div class="row push">
					{#if gm}
						<label class="offset" title="the PDF's page number minus the one printed on the page">
							page offset <input type="number" min="-50" max="100" value={b.offset} onchange={(e) => offset(b.id, e.currentTarget.valueAsNumber)} />
						</label>
						<a class="button" target="fallout_book" href="/book#{b.id}/20">test p. 20</a>
					{/if}
					<a class="button main" target="fallout_book" href="/book#{b.id}">open</a>
				</div>
			</li>
		{:else}
			<p class="dim">{gm ? 'none found there' : 'your GM has no books here yet'}</p>
		{/each}
	</ul>
	{#if gm && all.books.length}<p class="dim">"test p. 20" should show the page with 20 printed on it. If it's another one, change the offset by the difference.</p>{/if}
{:else if !error}
	<p class="dim">loading...</p>
{/if}

<style>
	.offset { display: flex; align-items: center; gap: 0.5rem; margin: 0; }
	.offset input { width: 5rem; }
	.file { overflow-wrap: anywhere; font-size: 0.85rem; }
</style>
