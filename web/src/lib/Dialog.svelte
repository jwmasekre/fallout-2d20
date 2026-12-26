<script lang="ts">
	// a window over the sheet, with its messages: those behind it can't be seen
	import { onMount, type Snippet } from 'svelte';
	import type { Play } from '#lib/play.svelte.ts';

	let { title, play, close, children }: { title: string; play: Play; close: () => void; children: Snippet } = $props();
	let dialog = $state<HTMLDialogElement>();
	onMount(() => dialog?.showModal());
</script>

<dialog bind:this={dialog} aria-label={title} onclose={close}>
	<header>
		<b>{title}</b>
		<button class="push" onclick={() => dialog?.close()}>close</button>
	</header>
	<div aria-live="polite">
		{#if play.waiting}<p class="bad">can't reach the server{play.unsent ? ': your changes are sent when it answers' : ''}</p>{/if}
		{#if play.error}<p class="bad">{play.error}</p>{/if}
	</div>
	{@render children()}
</dialog>

<style>
	dialog { width: min(40rem, 100vw); max-width: 100vw; height: min(50rem, 92dvh); max-height: 92dvh; padding: 0 1rem 1rem; overscroll-behavior: contain; }
	header { position: sticky; top: 0; z-index: 1; display: flex; align-items: center; gap: 0.6rem; background: var(--panel); border-bottom: 1px solid var(--line); padding: 0.6rem 0; margin-bottom: 0.6rem; }
	dialog :global(h2) { margin: 0.9rem 0 0.2rem; }
	header b { overflow-wrap: anywhere; }
</style>
