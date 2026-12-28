// Runs Auren once with a throwaway profile, for tests that look at it from a server's end.
import { spawn, execFile } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

export const sleep = (time) => new Promise((done) => setTimeout(done, time));

export const profile = () => mkdtempSync(join(tmpdir(), 'auren-test-'));

/// Opens one page with these Shield settings, waits until `over` says so, and closes the window as its button does.
export async function visit(exe, data, url, shield, over) {
  const settings = join(data, 'Shield', 'shield.json');
  mkdirSync(join(data, 'Shield'), { recursive: true });
  writeFileSync(settings, JSON.stringify({ version: 1, refresh: false, ...shield }));
  const workspaces = [{ name: 'Test', active: 0, tabs: [{ url }] }];
  writeFileSync(join(data, 'session.json'), JSON.stringify({ version: 1, active: 0, workspaces }));
  const app = spawn(exe, [], { env: { ...process.env, AUREN_DATA: data }, stdio: 'ignore' });
  const gone = new Promise((done) => app.on('exit', done));
  for (let waited = 0; !over() && waited < 45_000; waited += 200) await sleep(200);
  execFile('taskkill', ['/pid', String(app.pid)], () => {});
  const code = await Promise.race([gone, sleep(12_000).then(() => 'none, it had to be stopped')]);
  if (app.exitCode === null) app.kill();
  return { code, counts: JSON.parse(readFileSync(settings)).counts };
}

/// Removes the profile once the engine's processes have let go of it, a little after the window is gone.
export async function discard(data) {
  for (let tries = 0; tries < 20; tries++) {
    await sleep(1000);
    try { return rmSync(data, { recursive: true, force: true }); } catch {}
  }
  console.log('Left behind:', data);
}
