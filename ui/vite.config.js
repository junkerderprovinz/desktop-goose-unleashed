import { basename } from 'node:path';
import vue from '@vitejs/plugin-vue';
import { defineConfig } from 'vite';

// The page keeps one vocabulary and one set of settings, so both are loaded from beside the result.
export default defineConfig({
  root: import.meta.dirname,
  plugins: [vue({ features: { optionsAPI: false }, template: { transformAssetUrls: false } })],
  build: {
    outDir: '../src/ui',
    emptyOutDir: true,
    rollupOptions: {
      input: 'main.js',
      preserveEntrySignatures: 'strict',
      external: /src[\\/](i18n|store)\.js$/,
      output: { entryFileNames: 'ui.js', paths: (id) => `../${basename(id)}` },
    },
  },
});
