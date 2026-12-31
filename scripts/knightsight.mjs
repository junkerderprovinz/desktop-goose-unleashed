// Puts the KnightSight that comes with the goose into target/knightsight, for the bundles that
// take it from there. On Windows she needs none, because its parts are built into her.
//
//   node scripts/knightsight.mjs
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const VERSION = '1.2.3';
const FILES = {
  'darwin-arm64': ['macos-universal', '86f3970ffed3f692db4bb408c57187c2ac1cbba06e68bb9e6b2628faace48009'],
  'darwin-x64': ['macos-universal', '86f3970ffed3f692db4bb408c57187c2ac1cbba06e68bb9e6b2628faace48009'],
  'linux-arm64': ['linux-arm64', '4e2ff531db674bcb5d3090682001511e3e0f80a29e08b6fdee780a9b165600e8'],
  'linux-x64': ['linux-amd64', 'da90736f6e76b19f64858f538c119c5e612d23f1f5aaebb3f0cc994929a7837e'],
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
