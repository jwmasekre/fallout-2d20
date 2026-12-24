<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { api, when, words, type Version } from '#lib/api.ts';

	const id = page.url.searchParams.get('id') ?? '';
	const path = `/api/characters/${encodeURIComponent(id)}/revisions`;
	let versions = $state<Version[] | null>(null);
	let error = $state('');
	let done = $state('');

	async function load() {
		try {
			versions = await api<Version[]>('GET', path);
		} catch (e) {
			error = words(e);
		}
	}
	onMount(load);

	async function restore(v: Version) {
		if (!confirm(`Go back to how it was on ${when(v.created)}? You can undo this here too.`)) return;
		error = done = '';
		try {
			await api('POST', `${path}/${v.id}/restore`);
			done = `back to ${when(v.created)}`;
			await load();
		} catch (e) {
			error = words(e);
		}
	}
</script>

<h1>history{#if versions?.length}: {versions[0].name || '(no name)'}{/if}</h1>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if done}<p role="status">{done}</p>{/if}
{#if versions}
	<ul>
		{#each versions as v, i (v.id)}
			<li class="card row">
				<div>{when(v.created)} <span class="dim">level {v.level}, saved by {v.author}</span></div>
				{#if i === 0}<span class="push dim">now</span>{:else}<button class="push" onclick={() => restore(v)}>go back to this</button>{/if}
			</li>
		{:else}
			<p class="dim">it hasn't changed since the server got it</p>
		{/each}
	</ul>
{/if}
<p><a href="/">back to the characters</a></p>
