// Puts the KnightSight that comes with the goose into target/knightsight, for the bundles that
// take it from there. On Windows she needs none, because its parts are built into her.
//
//   node scripts/knightsight.mjs
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const VERSION = '1.2.4';
const FILES = {
  'darwin-arm64': ['macos-universal', '593f1b0864aff9415a7f3b70fb38cf9848bffe0da9ee77a477212964d9c8b793'],
  'darwin-x64': ['macos-universal', '593f1b0864aff9415a7f3b70fb38cf9848bffe0da9ee77a477212964d9c8b793'],
  'linux-arm64': ['linux-arm64', '3bb7b754f62f240fe2495b6127637a21f88afda2b81e9cb91234f200a8addb93'],
  'linux-x64': ['linux-amd64', 'ed70d32088c298453afa4809d5c1e97621bb902b7d371917dccb719eda28f0dd'],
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
// The goose is the tool server herself.
rmSync(join(folder, 'knightsight', 'knightsight-mcp'), { force: true });
