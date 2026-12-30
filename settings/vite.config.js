import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';

const read = (path) => readFileSync(join(import.meta.dirname, '..', path), 'utf8');
const image = (name) => read('Dockerfile').match(new RegExp(`^FROM ${name}:([\\d.]+)`, 'm'))[1];
const versions = {
  __VERSION__: JSON.parse(read('package.json')).version,
  __KNIGHTSIGHT__: read('Cargo.lock').match(/name = "knightsight-desk"\s+version = "(.+)"/)[1],
  __DOCKER__: image('docker'),
  __UV__: image('ghcr.io/astral-sh/uv'),
  __INSTALLER__: read('installer/go.mod').match(/pommelporter v(\S+)/)[1],
};

// The page loads the result as a module, so the names stay fixed and the export stays. Page and
// settings keep one vocabulary, so those words are loaded from beside the result.
export default defineConfig({
  root: import.meta.dirname,
  base: './',
  plugins: [vue({ features: { optionsAPI: false } })],
  define: Object.fromEntries(Object.entries(versions).map(([name, version]) => [name, JSON.stringify(version)])),
  build: {
    outDir: '../src/settings',
    emptyOutDir: true,
    chunkSizeWarningLimit: 1200,
    rollupOptions: {
      input: 'main.js',
      preserveEntrySignatures: 'strict',
      external: (id) => id.endsWith('src/i18n.js'),
      output: { entryFileNames: 'settings.js', assetFileNames: '[name][extname]', paths: () => '../i18n.js' },
    },
  },
});
