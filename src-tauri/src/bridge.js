// Gives the unchanged interface the same window.native API that Electron's preload.js provided.
(() => {
  const { core, event } = window.__TAURI__;
  let cb = () => {};
  // One queue keeps engine commands in order, and nothing is sent before the listener exists.
  let queue = event.listen('sf:line', e => cb(e.payload[0], e.payload[1]));
  const call = (cmd, args) => (queue = queue.catch(() => {}).then(() => core.invoke(cmd, args)));
  window.native = {
    quit: () => core.invoke('quit'),
    chesscom: path => core.invoke('chesscom', { path: String(path) }),
    explorer: (url, token) => core.invoke('explorer', { url, token }),
    classify: game => core.invoke('classify', { game }),
    engineStart: id => { call('engine_start', { id }); },
    engineSend: (id, command) => { call('engine_send', { id, command }); },
    engineStop: id => { call('engine_stop', { id }); },
    onEngine: f => { cb = f; },
  };
})();
