<script lang="ts">
	// one sourcebook, at the page after the # ("#1/96", as printed in the book):
	// in its own tab, or in a frame beside the app
	import 'pdfjs-dist/legacy/web/pdf_viewer.css';
	import { onMount } from 'svelte';
	import workerSrc from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url';
	import rendererSrc from 'pdfjs-dist/legacy/build/pdf.renderer.min.mjs?url';
	import type { PDFDocumentLoadingTask } from 'pdfjs-dist';
	import type { EventBus, PDFLinkService, PDFViewer } from 'pdfjs-dist/web/pdf_viewer.mjs';
	import { api, words, type Books } from '#lib/api.ts';

	type Line = Books['books'][number];
	let container = $state<HTMLDivElement>();
	let books = $state<Line[]>([]);
	let id = $state(0);
	let page = $state(1);
	let pages = $state(0);
	let query = $state('');
	let found = $state('');
	let error = $state('');
	let loading = $state(true);
	const book = $derived(books.find((b) => b.id === id));
	const offset = $derived(book?.offset ?? 0);

	let lib: typeof import('pdfjs-dist');
	let bus: EventBus;
	let links: PDFLinkService;
	let viewer: PDFViewer;
	let task: PDFDocumentLoadingTask | null = null;
	const framed = typeof parent !== 'undefined' && parent !== window;

	/** The book and the PDF's page in the address. */
	function wanted() {
		const [b, p] = location.hash.slice(1).split('/').map(Number);
		const line = books.find((x) => x.id === b);
		return { id: b || 0, at: p && line ? p + line.offset : 1 };
	}
	const clamp = (n: number) => Math.min(Math.max(1, Math.round(n) || 1), pages || 1);
	function to(at: number) {
		if (pages) viewer.currentPageNumber = clamp(at);
	}

	async function open() {
		const want = wanted();
		error = '';
		if (want.id === id && pages) return to(want.at);
		id = want.id;
		pages = 0;
		found = '';
		if (!books.some((b) => b.id === id)) {
			loading = false;
			error = "that book isn't on this site, or not for your account: ask your GM";
			return;
		}
		loading = true;
		await task?.destroy();
		const from = `/pdfjs/${lib.version}/`;
		const mine = lib.getDocument({
			url: `/api/books/${id}`,
			// only the parts of the file that the pages on screen need
			disableAutoFetch: true,
			disableStream: true,
			rangeChunkSize: 256 * 1024,
			cMapUrl: `${from}cmaps/`,
			standardFontDataUrl: `${from}standard_fonts/`,
			wasmUrl: `${from}wasm/`,
			iccUrl: `${from}iccs/`
		});
		task = mine;
		try {
			const pdf = await mine.promise;
			if (task !== mine) return;
			pages = pdf.numPages;
			viewer.setDocument(pdf);
			links.setDocument(pdf);
		} catch (e) {
			if (task === mine) error = words(e);
		}
		if (task === mine) loading = false;
	}

	const zoom = (by: number) => {
		if (pages) viewer.currentScale = Math.min(5, Math.max(0.25, viewer.currentScale * by));
	};
	const fit = () => {
		if (pages) viewer.currentScaleValue = 'page-width';
	};
	function find(again: boolean, back = false) {
		found = '';
		bus.dispatch('find', { source: window, type: again ? 'again' : '', query, caseSensitive: false, entireWord: false, highlightAll: true, findPrevious: back });
	}

	onMount(() => {
		let over = false;
		let wide = 0;
		// a frame that's dragged wider: the page goes along
		const watch = new ResizeObserver(() => {
			const now = container?.clientWidth ?? 0;
			if (now && now !== wide && viewer?.currentScaleValue === 'page-width') fit();
			wide = now;
		});
		(async () => {
			try {
				lib = await import('pdfjs-dist/legacy/build/pdf.mjs');
				lib.GlobalWorkerOptions.workerSrc = workerSrc;
				lib.GlobalWorkerOptions.rendererSrc = rendererSrc;
				// (the viewer looks for it there)
				(globalThis as Record<string, unknown>).pdfjsLib = lib;
				const parts = await import('pdfjs-dist/legacy/web/pdf_viewer.mjs');
				const list = await api<Books>('GET', '/api/books');
				if (over || !container) return;
				books = list.books;
				bus = new parts.EventBus();
				links = new parts.PDFLinkService({ eventBus: bus, externalLinkTarget: parts.LinkTarget.BLANK });
				const finder = new parts.PDFFindController({ eventBus: bus, linkService: links });
				viewer = new parts.PDFViewer({ container, eventBus: bus, linkService: links, findController: finder });
				links.setViewer(viewer);
				bus.on('pagesinit', () => {
					fit();
					to(wanted().at);
				});
				bus.on('pagechanging', (e: { pageNumber: number }) => (page = e.pageNumber));
				bus.on('updatefindcontrolstate', (e: { state: number }) => {
					if (e.state === parts.FindState.NOT_FOUND) found = 'not found';
				});
				bus.on('updatefindmatchescount', (e: { matchesCount: { current: number; total: number } }) => {
					if (e.matchesCount.total) found = `${e.matchesCount.current}/${e.matchesCount.total}`;
				});
				watch.observe(container);
				await open();
			} catch (e) {
				error = words(e);
				loading = false;
			}
		})();
		addEventListener('hashchange', open);
		return () => {
			over = true;
			watch.disconnect();
			removeEventListener('hashchange', open);
			task?.destroy();
		};
	});
