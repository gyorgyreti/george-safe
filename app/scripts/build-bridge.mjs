// A Chrome-bővítmény hídjának fordítása, és elhelyezése a Tauri „externalBin” helyén
// (binaries/george-safe-bridge-<célplatform>), hogy a telepítő az app mellé tegye.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..', '..');
const release = process.argv.includes('--release');
const ext = process.platform === 'win32' ? '.exe' : '';
const dir = join(here, '..', 'src-tauri', 'binaries');
const placed = (triple) => join(dir, `george-safe-bridge-${triple}${ext}`);

function build(triple, target = []) {
  const args = ['build', '-p', 'george-safe-bridge', ...(release ? ['--release'] : []), ...target];
  execFileSync('cargo', args, { cwd: root, stdio: 'inherit' });
  const out = join(root, 'target', target[1] ?? '', release ? 'release' : 'debug', `george-safe-bridge${ext}`);
  copyFileSync(out, placed(triple));
  console.log(`híd: binaries/george-safe-bridge-${triple}${ext}`);
}

mkdirSync(dir, { recursive: true });
const universal = 'universal-apple-darwin';
if (process.env.TAURI_ENV_TARGET_TRIPLE === universal) {
  // Apple Siliconra és Intelre is: a Tauri mindkét célhoz külön, a csomaghoz pedig az egyesített fájlt keresi.
  const triples = ['aarch64-apple-darwin', 'x86_64-apple-darwin'];
  for (const t of triples) build(t, ['--target', t]);
  execFileSync('lipo', ['-create', '-output', placed(universal), ...triples.map(placed)], { stdio: 'inherit' });
} else {
  build(execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/^host: (.+)$/m)[1].trim());
}
