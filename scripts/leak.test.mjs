// Fails when a public file mentions a private name or path (see scripts/private-paths.txt for the exempt files).
// Only structural patterns live here. Private terms come from private/terms.txt (one per line, case-insensitive)
// or from the file named in KAIDO_PRIVATE_TERMS; without either, only the structural patterns run.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

const root = fileURLToPath(new URL('..', import.meta.url));
const lines = (f) => readFileSync(f, 'utf8').split('\n').map((s) => s.trim()).filter(Boolean);
const skip = lines(join(root, 'scripts/private-paths.txt'));
const binary = /\.(png|gif|jpe?g|ico|icns|vsix)$/i;
const termsFile = process.env.KAIDO_PRIVATE_TERMS || join(root, 'private/terms.txt');
if (process.env.KAIDO_PRIVATE_TERMS && !existsSync(termsFile)) throw new Error(`KAIDO_PRIVATE_TERMS points to a missing file: ${termsFile}`);
const terms = existsSync(termsFile) ? lines(termsFile).map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')) : [];
// Home folders of made-up users in tests and demo data; any other user name is a leak.
const FAKE = '(?:alex|t|x|you)(?![\\w.-])';
const forbidden = new RegExp([`/Users/(?!${FAKE})[\\w.-]+/`, `C:[/\\\\]+Users[/\\\\]+(?!${FAKE})\\w`, ...terms].join('|'), 'i');
// Any mail address, except GitHub/Anthropic noreply addresses and `name@2x.png` file names.
const email = /[\w.+-]+@(?!\dx\.)[\w-]+(?:\.[\w-]+)*\.[a-z]{2,}/gi;
const allowedMail = (m) => /(^|[.+-])noreply@|@users\.noreply\.github\.com$/i.test(m);

test('no private names in public files', () => {
  const files = execFileSync('git', ['ls-files'], { cwd: root, encoding: 'utf8' }).split('\n').filter(Boolean)
    .filter((f) => f !== 'scripts/leak.test.mjs' && !binary.test(f) && !skip.some((p) => f === p || (p.endsWith('/') && f.startsWith(p))));
  const hits = [];
  for (const f of files) {
    let text;
    try { text = readFileSync(join(root, f), 'utf8'); } catch { continue; }
    text.split('\n').forEach((line, i) => {
      if (forbidden.test(line) || (line.match(email) ?? []).some((m) => !allowedMail(m))) hits.push(`${f}:${i + 1}: ${line.trim().slice(0, 100)}`);
    });
  }
  assert.deepEqual(hits, []);
});
