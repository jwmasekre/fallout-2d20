<script lang="ts">
	// where something is in the books: opens the GM's PDF there in a new tab, for
	// those who may
	import { pages } from '#lib/pages.svelte.ts';

	let { kind, id }: { kind: string; id: number } = $props();
	pages.load();
	const at = $derived(pages.now?.pages[kind]?.[id]);
	const title = $derived(at ? (pages.now?.titles[at[0]] ?? '') : '');
</script>

{#if at}
	{#if pages.now?.open.includes(at[0])}
		<a class="page" target="fallout_book" href="/book#{at[0]}/{at[1]}">{title} p.&nbsp;{at[1]}</a>
	{:else}
		<span class="page dim">{title} p.&nbsp;{at[1]}</span>
	{/if}
{/if}

<style>
	.page { font-size: 0.9rem; }
	/* easier to hit */
	a.page { padding: 0.4rem 0.3rem; margin: 0 -0.3rem; }
</style>
