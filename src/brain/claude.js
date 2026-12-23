import { Problem } from './problem.js';

// No settings files, because a hook from one could approve an action unseen, and one from the
// work folder would run without a question.
const ARGS =
  '-p --input-format stream-json --output-format stream-json --verbose --permission-mode default ' +
  '--permission-prompt-tool stdio --setting-sources= --disallowedTools AskUserQuestion';

const parse = (line) => {
  try {
    return JSON.parse(line);
  } catch {
    return {};
  }
};

// Keys travel in the environment, and the file next to the work only names them.
function toolbox(tools) {
  const env = {};
  const servers = tools.map((tool, i) => {
    if (tool.command) {
      const own = Object.entries(tool.env).map(([name, value], n) => {
        const kept = `GOOSE_TOOL_ENV_${i}_${n}`;
        env[kept] = value;
        return [name, `\${${kept}}`];
      });
      return [tool.name, { command: tool.command, args: tool.args, env: Object.fromEntries(own) }];
    }
    const headers = {};
    if (tool.key) {
      env[`GOOSE_TOOL_KEY_${i}`] = tool.key;
      headers.Authorization = `Bearer \${GOOSE_TOOL_KEY_${i}}`;
    }
    return [tool.name, { type: 'http', url: tool.address, headers }];
  });
  return { env, file: JSON.stringify({ mcpServers: Object.fromEntries(servers) }) };
}

export const claude = {
  async work({ brain, ask, tools, prompt, place, host, ui, onStop }) {
    await host.write(`${place.dir}/.goose-system.md`, place.about);
    let line = `${brain.command} ${ARGS} --append-system-prompt-file .goose-system.md`;
    const { env, file } = toolbox(tools);
    if (tools.length) {
      await host.write(`${place.dir}/.goose-mcp.json`, file);
      line += ' --mcp-config .goose-mcp.json';
    }

    return new Promise((resolve, reject) => {
      let agent;
      let heard = false;
      const send = (message) => agent.send(JSON.stringify(message));
      const reply = (id, response) => send({ type: 'control_response', response: { subtype: 'success', request_id: id, response } });

      const permit = async ({ request_id: id, request }) => {
        const ok = await ui.confirm(request.tool_use_id, { tool: request.tool_name, input: request.input });
        reply(id, ok ? { behavior: 'allow', updatedInput: request.input } : { behavior: 'deny', message: 'The user declined this action. Do not try it another way.' });
      };

      const onLine = (text) => {
        heard = true;
        const m = parse(text);
        const content = Array.isArray(m.message?.content) ? m.message.content : [];
        if (m.type === 'assistant') {
          for (const c of content) {
            if (c.type === 'tool_use') ui.step(c.id, { tool: c.name, input: c.input });
            if (c.type === 'text' && c.text.trim()) ui.say(c.text.trim());
          }
        } else if (m.type === 'user') {
          for (const c of content) if (c.type === 'tool_result') ui.stepDone(c.tool_use_id, { failed: Boolean(c.is_error) });
        } else if (m.type === 'control_request' && m.request?.subtype === 'can_use_tool') {
          permit(m);
        } else if (m.type === 'control_request' && m.request?.subtype === 'hook_callback') {
          reply(m.request_id, { hookSpecificOutput: { hookEventName: 'PreToolUse', permissionDecision: 'ask' } });
        } else if (m.type === 'result') {
          agent.close();
          if (m.is_error) reject(new Problem('said', { text: m.result ?? '' }));
          else resolve(m.result ?? '');
        }
      };

      const exit = () => reject(new Problem(heard ? 'ended' : 'notHere', { command: brain.command }));
      host.spawn({ line, env, dir: place.dir }, { line: onLine, exit }).then((started) => {
        agent = started;
        onStop(() => agent.stop());
        // Reading inside the work folder passes without a question unless a hook asks for one.
        const hooks = ask === 'always' ? { PreToolUse: [{ matcher: null, hookCallbackIds: ['ask'] }] } : undefined;
        send({ type: 'control_request', request_id: 'init', request: { subtype: 'initialize', hooks } });
        send({ type: 'user', message: { role: 'user', content: prompt } });
      }, reject);
    });
  },

  greet: ({ brain, place, host, onStop }) =>
    new Promise((resolve, reject) => {
      const onLine = (text) => parse(text).type === 'control_response' && resolve('');
      const exit = () => reject(new Problem('notHere', { command: brain.command }));
      host.spawn({ line: `${brain.command} ${ARGS}`, dir: place.dir }, { line: onLine, exit }).then((agent) => {
        onStop(() => agent.stop());
        agent.send(JSON.stringify({ type: 'control_request', request_id: 'init', request: { subtype: 'initialize' } }));
      }, reject);
    }),
};
