#!/usr/bin/env node
// A felület buildje a vistec repóból (npm run build:desktop) ide, a dist/ mappába – macOS-en és Windowson is.
// A vistec repó helye: VISTEC_DIR, különben az első létező a ../../Server/vistec és a ../vistec közül.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const candidates = process.env.VISTEC_DIR
    ? [path.resolve(root, process.env.VISTEC_DIR)]
    : [path.resolve(root, '../../Server/vistec'), path.resolve(root, '../vistec')];
const vistec = candidates.find((dir) => existsSync(path.join(dir, 'vite.desktop.config.js')));

if (!vistec) {
    console.error(`Nem találom a vistec repót (${candidates.join(', ')}). Add meg: VISTEC_DIR=<útvonal>`);
    process.exit(1);
}

const outDir = path.join(root, 'dist');
console.log(`>> Felület: ${vistec} -> ${outDir}`);
const npm = process.platform === 'win32' ? 'npm.cmd' : 'npm';
const result = spawnSync(npm, ['--prefix', vistec, 'run', 'build:desktop', '--', '--outDir', outDir], {
    stdio: 'inherit',
    shell: process.platform === 'win32',
});
process.exit(result.status ?? 1);
