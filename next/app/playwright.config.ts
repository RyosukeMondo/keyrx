import { defineConfig } from '@playwright/test';

const port = Number(process.env['PORT'] ?? 8941);

export default defineConfig({
  testDir: 'tests/walk',
  globalSetup: './tests/walk/service/build.ts',
  outputDir: 'test-results',
  fullyParallel: true,
  workers: 2,
  reporter: 'list',
  use: {
    baseURL: `http://127.0.0.1:${port}/`,
    viewport: { width: 1440, height: 900 },
    locale: 'ja-JP',
  },
  webServer: {
    command: `pnpm exec vite preview --outDir dist-demo --host 127.0.0.1 --port ${port} --strictPort`,
    url: `http://127.0.0.1:${port}/`,
    reuseExistingServer: false,
  },
});
