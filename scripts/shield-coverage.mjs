// Which requests Shield stops, seen from the far end: a server on this PC is asked for everything a page can ask for.
//
//   node scripts/shield-coverage.mjs [path of auren.exe]
//
// Runs Auren with a throwaway profile, first with Shield off, then with it on, then for a site it is to leave alone.
// Every name under localhost is this PC, and each counts as a site of its own. Exits with 1 if something differs
// from what docs/SHIELD.md says.
import http from 'node:http';
import { createHash } from 'node:crypto';
import { spawn, execFile } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const exe = resolve(process.argv[2] ?? 'target/debug/auren.exe');
const port = 8793;
const at = (site, path) => `http://${site}.localhost:${port}${path}`;
const RULES = [
  '||ads.localhost^', '@@/c/*-allowed.', '##.ad-slot', '###promo', 'news.localhost##.own-box',
  '/c/*-for-frame.$domain=frame.localhost', '/c/*-for-page.$domain=news.localhost',
];
/// What gets through on purpose or for want of a way to stop it. docs/SHIELD.md gives the reasons.
const PASSES = [
  /-allowed$/, /^(frame|quiet)-for-page$/, /^page-for-frame$/, // by the rules above
  /socket$/, /-shared-/, // the engine does not ask about these
];

// The page and the frames run the same script. Each request carries the name of the probe.
const ask = (who) => `<!doctype html><meta charset=utf-8><title>${who}</title><link rel=icon href=data:,>
${who === 'quiet' ? '<meta name=referrer content=no-referrer>' : ''}
<style>@import url('${at('ads', `/c/${who}-import.css`)}'); i { background: url('${at('ads', `/c/${who}-background.gif`)}') }
@font-face { font-family: Ad; src: url('${at('ads', `/c/${who}-font.woff2`)}') } i { font-family: Ad }</style>
<link rel=stylesheet href="${at('ads', `/c/${who}-style.css`)}">
<link rel=preload as=script href="${at('ads', `/c/${who}-preload.js`)}">
<link rel=prefetch href="${at('ads', `/c/${who}-prefetch.js`)}">
<p id=text>The story, which has to stay <i>and text in a font</i></p>
<div class=ad-slot>By class</div><div id=promo>By id</div><div class=own-box>By a rule for this site</div>
<script src="${at('ads', `/c/${who}-script.js`)}"></script>
<img src="${at('ads', `/c/${who}-image.gif`)}"><img srcset="${at('ads', `/c/${who}-srcset.gif`)} 1x">
<img src="${at('ads', `/c/${who}-allowed.gif`)}"><img src="/go?${who}-moved.gif">
<img src="${at('cdn', `/c/${who}-for-frame.gif`)}"><img src="${at('cdn', `/c/${who}-for-page.gif`)}">
<video src="${at('ads', `/c/${who}-video.mp4`)}" poster="${at('ads', `/c/${who}-poster.gif`)}" preload=auto></video>
<object data="${at('ads', `/c/${who}-object.html`)}"></object><embed src="${at('ads', `/c/${who}-embed.html`)}">
<iframe src="${at('ads', `/c/${who}-iframe.html`)}"></iframe><iframe src="/go?${who}-moved-iframe.html"></iframe>
<iframe srcdoc="<script src='${at('ads', `/c/${who}-srcdoc.js`)}'></script>"></iframe>
${who === 'page' ? `<iframe src="${at('frame', '/frame')}"></iframe>
<iframe referrerpolicy=no-referrer src="${at('frame', '/quiet')}"></iframe>` : ''}
<script>
const url = (name) => '${at('ads', `/c/${who}-`)}' + name;
const calm = (promise) => Promise.resolve(promise).catch(() => {});
calm(fetch(url('fetch.json'))); calm(fetch(url('keepalive.json'), { keepalive: true }));
calm(fetch('/go?${who}-moved-fetch.json')); calm(import(url('module.js')));
const x = new XMLHttpRequest(); x.open('GET', url('xhr.json')); x.send();
new EventSource(url('events.json')); navigator.sendBeacon(url('beacon.json'), 'x');
new WebSocket(url('socket').replace('http', 'ws'));
new Worker('/worker.js?${who}-worker');
new Worker(URL.createObjectURL(new Blob([\`fetch('\${url('blob-worker.json')}')\`], { type: 'text/javascript' })));
if (window.SharedWorker) new SharedWorker('/worker.js?${who}-shared');
</script>`;

