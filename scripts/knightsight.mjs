// Puts the KnightSight that comes with the goose into target/knightsight, for the bundles that
// take it from there. On Windows she needs none, because its parts are built into her.
//
//   node scripts/knightsight.mjs
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const VERSION = '1.1.7';
const FILES = {
  'darwin-arm64': ['macos-universal', '1d6133237f386330fb7f25b0e17cd18420415a91f2229532f95cdca367ff3835'],
  'darwin-x64': ['macos-universal', '1d6133237f386330fb7f25b0e17cd18420415a91f2229532f95cdca367ff3835'],
  'linux-arm64': ['linux-arm64', '0f1d983fd9760add27911351ede012c656d440c22c6e19f72f6e9559c7b0ea8d'],
  'linux-x64': ['linux-amd64', '2324dfe64850cb9ecdacdfbf28ff9d484fb3c4d9185993f36d416c0f7d9352ab'],
};

const [name, sum] = FILES[`${process.platform}-${process.arch}`];
const url = `https://github.com/junkerderprovinz/knightsight/releases/download/v${VERSION}/knightsight-${name}.zip`;
const answer = await fetch(url);
if (!answer.ok) throw new Error(`${url} answered ${answer.status}`);
const zip = Buffer.from(await answer.arrayBuffer());
const got = createHash('sha256').update(zip).digest('hex');
if (got !== sum) throw new Error(`${url} has the checksum ${got} instead of ${sum}`);

const folder = join(import.meta.dirname, '..', 'target', 'knightsight');
rmSync(folder, { recursive: true, force: true });
mkdirSync(folder, { recursive: true });
const file = join(folder, 'knightsight.zip');
writeFileSync(file, zip);
execFileSync('unzip', ['-q', file, '-d', folder], { stdio: 'inherit' });
