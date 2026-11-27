import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, readFileSync, existsSync, mkdirSync, symlinkSync, lstatSync, statSync, chmodSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { rewrite } from './kaido-hook.mjs';

const script = fileURLToPath(new URL('./kaido-hook.mjs', import.meta.url));
const other = { type: 'command', command: 'other-tool' };
const isKaido = (h) => h.command.includes('127.0.0.1:5182');
const count = (j) => j.hooks.PermissionRequest.flatMap((g) => g.hooks).filter(isKaido).length;

test('install on empty object', () => {
  const out = rewrite({}, 'claude', 'install');
  assert.equal(out.hooks.PermissionRequest[0].hooks.length, 1);
  assert.ok(isKaido(out.hooks.PermissionRequest[0].hooks[0]));
});

test('install keeps another tool\'s hook', () => {
  const out = rewrite({ hooks: { PermissionRequest: [{ hooks: [other] }] } }, 'codex', 'install');
  assert.deepEqual(out.hooks.PermissionRequest[0].hooks, [other]);
  assert.ok(isKaido(out.hooks.PermissionRequest[1].hooks[0]));
});

test('install next to a group with a matcher gives Kaido a group without matcher', () => {
  const out = rewrite({ hooks: { PermissionRequest: [{ matcher: 'Bash', hooks: [other] }] } }, 'claude', 'install');
  assert.equal(out.hooks.PermissionRequest[0].matcher, 'Bash');
  assert.equal(out.hooks.PermissionRequest[1].matcher, undefined);
  assert.equal(count(out), 1);
});

test('uninstall leaves a group without hooks alone', () => {
  const j = { hooks: { PermissionRequest: [{ matcher: 'x' }, { hooks: [rewrite({}, 'claude', 'install').hooks.PermissionRequest[0].hooks[0]] }] } };
  assert.deepEqual(rewrite(j, 'claude', 'uninstall').hooks.PermissionRequest, [{ matcher: 'x' }]);
});

test('install twice gives one handler', () => {
  const once = rewrite({}, 'claude', 'install');
  assert.equal(count(rewrite(once, 'claude', 'install')), 1);
});

test('uninstall removes only Kaido and empty groups', () => {
  const j = { hooks: { PermissionRequest: [{ hooks: [other, rewrite({}, 'claude', 'install').hooks.PermissionRequest[0].hooks[0]] }, { hooks: [rewrite({}, 'claude', 'install').hooks.PermissionRequest[0].hooks[0]] }], Stop: [{ hooks: [other] }] } };
  const out = rewrite(j, 'claude', 'uninstall');
  assert.deepEqual(out.hooks.PermissionRequest, [{ hooks: [other] }]);
  assert.deepEqual(out.hooks.Stop, j.hooks.Stop);
});

test('uninstall without Kaido is a no-op', () => {
  const j = { hooks: { PermissionRequest: [{ hooks: [other] }] }, x: 1 };
  assert.deepEqual(rewrite(j, 'claude', 'uninstall'), j);
});

const cli = (...a) => spawnSync(process.execPath, [script, ...a], { encoding: 'utf8' });

test('CLI creates missing files', () => {
  const d = mkdtempSync(join(tmpdir(), 'kaido-'));
  const [c, x] = [join(d, 'settings.json'), join(d, 'hooks.json')];
  assert.equal(cli('install', c, x).status, 0);
  assert.equal(count(JSON.parse(readFileSync(c, 'utf8'))), 1);
  assert.equal(count(JSON.parse(readFileSync(x, 'utf8'))), 1);
});

test('CLI leaves malformed JSON untouched', () => {
  const d = mkdtempSync(join(tmpdir(), 'kaido-'));
  const [c, x] = [join(d, 's.json'), join(d, 'h.json')];
  writeFileSync(c, '{ kapot');
  writeFileSync(x, '{}');
  const r = cli('install', c, x);
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /not valid JSON/);
  assert.equal(readFileSync(c, 'utf8'), '{ kapot');
  assert.equal(readFileSync(x, 'utf8'), '{}');
  assert.ok(!existsSync(`${c}.kaido-bak`) && !existsSync(`${x}.kaido-bak`));
});

test('CLI backs up an existing file', () => {
  const d = mkdtempSync(join(tmpdir(), 'kaido-'));
  const [c, x] = [join(d, 's.json'), join(d, 'h.json')];
  writeFileSync(c, '{"a":1}');
  assert.equal(cli('install', c, x).status, 0);
  assert.equal(readFileSync(`${c}.kaido-bak`, 'utf8'), '{"a":1}');
});

test('CLI skips an agent whose folder is missing', () => {
  const d = mkdtempSync(join(tmpdir(), 'kaido-'));
  const [c, x] = [join(d, 's.json'), join(d, 'no-codex', 'hooks.json')];
  const r = cli('install', c, x);
  assert.equal(r.status, 0);
  assert.match(r.stdout, /skipped/);
  assert.ok(existsSync(c) && !existsSync(join(d, 'no-codex')));
});

test('CLI uninstall without Kaido leaves bytes alone and makes no backup', () => {
  const d = mkdtempSync(join(tmpdir(), 'kaido-'));
  const [c, x] = [join(d, 's.json'), join(d, 'h.json')];
  const text = '{"a":   1}';
  writeFileSync(c, text);
  writeFileSync(x, text);
  const r = cli('uninstall', c, x);
  assert.equal(r.status, 0);
  assert.match(r.stdout, /nothing to do/);
  assert.equal(readFileSync(c, 'utf8'), text);
  assert.ok(!existsSync(`${c}.kaido-bak`) && !existsSync(`${x}.kaido-bak`));
});

// Symlinks need extra rights on Windows; the case it guards (dotfiles linked from a repo) is mostly Mac/Linux.
test('CLI works through a symlink and keeps a symlinked settings file and its mode', { skip: process.platform === 'win32' }, () => {
  const d = mkdtempSync(join(tmpdir(), 'kaido-'));
  const link = join(d, 'link.mjs');
  symlinkSync(script, link);
  mkdirSync(join(d, 'cfg'));
  const [c, x] = [join(d, 'cfg', 's.json'), join(d, 'cfg', 'h.json')];
  const real = join(d, 'real.json');
  writeFileSync(real, '{}\n'); chmodSync(real, 0o600); symlinkSync(real, c);
  const r = spawnSync(process.execPath, [link, 'install', c, x], { encoding: 'utf8' });
  assert.equal(r.status, 0);
  assert.match(r.stdout, /install:/);
  assert.equal(count(JSON.parse(readFileSync(c, 'utf8'))), 1);
  assert.ok(lstatSync(c).isSymbolicLink());
  assert.equal(statSync(real).mode & 0o777, 0o600);
});
