// @ts-nocheck (no types for node here)
// What the PDF viewer (src/routes/book) reads while it's open, fonts and image
// decoders, goes in a folder with its version: browsers keep them.
import { cpSync, readFileSync, rmSync } from 'node:fs';

const from = 'node_modules/pdfjs-dist';
const { version } = JSON.parse(readFileSync(`${from}/package.json`, 'utf8'));
rmSync('static/pdfjs', { recursive: true, force: true });
for (const part of ['cmaps', 'iccs', 'standard_fonts', 'wasm', 'LICENSE']) cpSync(`${from}/${part}`, `static/pdfjs/${version}/${part}`, { recursive: true });
