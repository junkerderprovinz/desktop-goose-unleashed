// The desktop, as src/brain/index.js wants it. src-tauri/src/host.rs does the work.
const invoke = (...args) => window.__TAURI__.core.invoke(...args);

const running = new Map();

// The settings window hears the programs of the overlay as well, and the other way round.
function hear({ run, kind, text, code }) {
  const on = running.get(run);
  if (!on) return;
  if (kind === 'exit') {
    running.delete(run);
    on.exit(code);
  } else if (kind === 'err') (on.err ?? console.warn)(text);
  else on.line(text);
}
let listening;

export const host = {
  prepare: (folder) => invoke('prepare', { folder }),
  async spawn({ line, dir, env = {}, shell = false }, on) {
    listening ??= window.__TAURI__.event.listen('program', ({ payload }) => hear(payload));
    await listening;
    const run = crypto.randomUUID();
    running.set(run, on);
    await invoke('program_start', { run, line, dir, env, shell });
    return {
      send: (text) => invoke('program_send', { run, text }).catch(() => {}),
      close: () => invoke('program_close', { run }),
      stop: () => {
        running.delete(run);
        return invoke('program_stop', { run });
      },
    };
  },
  request: ({ url, method, headers = {}, body = null }) => invoke('request', { url, method, headers, body }),
  read: (path) => invoke('read_text', { path }),
  write: (path, text) => invoke('write_text', { path, text }),
  list: (path) => invoke('list_folder', { path }),
  real: (path) => invoke('real_path', { path }),
  secret: (id) => invoke('secret_get', { id: String(id) }),
};

export const keep = (id, value) => invoke('secret_set', { id: String(id), value });
