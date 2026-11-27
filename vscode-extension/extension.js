const vscode = require('vscode');
const { pipePath, pick, serve } = require('./bridge');

let disposeServer;

function terminalPid(terminal) {
  return new Promise(resolve => {
    const deadline = setTimeout(() => resolve(undefined), 500);
    Promise.resolve().then(() => terminal.processId).then(
      pid => {
        clearTimeout(deadline);
        resolve(pid);
      },
      () => {
        clearTimeout(deadline);
        resolve(undefined);
      },
    );
  });
}

function activate(context) {
  let logged = false;
  const logError = error => {
    if (!logged) {
      logged = true;
      console.error('Kaido terminal bridge could not listen:', error);
    }
  };

  try {
    const server = serve(pipePath(process.pid), async pids => {
      const terminals = [...vscode.window.terminals];
      const terminalPids = await Promise.all(terminals.map(terminalPid));
      const index = pick(terminalPids, pids);
      if (index === -1) return { ok: false };
      terminals[index].show(false);
      return { ok: true, root: vscode.workspace.name ?? null };
    });
    server.on('error', logError);
    let disposed = false;
    disposeServer = () => {
      if (disposed) return;
      disposed = true;
      server.close();
    };
    context.subscriptions.push({ dispose: disposeServer });
  } catch (error) {
    logError(error);
  }
}

function deactivate() {
  disposeServer?.();
  disposeServer = undefined;
}

module.exports = { activate, deactivate };
