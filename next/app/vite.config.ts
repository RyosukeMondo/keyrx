import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

// `demo` is the page for a browser: the engine in WebAssembly, files in memory.
// Everything else is the program, which talks to the service through its shell.
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  base: './',
  define: { __DEMO__: JSON.stringify(mode !== 'production') },
  build: { target: 'es2022', assetsInlineLimit: 0, modulePreload: { polyfill: false } },
  worker: { format: 'es' },
  server: { port: 8941, strictPort: true },
  // More workers once took all the memory of the machine.
  test: { include: ['tests/unit/**/*.test.ts'], environment: 'node', maxWorkers: 4 },
}));