const TAIL = `<script>
const shown = (selector) => document.querySelector(selector).offsetHeight > 0;
const later = (time) => new Promise((done) => setTimeout(done, time));
const add = (name) => { const e = document.createElement('div'); e.className = name; e.textContent = 'x'; document.body.append(e); };
(async () => {
  await navigator.serviceWorker.register('/service.js');
  const worker = (await navigator.serviceWorker.ready).active;
  worker.postMessage('go');
  if (!navigator.serviceWorker.controller) await new Promise((done) => { navigator.serviceWorker.oncontrollerchange = done; });
  // The engine lets the very first request of a service worker slip through now and then.
  calm(fetch(url('first.json?-passed'))); await later(500);
  calm(fetch(url('passed.json'))); new Image().src = url('passed-image.gif');
  await later(2500);
  const said = { text: shown('#text'), slot: shown('.ad-slot'), promo: shown('#promo'), own: shown('.own-box') };
  document.querySelectorAll('.ad-slot, .own-box').forEach((e) => e.remove());
  history.pushState({}, '', '/second');
  add('ad-slot'); add('own-box');
  calm(fetch(url('after-push.json')));
  await later(1500);
  Object.assign(said, { slotAfterPush: shown('.ad-slot'), ownAfterPush: shown('.own-box') });
  const cached = document.createElement('script'); cached.src = url('cached.js'); document.body.append(cached);
  await later(700);
  said.cached = !!window.cachedRan;
  await fetch('/report', { method: 'POST', body: JSON.stringify(said) });
})();
</script>`;

