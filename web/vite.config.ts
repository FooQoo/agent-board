import { fileURLToPath } from 'node:url';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { configDefaults, defineConfig } from 'vitest/config';
import { brandHtml } from './brand.ts';
import { chunkGraph } from './chunk-graph.ts';
import { DEMO_BASE, DEMO_OUT_DIR } from './demo-build.ts';
import { liveApi, liveProxy } from './live-api.ts';
import { mockBrowser } from './mock-browser.ts';

const TEST_FILES = ['src/**/*.test.{ts,tsx}', 'test/**/*.test.{ts,tsx}'];
// In a VM context the jsdom window is the global object itself, and properties such as
// `location` cannot be redefined there ("Cannot redefine property: location"). Files that
// replace one with `vi.stubGlobal` run in a worker of their own instead.
const REAL_WINDOW_FILES = [
  'test/components/StalePageNotice.test.tsx',
  'test/hooks/useBuildReload.test.tsx',
];

// Tests show local times, so they run in UTC whatever the machine's zone is. Set before the test
// workers start, which copy the environment; the dev server and the build are not affected.
if (process.env.VITEST) process.env.TZ = 'UTC';

export default defineConfig(({ mode }) => {
  const backendOrigin = `http://127.0.0.1:${process.env.AGBOARD_BACKEND_PORT ?? '7421'}`;
  const webOrigin = `http://127.0.0.1:${process.env.AGBOARD_WEB_PORT ?? '7420'}`;
  // The demo build runs in the browser alone and is served from a folder of the documentation site.
  const demo = mode === 'demo';

  return {
    ...(demo ? { base: DEMO_BASE } : {}),
    plugins: [
      react(),
      tailwindcss(),
      brandHtml(),
      chunkGraph(),
      ...(mode === 'live' ? [liveApi(backendOrigin)] : []),
      ...(mode === 'mock' ? [mockBrowser({ token: 'mock-token' })] : []),
      ...(demo ? [mockBrowser({ token: 'demo-token', noBuildId: true })] : []),
    ],
    resolve: {
      alias: {
        '@': fileURLToPath(new URL('./src', import.meta.url)),
        // The sample data the mock plugin provides in the page; a unit test replaces it with a stub.
        ...(process.env.VITEST
          ? {
              'virtual:mock-seed': fileURLToPath(
                new URL('./test/support/mockSeed.ts', import.meta.url),
              ),
            }
          : {}),
      },
    },
    server: {
      host: '127.0.0.1',
      ...(mode === 'live' ? { proxy: { '/api': liveProxy(backendOrigin, webOrigin) } } : {}),
    },
    build: {
      outDir: demo ? DEMO_OUT_DIR : 'dist',
      emptyOutDir: true,
      cssCodeSplit: false,
      modulePreload: false,
      assetsInlineLimit: 0,
      // Vite's single limit cannot tell the first load from code loaded on use. The first load has
      // its own budget in test/build-contract.test.ts, which also requires every chunk over
      // 500 kB to load on use only: Mermaid's ELK layout (about 1.5 MB), its grammar parser and the
      // rich editor. The limit sits just above the largest of those.
      chunkSizeWarningLimit: 1500,
      rollupOptions: {
        // Every file is named by its content, so the server can let browsers keep it for a
        // year.
        output: {
          entryFileNames: 'assets/app-[hash].js',
          chunkFileNames: 'assets/chunk-[name]-[hash].js',
          assetFileNames: 'assets/app-[hash][extname]',
          // The diagram renderer's on-demand imports go through Vite's preload helper. In a
          // chunk of its own it keeps the renderer free of the entry.
          codeSplitting: {
            groups: [{ name: 'preload-helper', test: /vite\/preload-helper/ }],
          },
        },
      },
    },
    // Tests run in jsdom unless a file starts with `// @vitest-environment node`; mark a file
    // that needs no DOM that way: it then skips the jsdom window and the page code the setup
    // preloads, the slowest part of starting a file.
    test: {
      environment: 'jsdom',
      setupFiles: ['./test/setup.ts'],
      // Measured only with `--coverage` (`pnpm test:coverage`); the web CI job runs it and sends the lcov report to Codecov.
      coverage: {
        provider: 'v8',
        include: ['src/**/*.{ts,tsx}'],
        exclude: ['src/**/*.stories.tsx', 'src/**/*.test.{ts,tsx}', 'src/**/*.d.ts'],
        reporter: ['text-summary', 'lcov'],
        reportsDirectory: './coverage',
      },
      projects: [
        {
          // A VM context per file keeps files isolated from each other without building a new
          // worker and jsdom window for each one.
          extends: true,
          test: {
            name: 'vm',
            include: TEST_FILES,
            exclude: [...configDefaults.exclude, ...REAL_WINDOW_FILES],
            pool: 'vmThreads',
          },
        },
        {
          extends: true,
          test: { name: 'window', include: REAL_WINDOW_FILES },
        },
      ],
    },
  };
});
