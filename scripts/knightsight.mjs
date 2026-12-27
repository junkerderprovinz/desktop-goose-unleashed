// Puts the KnightSight that comes with the goose into target/knightsight, for the bundles that
// take it from there. On Windows she needs none, because its parts are built into her.
//
//   node scripts/knightsight.mjs
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const VERSION = '1.2.0';
const FILES = {
  'darwin-arm64': ['macos-universal', '458018029079aef49e9892e46330e5d12b2617c149e097eaffb32413bc4f4972'],
  'darwin-x64': ['macos-universal', '458018029079aef49e9892e46330e5d12b2617c149e097eaffb32413bc4f4972'],
  'linux-arm64': ['linux-arm64', 'f24cb24cbb6727f58c5cca1b99da62001ebd667f80969dcbfab860a5f67765b4'],
  'linux-x64': ['linux-amd64', 'bac5cf8f60f9526683582c44ddac4c8b7e409a0ae56414e7c125b52632c83e6e'],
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
