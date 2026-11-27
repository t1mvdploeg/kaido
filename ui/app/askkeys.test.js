// node --test: askkeys.js is a browser script, so it runs here in a bare context.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const win = {};
vm.runInNewContext(readFileSync(new URL('./askkeys.js', import.meta.url), 'utf8'), { window: win });
const ask = win.KaidoAskKeys;

test('A/D/O work on a fresh press', () => {
  assert.equal(ask.press('a', false, 0, 1000), 'a');
  assert.equal(ask.press('d', false, null, 1000), 'd');
  assert.equal(ask.press('o', false, 0, 1000), 'o');
});
test('other keys are not ours', () => assert.equal(ask.press('x', false, null, 0), null));
test('key repeat is ignored', () => {
  for (const k of ['a', 'd', 'o']) assert.equal(ask.press(k, true, 0, 99999), 'ignore');
});
test('a question that just showed cannot be approved or denied yet, but can be opened', () => {
  assert.equal(ask.press('a', false, 1000, 1000 + ask.MIN_AGE - 1), 'ignore');
  assert.equal(ask.press('d', false, 1000, 1000 + ask.MIN_AGE - 1), 'ignore');
  assert.equal(ask.press('o', false, 1000, 1001), 'o');
  assert.equal(ask.press('a', false, 1000, 1000 + ask.MIN_AGE), 'a');
});
test('a question that just became the target waits, even when it was already in the list', () => {
  const t = ask.tracker();
  t.see(1, 100); // X is the target
  t.see(2, 5000); // Y moves up at 5000
  assert.equal(t.at, 5000);
  assert.equal(ask.press('a', false, t.at, 5000 + 100), 'ignore');
  assert.equal(ask.press('a', false, t.at, 5000 + ask.MIN_AGE), 'a');
  t.see(2, 6000); // same question again: the time stays
  assert.equal(t.at, 5000);
  t.see(null, 7000);
  assert.equal(t.at, null);
});

test('rotate_moves_through_the_queue', () => {
  assert.equal(ask.rotate([101, 102, 103], 101, 1), 102);
  assert.equal(ask.rotate([101, 102, 103], 103, 1), 101);
  assert.equal(ask.rotate([101, 102, 103], 101, -1), 103);
});
test('rotate_falls_back_to_the_first', () => {
  assert.equal(ask.rotate([102, 103], 101, 1), 102);
  assert.equal(ask.rotate([], 101, 1), null);
});
