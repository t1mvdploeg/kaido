// Turns Kaido's permission hook on or off in Claude Code and Codex.
//   node scripts/kaido-hook.mjs status | install | uninstall [claudeSettings] [codexHooks]
// install: adds Kaido's PermissionRequest handler next to any hooks already there (backup: <file>.kaido-bak).
// uninstall: removes only Kaido's handler; everything else stays.
import { readFileSync, writeFileSync, copyFileSync, existsSync, realpathSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

// The ending makes the hook stop cleanly when Kaido is not running (curl exit 7), so the normal prompt appears.
// Codex runs hooks through PowerShell (seen 10 November): `; exit 0` there; `|| exit 0` for Claude (bash or cmd).
const curl = (agent) => `curl -s -m 35 -X POST -H "Content-Type: application/json" --data-binary "@-" "http://127.0.0.1:5182/permission?agent=${agent}"${agent === 'codex' ? '; exit 0' : ' || exit 0'}`;
const KAIDO = {
  claude: { type: 'command', command: curl('claude'), timeout: 40 },
  codex: { type: 'command', command: curl('codex'), timeout: 40, statusMessage: 'Waiting for your answer on the deck (Kaido)' },
};
const isKaido = (h) => h.command?.includes('127.0.0.1:5182');

function handlers(json) {
  return (json.hooks?.PermissionRequest ?? []).flatMap((g) => g.hooks ?? []);
}

/** Returns a modified copy; the input is never changed. Idempotent. */
export function rewrite(json, agent, mode) {
  const out = structuredClone(json);
  if (mode === 'install') {
    if (handlers(out).some(isKaido)) return out;
    out.hooks ??= {};
    out.hooks.PermissionRequest ??= [];
    // An own group without a matcher: Kaido must see every tool, whatever matcher another group has.
    out.hooks.PermissionRequest.push({ hooks: [KAIDO[agent]] });
    return out;
  }
  if (!handlers(out).some(isKaido)) return out;
  const groups = out.hooks.PermissionRequest;
  for (const g of groups) if (g.hooks?.some(isKaido)) g.hooks = g.hooks.filter((h) => !isKaido(h));
  out.hooks.PermissionRequest = groups.filter((g) => !Array.isArray(g.hooks) || g.hooks.length > 0);
  if (out.hooks.PermissionRequest.length === 0) delete out.hooks.PermissionRequest;
  if (Object.keys(out.hooks).length === 0) delete out.hooks;
  return out;
}

function readJson(path) {
  try { return JSON.parse(readFileSync(path, 'utf8')); } catch (e) { throw new Error(`${path} is not valid JSON, nothing changed (${e.message})`); }
}

/** CLI body; throws on bad input before any file is written. */
export function run(cmd, claudePath, codexPath) {
  const files = [['claude', claudePath], ['codex', codexPath]];
  if (cmd === 'status') {
    for (const [agent, path] of files) {
      if (!existsSync(path)) { console.log(`${agent}: ${path} not found`); continue; }
      console.log(`${agent}: ${handlers(readJson(path)).some(isKaido) ? 'kaido installed' : 'kaido not installed'}`);
    }
    return;
  }
  if (cmd !== 'install' && cmd !== 'uninstall') throw new Error('usage: node scripts/kaido-hook.mjs status | install | uninstall [claudeSettings] [codexHooks]');
  // Check both files first, so a problem in the second leaves the first untouched.
  const next = files.flatMap(([agent, path]) => {
    if (!existsSync(path)) {
      // Only create a file when the agent's folder is there: no folder means the agent is not installed.
      if (cmd === 'install' && !existsSync(dirname(path))) { console.log(`${agent}: ${dirname(path)} not found, skipped`); return []; }
      return cmd === 'install' ? [[path, rewrite({}, agent, cmd), false]] : [];
    }
    const before = readJson(path);
    const after = rewrite(before, agent, cmd);
    if (isDeepStrictEqual(before, after)) { console.log(`${agent}: nothing to do`); return []; }
    return [[path, after, true]];
  });
  for (const [path, json, existed] of next) {
    // Keep the first backup: a second run must not replace the original with an already changed file.
    const bak = `${path}.kaido-bak`;
    if (existed && !existsSync(bak)) copyFileSync(path, bak);
    // In place, not tmp + rename: a symlinked settings file stays a symlink and keeps its mode (often 0600).
    writeFileSync(path, JSON.stringify(json, null, 2) + '\n');
    console.log(`${cmd}: ${path}${existed ? ` (backup ${bak})` : ' (created)'}`);
  }
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [cmd = 'status', claudePath = join(homedir(), '.claude', 'settings.json'), codexPath = join(homedir(), '.codex', 'hooks.json')] = process.argv.slice(2);
  try { run(cmd, claudePath, codexPath); } catch (e) { console.error(e.message); process.exit(1); }
}
