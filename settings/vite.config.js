import { copyFileSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

const read = (path) => readFileSync(join(import.meta.dirname, '..', path), 'utf8');
const versions = {
  __VERSION__: JSON.parse(read('package.json')).version,
  __ICAL__: JSON.parse(read('node_modules/ical.js/package.json')).version,
  __INSTALLER__: read('installer/go.mod').match(/pommelporter v(\S+)/)[1],
};

// The overlay runs without a build of its own, so the one library it needs is copied next to it.
function vendor() {
  const [from, to] = ['../node_modules/ical.js/dist/ical.min.js', '../src/vendor'].map((path) => join(import.meta.dirname, path));
  return {
    name: 'vendor',
    buildStart() {
      mkdirSync(to, { recursive: true });
      copyFileSync(from, join(to, 'ical.js'));
    },
  };
}

// The overlay loads the result as a module, so the names stay fixed and the export stays.
export default defineConfig({
  root: import.meta.dirname,
  base: './',
  plugins: [vendor(), react()],
  define: Object.fromEntries(Object.entries(versions).map(([name, version]) => [name, JSON.stringify(version)])),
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