</script>

<svelte:head><title>{book?.title ?? 'sourcebook'}</title></svelte:head>

<div class="whole">
	<div class="bar">
		{#if framed}<button onclick={() => (parent as Window & { closeBook?: () => void }).closeBook?.()}>close</button>{/if}
		<select aria-label="book" value={id} onchange={(e) => location.replace(`#${e.currentTarget.value}`)}>
			{#if !book}<option value={id}>choose a book</option>{/if}
			{#each books as b (b.id)}<option value={b.id}>{b.title}</option>{/each}
		</select>
		<div class="group">
			<button aria-label="the page before" disabled={page <= 1} onclick={() => to(page - 1)}>&lt;</button>
			<input aria-label="page, as printed in the book" type="number" value={page - offset} disabled={!pages} onchange={(e) => to(e.currentTarget.valueAsNumber + offset)} />
			<button aria-label="the next page" disabled={page >= pages} onclick={() => to(page + 1)}>&gt;</button>
		</div>
		<div class="group">
			<button aria-label="smaller" disabled={!pages} onclick={() => zoom(1 / 1.2)}>-</button>
			<button disabled={!pages} onclick={fit}>fit</button>
			<button aria-label="larger" disabled={!pages} onclick={() => zoom(1.2)}>+</button>
		</div>
		<form
			class="group"
			onsubmit={(e) => {
				e.preventDefault();
				if (query.trim() && pages) find(!!found && found !== 'not found');
			}}
		>
			<input class="find" type="search" aria-label="find in the book" placeholder="find" bind:value={query} oninput={() => (found = '')} />
			<button disabled={!pages}>find</button>
			{#if found}<span role="status">{found}</span>{/if}
		</form>
		{#if framed && pages}<a class="button" target="_blank" href="/book#{id}/{page - offset}">new tab</a>{/if}
		{#if pages}<a class="button" target="_blank" href="/api/books/{id}#page={page}">whole PDF</a>{/if}
	</div>
	<div class="room">
		<div class="pages" bind:this={container} tabindex="-1"><div class="pdfViewer"></div></div>
		{#if error}<p class="over bad" role="alert">{error}</p>{:else if loading}<p class="over" role="status">opening the book...</p>{/if}
	</div>
</div>

<style>
	.whole { position: fixed; inset: 0; display: flex; flex-direction: column; background: var(--back); }
	.bar, .group { display: flex; align-items: center; gap: 0.3rem; }
	.bar { flex-wrap: wrap; gap: 0.4rem 0.8rem; padding: 0.4rem; border-bottom: 1px solid var(--line); }
	.bar button, .bar .button, .bar select, .bar input { min-height: 2.2rem; padding: 0.2rem 0.6rem; }
	.bar select { width: auto; max-width: 14rem; }
	.bar input { width: 4.5rem; }
	.bar .find { width: 8rem; }
	form { max-width: none; }
	.room { position: relative; flex: 1; min-height: 0; }
	.pages { position: absolute; inset: 0; overflow: auto; outline: none; background: #2a2a30; }
	.over { position: absolute; top: 2rem; left: 1rem; right: 1rem; padding: 0.8rem; background: var(--panel); border: 1px solid var(--line); }
	/* (its pages count on the browser's own box sizes) */
	.pages :global(*) { box-sizing: content-box; }
</style>
