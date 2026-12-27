// A page that asks for everything Shield can be asked about, from sites that exist only on this PC.
//
//   node scripts/shield-fixture.mjs [port]
//
// http://news.localhost:PORT/ is the page. ads.localhost, track.localhost and frame.localhost are other sites:
// Windows sends every name under localhost to this PC, and each counts as a site of its own.
// http://news.localhost:PORT/log lists what the server was asked for and what the page says of itself, so
// whether something was blocked is seen from the far end. /reset empties it.
import http from 'node:http';
import { createHash } from 'node:crypto';

const port = Number(process.argv[2] ?? 8790);
const at = (site, path) => `http://${site}.localhost:${port}${path}`;
let log = [];
let reports = {};

const GIF = Buffer.from('R0lGODlhAQABAIAAAP8AAP///yH5BAAAAAAALAAAAAABAAEAAAICRAEAOw==', 'base64');
const page = (extra = '') => `<!doctype html><meta charset=utf-8><title>Fixture</title>
<style>body{font:16px system-ui;margin:40px;max-width:760px}.ad-slot,#promo,.late-ad,.own-box{padding:14px;margin:12px 0;
background:#fde2b8;color:#402000;border-radius:8px}</style>${extra}
<link rel=stylesheet href="/own.css"><link rel=stylesheet href="${at('ads', '/style.css')}">
<h1>A page with advertisements</h1><p id=text>The story itself, which has to stay.</p>
<div class=ad-slot>Advertisement with a known class</div><div id=promo>Advertisement with a known id</div>
<div class=own-box>A box only a rule of one's own hides</div>
<img src="/own.gif" width=20 height=20><img src="${at('ads', '/banner.gif')}" width=20 height=20>
<img src="${at('track', '/pixel.gif')}" width=20 height=20><img src="${at('ads', '/allowed/ok.gif')}" width=20 height=20>
<iframe src="${at('ads', '/frame.html')}" width=200 height=60></iframe>
<iframe src="${at('frame', '/embed.html')}" width=200 height=60></iframe>
<script src="/own.js"></script><script src="${at('ads', '/ad.js')}"></script>
<script src="${at('track', '/track.js')}"></script>
<script>
const ask = (url, how) => fetch(url, how).then(() => 'loaded', () => 'failed');
const xhr = (url) => new Promise((done) => { const x = new XMLHttpRequest(); x.open('GET', url);
  x.onload = () => done(x.status === 200 ? 'loaded' : 'failed'); x.onerror = () => done('failed'); x.send(); });
const socket = (url) => new Promise((done) => { const s = new WebSocket(url);
  s.onopen = () => { s.close(); done('loaded'); }; s.onerror = () => done('failed'); });
const shown = (s) => { const e = document.querySelector(s); return e ? e.offsetHeight > 0 : null; };
(async () => {
  const said = {};
  said.ownFetch = await ask('/own.json');
  said.adFetch = await ask('${at('ads', '/data.json')}');
  said.adXhr = await xhr('${at('ads', '/xhr.json')}');
  said.adSocket = await socket('${at('ads', '/socket').replace('http', 'ws')}');
  navigator.sendBeacon('${at('track', '/beacon')}', 'x');
  const audio = new Audio('${at('ads', '/ad.mp3')}'); audio.load();
  new EventSource('${at('ads', '/events')}');
  const face = new FontFace('Ad', "url('${at('ads', '/ad.woff2')}')"); face.load().catch(() => {});
  try { new Worker('/worker.js'); } catch {}
  await new Promise((r) => setTimeout(r, 1000));
  const late = document.createElement('script'); late.src = '${at('ads', '/late.js')}'; document.body.append(late);
  const box = document.createElement('div'); box.className = 'late-ad'; box.textContent = 'An advertisement that came late';
  document.body.append(box);
  await new Promise((r) => setTimeout(r, 1500));
  Object.assign(said, { text: shown('#text'), slot: shown('.ad-slot'), promo: shown('#promo'), own: shown('.own-box'),
    late: shown('.late-ad'), adScript: !!window.adRan, ownScript: !!window.ownRan, lateScript: !!window.lateRan,
    bridge: !!(window.chrome && window.chrome.webview && window.chrome.webview.hostObjects) , marks: Object.keys(window).filter((k) => /auren/i.test(k)) });
  await fetch('/report' + location.search, { method: 'POST', body: JSON.stringify(said) });
})();
</script>`;

const types = { js: 'text/javascript', css: 'text/css', gif: 'image/gif', json: 'application/json', html: 'text/html' };
const server = http.createServer((ask, answer) => {
  const site = (ask.headers.host ?? '').split('.')[0];
  const url = new URL(ask.url, 'http://x');
  const send = (body, type = 'text/html', more = {}) => {
    answer.writeHead(200, { 'content-type': type, 'cache-control': 'no-store', 'access-control-allow-origin': '*', ...more });
    answer.end(body);
  };
  if (url.pathname === '/log') return send(JSON.stringify({ log, reports }, null, 1), types.json);
  if (url.pathname === '/reset') { log = []; reports = {}; return send('ok'); }
  if (url.pathname === '/favicon.ico') { answer.writeHead(404); return answer.end(); }
  if (url.pathname === '/report') {
    let body = ''; ask.on('data', (part) => { body += part; });
    ask.on('end', () => { reports[url.search || 'page'] = JSON.parse(body); send('ok'); });
    return;
  }
  log.push(site + url.pathname);
  if (site === 'news' && url.pathname === '/') return send(page());
  if (site === 'news' && url.pathname === '/strict') {
    return send(page(), 'text/html', { 'content-security-policy': "style-src 'self' 'unsafe-inline'; connect-src *" });
  }
  if (url.pathname === '/events') return send('data: x\\n\\n', 'text/event-stream');
  if (url.pathname === '/worker.js') return send(`fetch('${at('ads', '/from-worker.json')}').catch(() => {});`, types.js);
  if (url.pathname === '/embed.html') return send(`<p>An embed<img src="${at('ads', '/in-frame.gif')}">
<iframe src="${at('ads', '/nested.html')}"></iframe>
<script>setTimeout(() => { new Image().src = '${at('ads', '/in-frame-late.gif')}';
  fetch('${at('ads', '/in-frame-late.json')}').catch(() => {}); }, 1200)</script>`);
  if (url.pathname === '/own.js') return send('window.ownRan = true', types.js);
  if (url.pathname === '/ad.js') return send('window.adRan = true', types.js);
  if (url.pathname === '/late.js') return send('window.lateRan = true', types.js);
  const kind = url.pathname.split('.').pop();
  send(kind === 'gif' ? GIF : kind === 'json' ? '{}' : kind === 'html' ? '<p>An advertisement' : '', types[kind] ?? 'text/plain');
});
server.on('upgrade', (ask, socket) => {
  log.push(ask.headers.host.split('.')[0] + ask.url);
  const accept = createHash('sha1').update(ask.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  socket.on('error', () => {});
});
server.listen(port, '::', () => console.log(`http://news.localhost:${port}/`));
