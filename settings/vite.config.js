import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// The overlay loads the result as a module, so the names stay fixed and the export stays.
export default defineConfig({
  root: import.meta.dirname,
  base: './',
  plugins: [react()],
  build: {
    outDir: '../src/settings',
    emptyOutDir: true,
    chunkSizeWarningLimit: 1200,
    rollupOptions: {
      input: 'main.jsx',
      preserveEntrySignatures: 'strict',
      output: { entryFileNames: 'settings.js', assetFileNames: '[name][extname]' },
    },
  },
});
