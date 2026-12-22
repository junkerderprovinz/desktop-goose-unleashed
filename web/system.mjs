import { existsSync, readFileSync, statfsSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

// Tools worth telling the agent about, so it reaches for what is installed instead of guessing.
const TOOLS = ['bash', 'sh', 'pwsh', 'apt', 'apk', 'dnf', 'pacman', 'brew', 'git', 'node', 'npm', 'python3', 'pip3', 'docker', 'podman', 'kubectl', 'systemctl', 'ssh', 'rsync', 'curl', 'wget', 'ffmpeg', 'zfs', 'btrfs', 'smartctl'];

const read = (file) => {
  try {
    return readFileSync(file, 'utf8');
  } catch {
    return '';
  }
};

const onPath = (tool) =>
  (process.env.PATH ?? '').split(path.delimiter).some((dir) => ['', '.exe', '.cmd'].some((ext) => existsSync(path.join(dir, tool + ext))));

function systemName() {
  if (process.platform === 'win32') return `Windows ${os.release()}`;
  if (process.platform === 'darwin') return `macOS ${os.release()}`;
  const pretty = read('/etc/os-release').match(/^PRETTY_NAME="?([^"\n]*)/m)?.[1] ?? 'Linux';
  const unraid = read('/etc/unraid-version').match(/version="?([^"\n]*)/)?.[1];
  return unraid ? `Unraid ${unraid} (${pretty})` : pretty;
}

function container() {
  if (existsSync('/.dockerenv') || /docker|containerd|kubepods/.test(read('/proc/1/cgroup'))) return 'Docker';
  if (existsSync('/run/.containerenv')) return 'Podman';
  return '';
}

// Free space per file system, each named once by the first of the folders that lives on it.
function disks() {
  const seen = new Set();
  return [process.platform === 'win32' ? 'C:\\' : '/', '/mnt/user', '/mnt/cache', os.homedir()].flatMap((dir) => {
    try {
      const { bavail, blocks, bsize } = statfsSync(dir);
      if (seen.has(blocks)) return [];
      seen.add(blocks);
      const gb = (n) => Math.round((n * bsize) / 1e9);
      return [`${dir} ${gb(bavail)} of ${gb(blocks)} GB free`];
    } catch {
      return [];
    }
  });
}

/** Describes the machine the agent works on, in the words it reads before every task. */
export function describe(work) {
  const boxed = container();
  const lines = [
    'You are a helper on a server, and the user gives you tasks from a web page. The user approves every action, so you may work anywhere you can reach, not only in the work folder. Prefer the native tools of this system and say plainly what a command will change.',
    '',
    '## This machine',
    `- System: ${systemName()}`,
    `- Architecture: ${os.arch()}, ${os.cpus().length} CPU threads, ${Math.round(os.totalmem() / 1e9)} GB memory`,
    `- Host name: ${os.hostname()}`,
    `- User: ${os.userInfo().username}`,
    `- Work folder: ${work}`,
    `- Disks: ${disks().join(', ') || 'unknown'}`,
    `- Installed tools: ${TOOLS.filter(onPath).join(', ')}`,
  ];
  if (boxed) {
    const socket = existsSync('/var/run/docker.sock');
    lines.push(
      `- You run inside a ${boxed} container and see only the container, not the host.` +
        (socket ? ' The Docker socket is mounted, so `docker` reaches the host and its other containers.' : ' Nothing of the host is mounted beyond what the container was given.'),
    );
  }
  return `${lines.join('\n')}\n`;
}

