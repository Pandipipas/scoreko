import { quasar, transformAssetUrls } from '@quasar/vite-plugin';
import vue from '@vitejs/plugin-vue';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';
import checker from 'vite-plugin-checker';

const packageJson = JSON.parse(
  readFileSync(new URL('./package.json', import.meta.url), 'utf-8'),
) as { version: string };

export default defineConfig({
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  define: {
    'import.meta.env.PACKAGE_VERSION': JSON.stringify(packageJson.version),
  },
  server: {
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  plugins: [
    vue({ template: { transformAssetUrls } }),
    quasar({
      autoImportComponentCase: 'pascal',
      sassVariables: fileURLToPath(
        new URL('./src/dashboard/quasar-variables.sass', import.meta.url),
      ),
    }),
    ...(!process.env.VITEST
      ? [
          checker({
            enableBuild: false,
            vueTsc: { tsconfigPath: 'tsconfig.browser.json' },
          }),
        ]
      : []),
  ],
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    rolldownOptions: {
      input: {
        dashboard: fileURLToPath(new URL('./dashboard/main.html', import.meta.url)),
        scoreboard: fileURLToPath(new URL('./graphics/scoreboard/main.html', import.meta.url)),
        commentary: fileURLToPath(new URL('./graphics/commentary/main.html', import.meta.url)),
      },
      output: {
        codeSplitting: {
          // keep vendor-quasar (and its global CSS) from swallowing Vue into overlay entries
          includeDependenciesRecursively: false,
          groups: [
            {
              name: 'vendor-vue',
              test: /node_modules[\\/](vue|@vue|vue-router|pinia|@unhead)/,
              priority: 20,
            },
            {
              name: 'vendor-quasar',
              test: /node_modules[\\/]quasar/,
              priority: 10,
            },
            {
              name: 'vendor-markdown',
              test: /node_modules[\\/](marked|dompurify)/,
              priority: 10,
            },
          ],
        },
      },
    },
  },
  test: {
    environment: 'node',
    setupFiles: ['src/test/setup.ts'],
    globals: true,
  },
});
