// Paths come from agents on any system, so both kinds of slash count.
function parts(path) {
  const out = [];
  for (const part of path.split(/[\\/]+/)) {
    if (part === '..') out.pop();
    else if (part && part !== '.') out.push(part);
  }
  return out;
}

const absolute = (path) => /^([\\/]|[a-z]:)/i.test(path);

export const resolve = (dir, path) => (absolute(path) ? path : `${dir}/${path}`);

export function inside(dir, path) {
  const [home, at] = [parts(dir), parts(resolve(dir, path))];
  const same = /^[a-z]:/i.test(dir) ? (a, b) => a?.toLowerCase() === b.toLowerCase() : (a, b) => a === b;
  return home.every((part, i) => same(at[i], part));
}

// Whether a path is still inside once every link on the way is followed.
export async function stays(host, dir, path) {
  if (!inside(dir, path)) return false;
  const [home, at] = await Promise.all([host.real(dir), host.real(resolve(dir, path))]);
  return !at || inside(home, at);
}

// Splits a command line the way a shell would, so far as quotes go.
export function words(line) {
  return [...line.matchAll(/(?:"([^"]*)"|'([^']*)'|[^\s"']+)+/g)].map(([whole]) => whole.replace(/"([^"]*)"|'([^']*)'/g, '$1$2'));
}
