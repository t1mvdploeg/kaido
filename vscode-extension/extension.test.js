const test = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const { readFileSync } = require('node:fs');
const net = require('node:net');
const vm = require('node:vm');
const bridge = require('./bridge');

// Replace only the host boundaries; execute both extension and bridge code.
function host(t, terminals = [], listenError) {
  let connection;
  const server = new EventEmitter();
  server.closeCount = 0;
  server.listen = path => {
    if (listenError) throw listenError;
    server.path = path;
  };
  server.close = () => { server.closeCount += 1; };
  t.mock.method(net, 'createServer', handler => {
    connection = handler;
    return server;
  });
  const vscode = { window: { terminals }, workspace: { name: 'harbor-tool' } };
  const errors = [];
  const context = { subscriptions: [] };
  const module = { exports: {} };
  vm.runInNewContext(readFileSync(require.resolve('./extension'), 'utf8'), {
    module,
    require: name => {
      if (name === 'vscode') return vscode;
      if (name === './bridge') return bridge;
      throw new Error(`Unexpected module: ${name}`);
    },
    process: { pid: 42 },
    console: { error: (...args) => errors.push(args) },
    setTimeout,
    clearTimeout,
  }, { filename: 'extension.js' });
  module.exports.activate(context);
  t.after(() => module.exports.deactivate());

  function send(data, connected = () => {}) {
    const socket = new EventEmitter();
    socket.destroyed = false;
    socket.writableEnded = false;
    return new Promise(resolve => {
      socket.destroy = () => {
        socket.destroyed = true;
        socket.emit('close');
        resolve('');
      };
      socket.end = line => {
        socket.writableEnded = true;
        socket.emit('close');
        resolve(line);
      };
      connection(socket);
      socket.emit('data', Buffer.from(data));
      connected(socket);
    });
  }
  return { server, vscode, errors, context, extension: module.exports, send };
}

test('focuses the first matching terminal and reports the workspace', async t => {
  const shown = [];
  const terminals = [10, 30].map(pid => ({
    processId: Promise.resolve(pid),
    show: preserveFocus => shown.push([pid, preserveFocus]),
  }));
  const h = host(t, terminals);
  assert.equal(h.server.path, bridge.pipePath(42));
  assert.equal(await h.send('{"v":1,"show":[30,10]}\n'), '{"ok":true,"root":"harbor-tool"}\n');
  assert.deepEqual(shown, [[10, false]]);
  assert.equal(await h.send('{"v":1,"show":[99]}\n'), '{"ok":false}\n');
  assert.equal(shown.length, 1);
  h.vscode.workspace.name = undefined;
  assert.equal(await h.send('{"v":1,"show":[30]}\n'), '{"ok":true,"root":null}\n');
  h.context.subscriptions[0].dispose();
  h.extension.deactivate();
  assert.equal(h.server.closeCount, 1);
});

test('bounds terminal lookups concurrently and tolerates unavailable process ids', async t => {
  const shown = [];
  const h = host(t, [
    { processId: new Promise(() => {}) },
    { processId: new Promise(() => {}) },
    { get processId() { throw new Error('Terminal closed'); } },
    { get processId() { return Promise.reject(new Error('Process unavailable')); } },
    { processId: Promise.resolve(77), show: focus => shown.push(focus) },
  ]);
  const started = Date.now();
  assert.equal(await h.send('{"v":1,"show":[77]}\n'), '{"ok":true,"root":"harbor-tool"}\n');
  const elapsed = Date.now() - started;
  assert.ok(elapsed >= 450 && elapsed < 950, `Concurrent lookup took ${elapsed} ms`);
  assert.deepEqual(shown, [false]);
});

test('rejects bad input and recovers after a terminal show failure', async t => {
  let shows = 0;
  const h = host(t, [{ processId: Promise.resolve(7), show: () => {
    shows += 1;
    if (shows === 1) throw new Error('Terminal disposed');
  } }]);
  assert.equal(await h.send('nope\n'), '{"ok":false}\n');
  assert.equal(await h.send('é'.repeat(2049)), '');
  assert.equal(await h.send('x'.repeat(5000) + '\n'), '');
  assert.equal(shows, 0);
  assert.equal(await h.send('{"v":1,"show":[7]}\n'), '{"ok":false}\n');
  const success = '{"ok":true,"root":"harbor-tool"}\n';
  assert.equal(await h.send('{"v":1,"show":[7]}'.padEnd(4096) + '\n'), success);
  assert.equal(await h.send('{"v":1,"show":[7]}'.padEnd(4097) + '\n'), '');
  assert.equal(await h.send('{"v":1,"show":[7]}\n{"v":1,"show":[7]}\n'), success);
  assert.equal(shows, 3);
  assert.equal(await h.send('{"v":1,', socket => {
    socket.emit('data', Buffer.from('"show":[7]}\n'));
  }), success);
});

test('closes incomplete requests at an absolute two-second deadline', { timeout: 5000 }, async t => {
  const h = host(t);
  const started = Date.now();
  assert.equal(await h.send('{', socket => {
    const fragment = setTimeout(() => socket.emit('data', Buffer.from('"v":')), 1100);
    socket.on('close', () => clearTimeout(fragment));
  }), '');
  const elapsed = Date.now() - started;
  assert.ok(elapsed >= 1800 && elapsed < 2900, `Request deadline took ${elapsed} ms`);
  assert.equal(await h.send('{"v":1,"show":[7]}\n'), '{"ok":false}\n');
});

test('logs asynchronous listen errors once', t => {
  const h = host(t);
  h.server.emit('error', new Error('Address unavailable'));
  h.server.emit('error', new Error('Address still unavailable'));
  assert.equal(h.errors.length, 1);
});

test('logs a synchronous listen failure once', t => {
  const h = host(t, [], new Error('Invalid address'));
  assert.equal(h.errors.length, 1);
  assert.equal(h.context.subscriptions.length, 0);
});
