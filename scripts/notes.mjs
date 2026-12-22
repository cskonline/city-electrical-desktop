// Kiadási jegyzet (release-notes/): a release-windows.ps1 és a release.sh közös segédje – Windowson és macOS-en is.
//   node scripts/notes.mjs prepare <verzió>   → a release-notes/v<verzió>.md útvonala (ha még nincs: a NEXT.md-ből, ami üres sablon lesz)
//   node scripts/notes.mjs plain <verzió>     → a frissítési ablak szövege (latest*.json notes)
//   node scripts/notes.mjs build              → a build szám (a vistec commitjainak száma)
//   node scripts/notes.mjs draft              → a vistec commitjai az előző kiadás óta (segítség a jegyzet megírásához)
// Üres jegyzettel (egy kitöltött pont sincs az „Új funkciók” / „Javítások” alatt) a prepare hibával áll le.
import { existsSync, readFileSync, writeFileSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import path from 'node:path';

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1')), '..');
const dir = path.join(root, 'release-notes');
const NEXT = path.join(dir, 'NEXT.md');
const [cmd, version] = process.argv.slice(2);
const fail = (m) => { console.error(`HIBA: ${m}`); process.exit(1); };

const vistec = (process.env.VISTEC_DIR ? [path.resolve(root, process.env.VISTEC_DIR)] : [path.resolve(root, '../../Server/vistec'), path.resolve(root, '../vistec')])
    .find((d) => existsSync(path.join(d, 'vite.desktop.config.js')));
const git = (...a) => { try { return execFileSync('git', ['-C', vistec, ...a], { encoding: 'utf8' }).trim(); } catch { return ''; } };

const strip = (s) => s.replace(/<!--[\s\S]*?-->/g, '');
/** a kitöltött pontok szakaszonként */
function items(md) {
    const out = { new: [], fixed: [] }; let cur = null;
    for (const line of strip(md).split(/\r?\n/)) {
        const h = line.match(/^#{1,6}\s*(.+?)\s*$/);
        if (h) { cur = { 'új funkciók': 'new', 'javítások': 'fixed' }[h[1].toLowerCase()] ?? null; continue; }
        const li = line.match(/^\s*[-*]\s+(.*\S)\s*$/);
        if (cur && li) out[cur].push(li[1]);
        else if (cur && out[cur].length && /^\s{2,}\S/.test(line)) out[cur][out[cur].length - 1] += ' ' + line.trim();
    }
    return out;
}
const TEMPLATE = () => readFileSync(NEXT, 'utf8').replace(/(## Új funkciók)[\s\S]*$/, '$1\n- \n\n## Javítások\n- \n');
/** az utolsó kiadott jegyzet vistec-azonosítója */
function lastSha() {
    const vs = readdirSync(dir).filter((f) => /^v\d+\.\d+\.\d+\.md$/.test(f))
        .sort((a, b) => a.slice(1, -3).split('.').map(Number).reduce((r, x, i) => r || x - b.slice(1, -3).split('.').map(Number)[i], 0));
    for (const f of vs.reverse()) { const m = readFileSync(path.join(dir, f), 'utf8').match(/vistec: ([0-9a-f]{7,40})/); if (m) return m[1]; }
    return '';
}

switch (cmd) {
case 'build': console.log(git('rev-list', '--count', 'HEAD') || '0'); break;
case 'draft': {
    if (!vistec) fail('Nem találom a vistec repót (VISTEC_DIR).');
    const from = lastSha();
    console.log(git('log', '--no-merges', '--format=- %s', from ? `${from}..HEAD` : '-30') || '(nincs új commit)');
    break;
}
case 'prepare': {
    if (!/^\d+\.\d+\.\d+$/.test(version || '')) fail('Add meg a verziót: node scripts/notes.mjs prepare 1.2.3');
    const file = path.join(dir, `v${version}.md`);
    if (!existsSync(file)) {
        const md = readFileSync(NEXT, 'utf8'), it = items(md);
        if (!it.new.length && !it.fixed.length) {
            console.error(`HIBA: a kiadási jegyzet üres (${path.relative(root, NEXT)}). Írd bele, mi új és mit javítottunk.`);
            if (vistec) console.error(`A tervező változásai az előző kiadás óta (node scripts/notes.mjs draft):\n${git('log', '--no-merges', '--format=  %s', lastSha() ? `${lastSha()}..HEAD` : '-30')}`);
            process.exit(1);
        }
        const head = `<!-- v${version} · vistec: ${git('rev-parse', '--short=10', 'HEAD') || '?'} · build ${git('rev-list', '--count', 'HEAD') || '0'} -->\n`;
        writeFileSync(file, head + strip(md).trim() + '\n');
        writeFileSync(NEXT, TEMPLATE());
    } else {
        const it = items(readFileSync(file, 'utf8'));
        if (!it.new.length && !it.fixed.length) fail(`Üres a kiadási jegyzet: ${path.relative(root, file)}`);
    }
    console.log(path.relative(root, file).split(path.sep).join('/'));
    break;
}
case 'plain': {
    const file = path.join(dir, `v${version}.md`);
    if (!existsSync(file)) fail(`Nincs ilyen jegyzet: ${file}`);
    const it = items(readFileSync(file, 'utf8')), md = (s) => s.replace(/\*\*(.+?)\*\*|\*(.+?)\*|`(.+?)`/g, '$1$2$3');
    const parts = [];
    if (it.new.length) parts.push('Új funkciók:\n' + it.new.map((x) => `• ${md(x)}`).join('\n')
        + '\n(Részletesen az új funkciókról a fórumban, a Bejelentések között olvashat: https://csaba-villszer.hu/hu/forum/category/bejelentesek)');
    if (it.fixed.length) parts.push('Javítások:\n' + it.fixed.map((x) => `• ${md(x)}`).join('\n'));
    console.log(parts.join('\n\n'));
    break;
}
default: fail('Használat: node scripts/notes.mjs prepare|plain <verzió> | build | draft');
}
