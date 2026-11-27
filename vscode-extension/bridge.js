const fs = require('node:fs');
const net = require('node:net');
const os = require('node:os');
const path = require('node:path');

function pipePath(id, platform = process.platform, tmp = os.tmpdir()) {
  return platform === 'win32'
    ? `\\\\.\\pipe\\kaido-vscode-${id}`
    : path.posix.join(tmp, `kaido-vscode-${id}.sock`);
}

function parseRequest(line) {
  try {
    const request = JSON.parse(line);
    if (request === null || typeof request !== 'object' || Array.isArray(request)
      || request.v !== 1 || !Array.isArray(request.show)
      || request.show.length < 1 || request.show.length > 64
      || !request.show.every(pid => Number.isInteger(pid) && pid > 0)) {
      return null;
    }
    return request.show;
  } catch {
    return null;
  }
}

function pick(terminalPids, show) {
  return terminalPids.findIndex(pid => show.includes(pid));
}

function serve(path, onShow) {
  const server = net.createServer(socket => {
    let buffered = Buffer.alloc(0);
    let handled = false;
    // This deadline is absolute: incoming fragments do not reset it.
    const deadline = setTimeout(() => socket.destroy(), 2000);
    socket.on('error', () => socket.destroy());
    socket.on('close', () => clearTimeout(deadline));

    const reply = value => {
      if (!socket.destroyed && !socket.writableEnded) {
        socket.end(JSON.stringify(value) + '\n');
      }
    };

    socket.on('data', chunk => {
      if (handled) return;
      const newline = chunk.indexOf(10);
      const length = newline === -1 ? chunk.length : newline;
      if (buffered.length + length > 4096) {
        handled = true;
        clearTimeout(deadline);
        socket.destroy();
        return;
      }
      buffered = Buffer.concat([buffered, chunk.subarray(0, length)]);
      if (newline === -1) return;

      handled = true;
      clearTimeout(deadline);
      const pids = parseRequest(buffered.toString('utf8'));
      buffered = null;
      if (pids === null) {
        reply({ ok: false });
        return;
      }
      Promise.resolve().then(() => onShow(pids)).then(reply).catch(() => reply({ ok: false }));
    });
  });
  // A crashed host leaves its socket file behind and listen() would fail with EADDRINUSE.
  if (process.platform !== 'win32') fs.rmSync(path, { force: true });
  server.listen(path);
  return server;
}

module.exports = { pipePath, parseRequest, pick, serve };
