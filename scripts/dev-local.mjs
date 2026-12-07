#!/usr/bin/env node
// `tauri dev` a helyi szerverrel (VISTEC_URL, alapból http://vistec.test) – macOS-en és Windowson is.
import { spawnSync } from 'node:child_process';

const env = { ...process.env, VISTEC_URL: process.env.VISTEC_URL || 'http://vistec.test' };
const npx = process.platform === 'win32' ? 'npx.cmd' : 'npx';
const result = spawnSync(npx, ['tauri', 'dev', ...process.argv.slice(2)], {
    stdio: 'inherit',
    env,
    shell: process.platform === 'win32',
});
process.exit(result.status ?? 1);
