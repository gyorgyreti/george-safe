// latest.json for a release: node latest.mjs <folder of the files> <version> <repository's address> <file of the notes>
// It is written only if every file is there, and each signature is good for the key that installed copies know.
import { createHash, createPublicKey, verify } from 'node:crypto';
import { readFileSync, writeFileSync, readdirSync } from 'node:fs';

const [folder, version, repo, notes] = process.argv.slice(2);
const windows = `Perecix.Safe_${version}_x64-setup.exe`, mac = 'Perecix.Safe_universal.app.tar.gz', dmg = `Perecix.Safe_${version}_universal.dmg`;
const there = readdirSync(folder).filter((f) => f !== 'latest.json').sort();
// The Mac's files may come later, but then none of them may be there yet.
const macs = there.some((f) => [mac, `${mac}.sig`, dmg].includes(f)) ? [mac, `${mac}.sig`, dmg] : [];
const wanted = [windows, `${windows}.sig`, `perecix-safe-${version}.apk`, `george-safe-${version}.apk`, ...macs].sort();
if (wanted.join() !== there.join()) throw new Error(`files: ${there.join(', ')}\nwanted: ${wanted.join(', ')}`);

const { pubkey } = JSON.parse(readFileSync(new URL('../../app/src-tauri/tauri.conf.json', import.meta.url), 'utf8')).plugins.updater;
const lines = (base64) => Buffer.from(base64, 'base64').toString().split('\n');
const known = Buffer.from(lines(pubkey)[1], 'base64');   // "Ed", the key's id (8), the key (32)
const key = createPublicKey({ key: { kty: 'OKP', crv: 'Ed25519', x: known.subarray(10).toString('base64url') }, format: 'jwk' });

function signed(name) {
  const signature = readFileSync(`${folder}/${name}.sig`, 'utf8').trim();
  const [, made, comment, whole] = lines(signature), s = Buffer.from(made, 'base64'), said = comment.replace('trusted comment: ', '');
  const good = s.subarray(0, 2).toString() === 'ED' && s.subarray(2, 10).equals(known.subarray(2, 10))
    && verify(null, createHash('blake2b512').update(readFileSync(`${folder}/${name}`)).digest(), key, s.subarray(10))
    && verify(null, Buffer.concat([s.subarray(10), Buffer.from(said)]), key, Buffer.from(whole, 'base64'))
    && said.split('\t').includes(`version:${version}`);
  if (!good) throw new Error(`${name}: its signature is not good`);
  return { signature, url: `${repo}/releases/download/v${version}/${name}` };
}

const w = signed(windows), platforms = { 'windows-x86_64': w, 'windows-x86_64-nsis': w };
if (macs.length) for (const kind of ['aarch64', 'x86_64']) platforms[`darwin-${kind}`] = platforms[`darwin-${kind}-app`] = signed(mac);
writeFileSync(`${folder}/latest.json`, JSON.stringify({ version, notes: readFileSync(notes, 'utf8').trim(), pub_date: new Date().toISOString(), platforms }, null, 2));
console.log(`latest.json: ${version}, ${Object.keys(platforms).join(', ')}`);
