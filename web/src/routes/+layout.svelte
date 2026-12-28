<script lang="ts">
	import '../app.css';
	import { onMount, type Snippet } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { api, words } from '#lib/api.ts';
	import { refresh, session } from '#lib/me.svelte.ts';

	let { children }: { children: Snippet } = $props();
	let error = $state('');
	const open = ['/signin', '/invite'];
	const user = $derived(session.me?.user);
	const allowed = $derived(open.includes(page.url.pathname) || !!user);

	async function load() {
		error = '';
		try {
			await refresh();
		} catch (e) {
			error = words(e);
		}
	}
	onMount(load);

	$effect(() => {
		if (session.me && !allowed) goto('/signin', { replaceState: true });
	});

	async function signOut() {
		try {
			await api('POST', '/api/logout');
			// what the app kept in this browser goes too
			for (const key of Object.keys(localStorage)) if (key.startsWith('fallout.')) localStorage.removeItem(key);
			await refresh();
		} catch (e) {
			error = words(e);
		}
	}
</script>

<svelte:head><title>fallout 2d20</title></svelte:head>

{#if page.url.pathname === '/book' && session.me && allowed}
	<!-- the whole window, or a frame beside the app -->
	{@render children()}
{:else}
<header>
	<nav class="row">
		<a class="name" href="/">FALLOUT 2d20</a>
		{#if user}
			<a href="/">characters</a>
			{#if user.gm}<a href="/party">party</a> <a href="/fights">fights</a> <a href="/places">places</a> <a href="/rolls">rolls</a> <a href="/trades">trades</a> <a href="/players">players</a> <a href="/accounts">accounts</a>{/if}
			{#if user.books}<a href="/books">books</a>{/if}
			<a class="push" href="/account">{user.name}</a>
			<button onclick={signOut}>sign out</button>
		{/if}
	</nav>
</header>

<main>
	{#if error}
		<p class="bad" role="alert">{error}</p>
		<button onclick={load}>try again</button>
	{/if}
	{#if session.me && allowed}
		{@render children()}
	{:else if !error}
		<p class="dim">loading...</p>
	{/if}
</main>

<footer class="dim">
	{#if session.me}
		version {session.me.version} · <a href={session.me.source}>source code</a> (AGPL-3.0)
	{/if}
</footer>
{/if}

<style>
	header, main, footer { max-width: 60rem; margin: 0 auto; padding: 0.8rem 1rem; }
	header { border-bottom: 1px solid var(--line); }
	nav { gap: 0.6rem 1.2rem; }
	.name { text-decoration: none; }
	main { padding-top: 1.5rem; min-height: 70vh; }
	footer { font-size: 0.85rem; }
</style>
