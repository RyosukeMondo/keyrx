import { defineConfig } from 'vite';

// Only these four files are embedded in the sign in the Windows tray.
export default defineConfig({
  build: {
    outDir: 'dist-view',
    target: 'es2022',
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
    rolldownOptions: {
      input: 'view.html',
      output: {
        entryFileNames: 'view.js',
        assetFileNames: (file) => file.names[0]?.endsWith('.css') ? 'view.css' : '[name][extname]',
      },
    },
  },
});
