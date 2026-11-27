const test = require('node:test');
const assert = require('node:assert/strict');
const net = require('node:net');
const { once } = require('node:events');
const { pipePath, parseRequest, pick, serve } = require('./bridge');

test('parses only well-formed requests', () => {
  assert.deepEqual(parseRequest('{"v":1,"show":[4711,3840]}'), [4711, 3840]);
  assert.equal(parseRequest(JSON.stringify({ v: 1, show: Array(64).fill(1) })).length, 64);
  for (const line of [
    'nope', 'null', '[]', '1', '"request"',
    '{"v":2,"show":[1]}', '{"v":"1","show":[1]}', '{"v":1}',
    '{"v":1,"show":[]}', '{"v":1,"show":["1"]}',
    '{"v":1,"show":[-1]}', '{"v":1,"show":[0]}',
    '{"v":1,"show":[1.5]}', '{"v":1,"show":[null]}',
    '{"v":1,"show":[true]}', '{"v":1,"show":[1e400]}',
    '{"v":1,"show":{}}', JSON.stringify({ v: 1, show: Array(65).fill(1) }),
  ]) {
    assert.equal(parseRequest(line), null, line);
  }
});

test('picks the terminal by pid', () => {
  assert.equal(pick([10, undefined, 30], [99, 30]), 2);
  assert.equal(pick([10], [99]), -1);
  assert.equal(pick([], [1]), -1);
  assert.equal(pick([10, 30, 10], [30, 10]), 0);
});

test('names the pipe', () => {
  assert.equal(pipePath(42, 'win32'), '\\\\.\\pipe\\kaido-vscode-42');
  assert.equal(pipePath(42, 'darwin', '/tmp'), '/tmp/kaido-vscode-42.sock');
  assert.equal(pipePath(42, 'linux', '/tmp'), '/tmp/kaido-vscode-42.sock');
});

function exchange(path, send) {
  return new Promise((resolve, reject) => {
    const client = net.createConnection(path);
    const chunks = [];
    const timer = setTimeout(() => client.destroy(new Error('Test client timed out')), 5000);
    client.on('data', chunk => chunks.push(chunk));
    client.on('error', reject);
    client.on('connect', () => send(client));
    client.on('close', () => {
      clearTimeout(timer);
      resolve(Buffer.concat(chunks).toString('utf8'));
    });
  });
}

test('answers over a real pipe', { timeout: 15000 }, async t => {
  const calls = [];
  const path = pipePath(`test-${process.pid}`);
  const server = serve(path, pids => {
    calls.push(pids);
    if (pids.includes(8)) throw new Error('Terminal lookup failed');
    if (pids.includes(9)) return Promise.reject(new Error('Terminal lookup rejected'));
    return Promise.resolve({ ok: pids.includes(7), root: 'harbor-tool' });
  });
  t.after(() => new Promise((resolve, reject) => {
    server.close(error => error ? reject(error) : resolve());
  }));
  await once(server, 'listening');

  const request = line => exchange(path, client => client.write(line));
  const success = '{"ok":true,"root":"harbor-tool"}\n';
  assert.equal(await request('{"v":1,"show":[7]}\n'), success);
  assert.deepEqual(calls, [[7]]);
  assert.equal(await request('nope\n'), '{"ok":false}\n');
  assert.equal(calls.length, 1);
  assert.equal(await request('{"v":1,"show":[8]}\n'), '{"ok":false}\n');
  assert.equal(await request('{"v":1,"show":[9]}\n'), '{"ok":false}\n');
  assert.equal(await request('x'.repeat(5000)), '');
  assert.equal(await request('x'.repeat(5000) + '\n'), '');
  assert.equal(await request('é'.repeat(2049)), '');
  assert.equal(await request('{"v":1,"show":[7]}'.padEnd(4096) + '\n'), success);
  assert.equal(await request('{"v":1,"show":[7]}'.padEnd(4097) + '\n'), '');

  assert.equal(await exchange(path, client => {
    client.write('{"v":1,');
    setTimeout(() => client.write('"show":[7]}\n'), 20);
  }), success);
  assert.equal(await request('{"v":1,"show":[7]}\n{"v":1,"show":[8]}\n'), success);
  assert.deepEqual(calls.at(-1), [7]);

  const started = Date.now();
  assert.equal(await exchange(path, client => {
    client.write('{');
    const fragment = setTimeout(() => client.write('"v":'), 1100);
    client.on('close', () => clearTimeout(fragment));
  }), '');
  assert.ok(Date.now() - started >= 1800, 'The request deadline must not fire early');
  assert.ok(Date.now() - started < 2900, 'Fragments must not extend the request deadline');

  await new Promise((resolve, reject) => {
    const client = net.createConnection(path);
    client.on('error', reject);
    client.on('connect', () => {
      client.write('{');
      client.destroy();
    });
    client.on('close', resolve);
  });
  assert.equal(await request('{"v":1,"show":[7]}\n'), success);
});

test('replaces a stale socket file left by an earlier run', { skip: process.platform === 'win32' }, async t => {
  const path = pipePath(`stale-${process.pid}`);
  require('node:fs').writeFileSync(path, '');
  const server = serve(path, () => ({ ok: true }));
  t.after(() => new Promise(resolve => server.close(() => resolve())));
  await once(server, 'listening');
});
