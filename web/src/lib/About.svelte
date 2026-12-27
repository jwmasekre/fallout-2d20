<script lang="ts">
	// what a settlement or a faction is called, and what's written about it
	type Act = { do: 'name'; name: string } | { do: 'visible'; on: boolean } | { do: 'about' | 'notes'; was: string; text: string };
	let { of, play }: { of: { name: string; visible: boolean; about: string; notes: string }; play: { do: (a: Act) => void } } = $props();
	function write(what: 'about' | 'notes', text: string) {
		if (text !== of[what]) play.do({ do: what, was: of[what], text });
	}
</script>

<label class="row"><input type="checkbox" checked={of.visible} onchange={(e) => play.do({ do: 'visible', on: e.currentTarget.checked })} /> players see it</label>
<label>name <input maxlength="100" autocomplete="off" value={of.name} onchange={(e) => play.do({ do: 'name', name: e.currentTarget.value })} /></label>
<label>for the players <textarea rows="3" value={of.about} onchange={(e) => write('about', e.currentTarget.value)}></textarea></label>
<label>notes, for you only <textarea rows="3" value={of.notes} onchange={(e) => write('notes', e.currentTarget.value)}></textarea></label>
