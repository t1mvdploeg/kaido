// node --test: render.js is a browser script, so it runs here in a bare context.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const w = {};
vm.runInNewContext(readFileSync(new URL('./render.js', import.meta.url), 'utf8'), { window: w, document: { createElement: () => ({ getContext: () => ({}) }) } });
const R = w.KaidoRender;

test('a session keeps its look', () => assert.deepEqual(R.traits('harbor-tool', '101-5'), R.traits('harbor-tool', '101-5')));
test('sessions of one project get different looks', () => {
  const seen = new Set(Array.from({ length: 20 }, (_, i) => JSON.stringify(R.traits('harbor-tool', `${i}-1`))));
  assert.ok(seen.size > 1);
});
test('a pinned look wins for every session', () => {
  R.setWardrobe({ 'harbor-tool': { accessory: 'cap', color: '#e5534b' } });
  assert.deepEqual({ ...R.traits('harbor-tool', '9-9') }, { accessory: 'cap', color: '#e5534b' });
  R.setWardrobe({});
  assert.notDeepEqual([0, 1, 2, 3].map(i => R.traits('harbor-tool', `${i}-9`)), Array(4).fill({ accessory: 'cap', color: '#e5534b' }));
});
test('without a session the figure is neutral', () => {
  assert.equal(R.traits('x').accessory, 'none');
  assert.equal(R.traits('x', undefined).color, R.COLORS[0]);
  R.setWardrobe({ x: { accessory: 'bow', color: '#9b5ae8' } });
  assert.deepEqual({ ...R.traits('x') }, { accessory: 'bow', color: '#9b5ae8' });
  R.setWardrobe({});
});
test('newestLook picks the newest session of the project', () => {
  const ss = [{ project: 'a', started_ms: 1, look: '1-1' }, { project: 'a', started_ms: 5, look: '2-5' }, { project: 'b', started_ms: 9, look: '3-9' }];
  assert.equal(R.newestLook('a', ss), '2-5');
  assert.equal(R.newestLook('c', ss), null);
});
