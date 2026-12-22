// Builds the Windows installer around the program that `npm run build` left in
// src-tauri/target/release, for the processor this runs on:
//
//     node scripts/installer.mjs <installer.exe>
import { execFileSync } from 'node:child_process';
import { cpSync, readFileSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import './check-bundle.mjs';

const root = join(import.meta.dirname, '..');
const cwd = join(root, 'installer');
const out = resolve(process.argv[2]);
const arch = process.arch === 'arm64' ? 'arm64' : 'amd64';
const read = (file) => JSON.parse(readFileSync(join(root, file), 'utf8'));
const { version } = read('package.json');
const { productName } = read('src-tauri/tauri.conf.json');
const go = (...args) => execFileSync('go', args, { cwd, stdio: 'inherit' });

rmSync(join(cwd, 'payload'), { recursive: true, force: true });
cpSync(join(root, 'src-tauri/target/release/desktop-goose-unleashed.exe'), join(cwd, 'payload/desktop-goose-unleashed.exe'));

// Go links the .syso by itself. It holds the icon and the manifest that asks
// for administrator rights.
go('tool', 'go-winres', 'simply', '--arch', arch, '--manifest', 'gui', '--admin',
  '--icon', join(root, 'src-tauri/icons/icon.ico'), '--file-description', `${productName} Installer`,
  '--product-name', productName, '--product-version', version, '--file-version', version);
go('build', '-trimpath', '-buildvcs=false', '-ldflags', `-s -w -H windowsgui -X main.version=${version}`, '-o', out, '.');
