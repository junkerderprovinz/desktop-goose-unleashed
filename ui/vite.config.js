import vue from '@vitejs/plugin-vue';
import { defineConfig } from 'vite';

// The page keeps one vocabulary, so the words are loaded from beside the result.
export default defineConfig({
  root: import.meta.dirname,
  plugins: [vue({ features: { optionsAPI: false }, template: { transformAssetUrls: false } })],
  build: {
    outDir: '../src/ui',
    emptyOutDir: true,
    rollupOptions: {
      input: 'main.js',
      preserveEntrySignatures: 'strict',
      external: (id) => id.endsWith('src/i18n.js'),
      output: { entryFileNames: 'ui.js', paths: () => '../i18n.js' },
    },
  },
});
