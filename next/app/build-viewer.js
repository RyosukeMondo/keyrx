// Build a file:// page without a server. Optional input: keyrx rules | pnpm build:viewer --stdin
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import process from 'node:process';
import { basename } from 'node:path';
import { build } from 'vite';
import react from '@vitejs/plugin-react';

const input = process.argv[2];
let text = '';
if (input === '--stdin') {
  const { stdin } = process;
  stdin.setEncoding('utf8');
  for await (const chunk of stdin) text += chunk;
} else if (input) {
  text = await readFile(input, 'utf8');
}
if (input && !text.trim()) throw new Error('No rules received');

async function bundle(entry) {
  const [{ output }] = await build({
    configFile: false, root: import.meta.dirname,
    plugins: [react()],
    define: { 'process.env.NODE_ENV': '"production"' },
    build: {
      write: false, target: 'es2022',
      lib: { entry, formats: ['es'] },
    },
  });
  return output;
}
const output = await bundle('src/viewer.tsx');
const js = output.find((entry) => entry.type === 'chunk').code;
const css = output.find((entry) => entry.fileName.endsWith('.css')).source;
// A profile is untrusted text. It must never close its own data element.
const name = input === '--stdin' ? 'keyrx rules' : basename(input ?? '');
const data = input ? JSON.stringify({ name, text }).replaceAll('<', '\\u003c') : '';
const html = `<!doctype html>
<html lang="ja"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; connect-src data:; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>KeyRx</title><style>${css}</style></head>
<body><div id="viewer"></div><script id="rules" type="application/json">${data}</script>
<script type="module">${js.replaceAll(/<\/script/gi, '<\\/script')}</script></body></html>`;
await mkdir('dist-viewer', { recursive: true });
await writeFile('dist-viewer/KeyRx.html', html, { mode: 0o600 });

// The short-lived desktop server serves the same JS and CSS under a strict CSP.
// Its page always starts empty and can only load the running rules.
if (!input) {
  await writeFile('dist-viewer/index.html', `<!doctype html>
<html lang="ja"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>KeyRx</title><link rel="stylesheet" href="/view.css"></head>
<body><div id="viewer" data-live></div><script type="module" src="/view.js"></script></body></html>`);
  await writeFile('dist-viewer/view.js', js);
  await writeFile('dist-viewer/view.css', css);
  const edit = await bundle('src/editor.tsx');
  await writeFile('dist-viewer/edit.js', edit.find(e => e.type === 'chunk').code);
  await writeFile('dist-viewer/edit.css', edit.find(e => e.fileName.endsWith('.css')).source);
}
