// Puts the KnightSight that comes with the goose into target/knightsight, for the bundles that
// take it from there. On Windows she needs none, because its parts are built into her.
//
//   node scripts/knightsight.mjs
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const VERSION = '1.2.6';
const FILES = {
  'darwin-arm64': ['macos-universal', '68e7ef13539987393e48de2474e72fc0538faa5768d7ea7dfcaf70752b3c589c'],
  'darwin-x64': ['macos-universal', '68e7ef13539987393e48de2474e72fc0538faa5768d7ea7dfcaf70752b3c589c'],
  'linux-arm64': ['linux-arm64', '0731e0e9303307910341bec2dab6b44fd61dd10d954e468691e8e7cb7a839ece'],
  'linux-x64': ['linux-amd64', 'eab3fad950992d8ed0e4cb741152f1bfa96d98c077dc2f95cb3e65678fcb33d4'],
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
