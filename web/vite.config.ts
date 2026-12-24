import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [
		sveltekit({
			// one page that finds out by itself where it is; `crates/server` serves it
			adapter: adapter({ fallback: 'index.html', precompress: false })
		})
	],
	// `npm run dev` with a server on 8420, whose FALLOUT_URL is http://localhost:5173
	server: { proxy: { '/api': 'http://127.0.0.1:8420', '/auth': 'http://127.0.0.1:8420', '/app': 'http://127.0.0.1:8420' } }
});
