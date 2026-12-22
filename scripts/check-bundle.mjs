// Runs before every bundle. src/ goes into the app as it is, and the recordings in
// src/sounds/own/ belong to whoever put them there, so no package may carry them.
import { existsSync } from 'node:fs';

if (existsSync(new URL('../src/sounds/own', import.meta.url))) {
  console.error('src/sounds/own/ holds private recordings. Build packages from a checkout without it.');
  process.exit(1);
}
