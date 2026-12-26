// Before the walks: builds the page with the pretended service.
import { fileURLToPath } from 'node:url';
import react from '@vitejs/plugin-react';
import { build } from 'vite';

export const FOLDER = fileURLToPath(new URL('../../../dist-service/', import.meta.url));

export default async function buildService(): Promise<void> {
  const here = (name: string) => fileURLToPath(new URL(name, import.meta.url));
  await build({
    configFile: false,
    root: here('.'),
    base: './',
    logLevel: 'warn',
    plugins: [react(), {
      name: 'engine-in-a-page',
      enforce: 'pre',
      resolveId: (source, importer) => (source === './engine.ts' && importer?.endsWith('/unit/fake-host.ts') ? here('engine.ts') : null),
    }],
    build: { target: 'es2022', assetsInlineLimit: 0, outDir: FOLDER, emptyOutDir: true },
    worker: { format: 'es' },
  });
}
