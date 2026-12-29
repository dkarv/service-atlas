// Samples the memory of all processes of the app, runs in the probe container that shares its PID namespace.
// Keeps { idle, peak } in MB in FILE: idle is the current value, peak the highest one so far.
import { readFileSync, readdirSync, renameSync, writeFileSync } from 'node:fs';

const FILE = '/dev/shm/memory.json', INTERVAL = 20; // ms, short enough to see processes started per request

const field = (text, name) => Number(text.match(new RegExp(`^${name}:\\s+(\\d+)`, 'm'))?.[1] ?? 0) / 1024;
const read = (pid, file) => {
  try {
    return readFileSync(`/proc/${pid}/${file}`, 'utf8');
  } catch (e) {
    if (e.code === 'ENOENT' || e.code === 'ESRCH') return ''; // the process has just exited
    throw e;
  }
};

let peak = 0;
function sample() {
  // The app is PID 1 and its descendants. Processes of the probe container have no parent in this namespace.
  const app = readdirSync('/proc').filter(pid => /^\d+$/.test(pid)).map(pid => ({ pid, status: read(pid, 'status') }))
    .filter(({ pid, status }) => pid === '1' || /^PPid:\s+[1-9]/m.test(status));
  // RSS counts memory shared by several processes in each of them, PSS splits it between them. A single process
  // keeps RSS: its PSS would be too low if this script maps the same files, like the binary of Node.js.
  const idle = app.length === 1 ? field(app[0].status, 'VmRSS')
    : app.reduce((sum, { pid }) => sum + field(read(pid, 'smaps_rollup'), 'Pss'), 0);
  // The kernel records the exact peak of each process, so samples only matter for the sum of several.
  peak = Math.max(peak, idle, ...app.map(({ status }) => field(status, 'VmHWM')));
  writeFileSync(`${FILE}.new`, JSON.stringify({ idle, peak }));
  renameSync(`${FILE}.new`, FILE);
}
sample();
setInterval(sample, INTERVAL);
