// JSON-RPC 2.0, one message per line, for agents and tool servers on stdin and stdout.
export class RpcError extends Error {
  constructor({ code, message, data }) {
    super(typeof data?.details === 'string' ? data.details : message);
    this.code = code;
  }
}

export function rpc(send, { onCall = () => undefined, onNote = () => {} } = {}) {
  const waiting = new Map();
  let next = 1;
  let broken = null;
  const write = (message) => send(JSON.stringify({ jsonrpc: '2.0', ...message }));

  async function answer({ id, method, params }) {
    try {
      const result = await onCall(method, params);
      if (result === undefined) write({ id, error: { code: -32601, message: `Method not found: ${method}` } });
      else write({ id, result });
    } catch (e) {
      write({ id, error: { code: -32603, message: e.message } });
    }
  }

  return {
    call(method, params) {
      if (broken) return Promise.reject(broken);
      const id = next++;
      write({ id, method, params });
      return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
    },
    note: (method, params) => write({ method, params }),
    line(text) {
      let m;
      try {
        m = JSON.parse(text);
      } catch {
        return; // Some agents print a banner before they start talking.
      }
      if (m?.method) return m.id === undefined ? onNote(m.method, m.params) : answer(m);
      const call = waiting.get(m?.id);
      if (!call) return;
      waiting.delete(m.id);
      if (m.error) call.reject(new RpcError(m.error));
      else call.resolve(m.result);
    },
    fail(error) {
      broken = error;
      waiting.forEach(({ reject }) => reject(error));
      waiting.clear();
    },
  };
}
