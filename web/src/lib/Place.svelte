<script lang="ts">
	// a GM chooses whose a character is, and which party it's in
	import { onMount } from 'svelte';
	import { api, words, type Character, type Named } from '#lib/api.ts';

	let { character, done }: { character: Character; done: (changed: boolean) => void } = $props();
	let dialog = $state<HTMLDialogElement>();
	let players = $state<Named[]>([]);
	let parties = $state<Named[]>([]);
	// svelte-ignore state_referenced_locally
	let player = $state(character.player.id);
	// svelte-ignore state_referenced_locally
	let party = $state(character.party.id);
	let outside = $state<string[]>([]);
	let error = $state('');
	let busy = $state(true);
	let changed = false;

	const path = $derived(`/api/gm/characters/${character.id}`);

	async function look() {
		const to = party;
		outside = [];
		try {
			const found = await api<string[]>('GET', `${path}/outside/${to}`);
			if (to === party) outside = found;
		} catch (e) {
			error = words(e);
		}
	}
	onMount(async () => {
		dialog?.showModal();
		try {
			[players, parties] = await Promise.all([api<Named[]>('GET', '/api/gm/players'), api<Named[]>('GET', '/api/parties')]);
			busy = false;
			await look();
		} catch (e) {
			error = words(e);
		}
	});
	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		error = '';
		try {
			await api('PUT', `${path}/place`, { player_id: player, party_id: party });
			changed = true;
			dialog?.close();
		} catch (e) {
			error = words(e);
		}
		busy = false;
	}
</script>

<dialog bind:this={dialog} aria-label="player and party" onclose={() => done(changed)}>
	<form onsubmit={save}>
		<p>Who plays {character.name || 'this character'}, and in which party?</p>
		{#if players.length}
			<label>
				player
				<select bind:value={player}>{#each players as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
			</label>
			<label>
				party
				<select bind:value={party} onchange={look}>{#each parties as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
			</label>
		{:else if !error}
			<p class="dim">loading...</p>
		{/if}
		{#if outside.length}
			<p class="bad">From sourcebooks this party doesn't use: {outside.join(', ')}. They keep it.</p>
		{/if}
		{#if error}<p class="bad" role="alert">{error}</p>{/if}
		<div class="row"><button class="main" disabled={busy}>save</button><button type="button" onclick={() => dialog?.close()}>cancel</button></div>
	</form>
</dialog>

<style>
	dialog { width: min(28rem, 100vw); max-width: 100vw; padding: 1rem; }
	p { overflow-wrap: anywhere; }
</style>