let asked = new Set(), told = null;
const types = { js: 'text/javascript', css: 'text/css', gif: 'image/gif', json: 'application/json', html: 'text/html', mp4: 'video/mp4' };
const GIF = Buffer.from('R0lGODlhAQABAIAAAP8AAP///yH5BAAAAAAALAAAAAABAAEAAAICRAEAOw==', 'base64');
const server = http.createServer((request, answer) => {
  const url = new URL(request.url, 'http://x');
  const send = (body, type = 'text/html', cache = 'no-store') => {
    answer.writeHead(200, { 'content-type': type, 'cache-control': cache, 'access-control-allow-origin': '*' });
    answer.end(body);
  };
  const path = url.pathname, name = url.search.slice(1);
  if (path === '/report') {
    let body = '';
    request.on('data', (part) => { body += part; });
    return request.on('end', () => { told = JSON.parse(body); send('ok'); });
  }
  if (path === '/go') { answer.writeHead(302, { location: at('ads', '/c/' + name) }); return answer.end(); }
  if (path === '/worker.js') {
    const inner = name.endsWith('-worker') ? `new Worker('/worker.js?${name}-inner');` : '';
    return send(inner + `fetch('${at('ads', `/c/${name}-fetch.json`)}').catch(() => {});
      try { importScripts('${at('ads', `/c/${name}-import.js`)}'); } catch {}`, types.js);
  }
  if (path === '/service.js') {
    return send(`oninstall = () => skipWaiting(); onactivate = (e) => e.waitUntil(clients.claim());
      onmessage = (e) => e.waitUntil(fetch('${at('ads', '/c/service-fetch.json')}').catch(() => {}));
      onfetch = (e) => { if (e.request.url.includes('-passed')) e.respondWith(fetch(e.request)); };`, types.js);
  }
  if (path === '/frame' || path === '/quiet') return send(ask(path.slice(1)));
  if (path === '/' || path === '/second') return send(ask('page') + TAIL);
  if (!path.startsWith('/c/')) { answer.writeHead(404); return answer.end(); }
  const [probe, kind] = path.slice(3).split('.');
  asked.add(probe);
  if (probe === 'page-cached') return send('window.cachedRan = true', types.js, 'max-age=86400');
  send(kind === 'gif' ? GIF : kind === 'json' ? '{}' : '', types[kind] ?? 'application/octet-stream');
});
server.on('upgrade', (request, socket) => {
  asked.add(request.url.slice(3));
  const key = createHash('sha1').update(request.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11');
  socket.on('error', () => {});
  socket.write(['HTTP/1.1 101 Switching Protocols', 'Upgrade: websocket', 'Connection: Upgrade',
    'Sec-WebSocket-Accept: ' + key.digest('base64'), '', ''].join('\r\n'));
});

const sleep = (time) => new Promise((done) => setTimeout(done, time));
/// Opens the page once, and answers with what arrived, what the page says and how much Shield counted.
async function visit(data, shield) {
  mkdirSync(join(data, 'Shield'), { recursive: true });
  writeFileSync(join(data, 'Shield', 'shield.json'), JSON.stringify({ version: 1, rules: RULES, refresh: false, ...shield }));
  const tabs = [{ url: at('news', '/') }];
  writeFileSync(join(data, 'session.json'), JSON.stringify({ version: 1, active: 0, workspaces: [{ name: 'Test', active: 0, tabs }] }));
  asked = new Set(); told = null;
  const app = spawn(exe, [], { env: { ...process.env, AUREN_DATA: data }, stdio: 'ignore' });
  const gone = new Promise((done) => app.on('exit', done));
  for (let waited = 0; !told && waited < 45_000; waited += 200) await sleep(200);
  // Asks the window to close, as its button does.
  execFile('taskkill', ['/pid', String(app.pid)], () => {});
  const code = await Promise.race([gone, sleep(12_000).then(() => 'none, it had to be stopped')]);
  if (app.exitCode === null) app.kill();
  const { counts } = JSON.parse(readFileSync(join(data, 'Shield', 'shield.json')));
  return { asked, told, code, counts };
}

await new Promise((done) => server.listen(port, '::', done));
const data = mkdtempSync(join(tmpdir(), 'auren-coverage-'));
const wrong = [];
const expect = (what, right) => { if (!right) wrong.push(what); };
try {
  const off = await visit(data, { level: 'Off' });
  // The same profile again, so that what may be kept is in the cache.
  const on = await visit(data, { level: 'Standard' });
  const left = await visit(data, { level: 'Standard', sites: ['news.localhost'] });
  const elsewhere = await visit(data, { level: 'Standard', sites: ['frame.localhost'] });
  const probes = [...off.asked].sort();
  console.log('| Probe | Off | On | Left alone | Frame’s site left alone |\n| --- | --- | --- | --- | --- |');
  for (const probe of probes) {
    const row = [off, on, left, elsewhere].map((run) => (run.asked.has(probe) ? 'asked' : '-'));
    console.log(`| ${[probe, ...row].join(' | ')} |`);
    if (probe === 'page-cached' || probe === 'page-first') continue;
    const passes = PASSES.some((known) => known.test(probe));
    expect(`${probe}: ${passes ? 'was stopped' : 'got through'}`, on.asked.has(probe) === passes);
    expect(`${probe}: was stopped on a site that is left alone`, left.asked.has(probe));
    expect(`${probe}: leaving a frame’s site alone changed it`, elsewhere.asked.has(probe) === on.asked.has(probe));
  }
  for (const [name, run] of Object.entries({ off, on, left, elsewhere })) {
    console.log(name, JSON.stringify(run.told), 'counted', JSON.stringify(run.counts), 'exit', run.code);
    expect(`${name}: exit ${run.code}`, run.code === 0);
  }
  const hides = ['slot', 'promo', 'own', 'slotAfterPush', 'ownAfterPush'];
  expect('something is hidden without Shield', hides.every((part) => off.told?.[part] && left.told?.[part]));
  expect('something is not hidden', hides.every((part) => on.told?.[part] === false));
  expect('the text is gone', on.told?.text);
  expect('a script came out of the cache', on.told?.cached === false);
  const stopped = probes.filter((probe) => !on.asked.has(probe)).length;
  console.log(`${probes.length} probes, ${stopped} stopped, ${on.counts.blocked} counted`);
} finally {
  server.close(); server.closeAllConnections();
  // The engine's processes let go of the profile a little after the window is gone.
  for (let tries = 0; tries < 20; tries++) {
    await sleep(1000);
    try { rmSync(data, { recursive: true, force: true }); break; } catch { if (tries === 19) console.log('Left behind:', data); }
  }
}
console.log(wrong.length ? `\nNot as it should be:\n- ${wrong.join('\n- ')}` : '\nAll as it should be.');
process.exit(wrong.length ? 1 : 0);
