// A Chrome-bővítmény hídjának fordítása, és elhelyezése a Tauri „externalBin” helyén
// (binaries/george-safe-bridge-<célplatform>), hogy a telepítő az app mellé tegye.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..', '..');
const release = process.argv.includes('--release');
const triple = execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/^host: (.+)$/m)[1].trim();
const ext = process.platform === 'win32' ? '.exe' : '';

execFileSync('cargo', ['build', '-p', 'george-safe-bridge', ...(release ? ['--release'] : [])], { cwd: root, stdio: 'inherit' });
const out = join(root, 'target', release ? 'release' : 'debug', `george-safe-bridge${ext}`);
const dir = join(here, '..', 'src-tauri', 'binaries');
mkdirSync(dir, { recursive: true });
copyFileSync(out, join(dir, `george-safe-bridge-${triple}${ext}`));
console.log(`híd: binaries/george-safe-bridge-${triple}${ext}`);
