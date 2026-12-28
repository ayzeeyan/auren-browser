// Whether the rules Auren has for YouTube remove advertisements and leave the video alone, on a page built the same way.
//
//   node scripts/shield-video.mjs [path of auren.exe]
//
// Nothing here comes from YouTube but the names of its parts and paths. The rules are read from Auren's own sites.txt,
// with this server's address in place of the site's. The page records a clip of a drawing, uploads it, and plays it from
// a host that also serves an advertisement inside the video, as the real one does. Exits with 1 if something is off.
import http from 'node:http';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { discard, profile, visit as once } from './once.mjs';

const exe = resolve(process.argv[2] ?? 'target/debug/auren.exe');
const port = 8794;
const at = (site, path) => `http://${site}.localhost:${port}${path}`;
const RULES = readFileSync(new URL('../crates/auren-shield/src/sites.txt', import.meta.url), 'utf8')
  .split('\n').map((line) => line.trim()).filter((line) => line && !line.startsWith('!') && !line.startsWith('m.'))
  .map((rule) => rule.replace('||youtube.com/', '|' + at('tube', '/')).replace(/^youtube\.com##/, 'tube.localhost##'))
  .concat('||ads.localhost^');

/// Plays the clip and says how that went. The watch page and a page that embeds the video use the same.
const PLAYER = `
const later = (time) => new Promise((done) => setTimeout(done, time));
const got = (url, how) => fetch(url, how).then((answer) => answer.ok, () => false);
const once = (thing, name, time = 4000) => Promise.race([
  new Promise((done) => thing.addEventListener(name, () => done(true), { once: true })), later(time).then(() => false)]);
async function play(video) {
  const said = {};
  video.muted = true; video.crossOrigin = 'anonymous';
  const track = document.createElement('track');
  Object.assign(track, { kind: 'captions', src: '/api/timedtext?v=abc', srclang: 'en', default: true });
  video.append(track);
  video.src = '${at('media', '/videoplayback?itag=18')}';
  said.plays = await Promise.race([video.play().then(() => true, () => false), later(4000).then(() => false)]);
  await later(1200);
  said.moves = video.currentTime > 0.4; said.picture = video.videoWidth === 320;
  said.captions = track.track.cues?.length === 1;
  video.pause(); const still = video.currentTime; await later(300);
  said.pauses = video.currentTime === still;
  const seeked = once(video, 'seeked'); video.currentTime = 0.2;
  said.seeks = await seeked && Math.abs(video.currentTime - 0.2) < 0.15;
  video.playbackRate = 2; await video.play().catch(() => {});
  const quality = once(video, 'loadeddata'); video.src = '${at('media', '/videoplayback?itag=22')}';
  said.quality = await quality;
  return said;
}`;

const card = (n) => `<ytd-rich-item-renderer class=real><div id=content>Video ${n}</div></ytd-rich-item-renderer>`;
const WATCH = `<!doctype html><meta charset=utf-8><title>Watch</title><link rel=icon href=data:,>
<style>ytd-rich-item-renderer, ytd-ad-slot-renderer, ytd-search-pyv-renderer, ytd-companion-slot-renderer { display: block; margin: 4px }</style>
<div id=masthead-ad>Sponsored</div><div id=movie_player class=html5-video-player><video width=320></video></div>
<div id=player-ads>Sponsored</div><ytd-companion-slot-renderer>Sponsored</ytd-companion-slot-renderer>
<ytd-search-pyv-renderer>Sponsored</ytd-search-pyv-renderer>
<div id=contents>${[1, 2, 3, 4].map(card).join('')}</div><iframe src="${at('news', '/story')}"></iframe>
<script>${PLAYER}
const sponsored = () => { const e = document.createElement('ytd-rich-item-renderer'); e.className = 'ad';
  e.innerHTML = '<div id=content><ytd-ad-slot-renderer>Sponsored</ytd-ad-slot-renderer></div>'; return e; };
const seen = { ads: 0, real: 0 };
const look = () => {
  const visible = (s) => [...document.querySelectorAll(s)].filter((e) => e.offsetHeight > 0).length;
  seen.ads = Math.max(seen.ads, visible('.ad, #masthead-ad, #player-ads, ytd-companion-slot-renderer, ytd-search-pyv-renderer'));
  seen.real = visible('.real');
};
const record = async () => {
  const canvas = Object.assign(document.createElement('canvas'), { width: 320, height: 180 }), pen = canvas.getContext('2d');
  const draw = setInterval(() => { pen.fillStyle = 'hsl(' + performance.now() / 5 % 360 + ' 80% 50%)'; pen.fillRect(0, 0, 320, 180); }, 30);
  const recorder = new MediaRecorder(canvas.captureStream(30), { mimeType: 'video/webm;codecs=vp8' }), parts = [];
  recorder.ondataavailable = (e) => parts.push(e.data);
  recorder.start(); await later(3000);
  const stopped = once(recorder, 'stop'); recorder.stop(); await stopped; clearInterval(draw);
  await fetch('/clip', { method: 'POST', body: new Blob(parts) });
};
(async () => {
  await record();
  const grid = document.querySelector('#contents');
  // Cards are put in and replaced all the time, and the page goes on to another video without loading anew.
  const swap = setInterval(() => { document.querySelectorAll('.ad').forEach((e) => e.remove());
    grid.prepend(sponsored()); grid.append(sponsored()); setTimeout(look, 150); }, 400);
  const asked = {
    player: await got('/youtubei/v1/player', { method: 'POST', body: '{}' }),
    preroll: await got('${at('ads', '/preroll.webm')}', { mode: 'no-cors' }).catch(() => false),
    midroll: await got('/pagead/interaction?label=mid'), counted: await got('/api/stats/ads?ver=2'),
    inside: await got('${at('media', '/videoplayback?itag=18&ad=1')}'),
  };
  const watch = await play(document.querySelector('video'));
  history.pushState({}, '', '/watch?v=next'); await later(900);
  clearInterval(swap); look();
  const embed = await Promise.race([new Promise((done) => { onmessage = (e) => done(e.data); parent.frames[0].postMessage('go', '*'); }), later(12000)]);
  await fetch('/report', { method: 'POST', body: JSON.stringify({ watch, asked, seen, embed }) });
})();
</script>`;
const STORY = `<!doctype html><iframe src="${at('tube', '/embed/abc')}"></iframe>
<script>onmessage = (e) => (e.source === parent ? frames[0] : parent).postMessage(e.data, '*');</script>`;
const EMBED = `<!doctype html><video width=320></video><script>${PLAYER}
onmessage = async () => parent.postMessage(await play(document.querySelector('video')), '*');</script>`;

let asked = new Set(), told = null, clip = Buffer.alloc(0);
const server = http.createServer(async (request, answer) => {
  const url = new URL(request.url, 'http://x'), site = request.headers.host.split('.')[0], path = url.pathname;
  const send = (body, type = 'text/html', status = 200, more = {}) => {
    answer.writeHead(status, { 'content-type': type, 'cache-control': 'no-store', 'access-control-allow-origin': '*', ...more });
    answer.end(body);
  };
  asked.add(site + path + (url.searchParams.has('ad') ? '?ad' : ''));
  if (request.method === 'POST') {
    const parts = []; for await (const part of request) parts.push(part);
    if (path === '/clip') clip = Buffer.concat(parts);
    if (path === '/report') told = JSON.parse(Buffer.concat(parts));
    return send('{}', 'application/json');
  }
  if (path === '/videoplayback') {
    const [, from, to] = /bytes=(\d+)-(\d*)/.exec(request.headers.range ?? '') ?? [];
    if (from === undefined) return send(clip, 'video/webm', 200, { 'accept-ranges': 'bytes' });
    const end = Math.min(to ? Number(to) : clip.length - 1, clip.length - 1);
    return send(clip.subarray(Number(from), end + 1), 'video/webm', 206, { 'content-range': `bytes ${from}-${end}/${clip.length}` });
  }
  const pages = { 'tube/watch': WATCH, 'news/story': STORY, 'tube/embed/abc': EMBED };
  if (pages[site + path]) return send(pages[site + path]);
  if (path === '/api/timedtext') return send('WEBVTT\n\n00:00.000 --> 00:02.000\nA caption\n', 'text/vtt');
  send('{}', 'application/json');
});

await new Promise((done) => server.listen(port, '::', done));
const data = profile(), wrong = [];
const expect = (what, right) => { if (!right) wrong.push(what); };
const visit = async (level) => {
  asked = new Set(); told = null;
  const run = await once(exe, data, at('tube', '/watch?v=abc'), { level, rules: RULES }, () => told);
  console.log(level, 'exit', run.code, 'counted', run.counts.blocked, JSON.stringify(told));
  return { asked, told, ...run };
};
const ADS = ['ads/preroll.webm', 'tube/pagead/interaction', 'tube/api/stats/ads'];
try {
  for (const level of ['Off', 'Standard']) {
    const run = await visit(level), on = level === 'Standard';
    expect(`${level}: exit ${run.code}`, run.code === 0);
    for (const ad of ADS) expect(`${level}: ${ad}`, run.asked.has(ad) !== on);
    for (const part of ['watch', 'embed'])
      for (const what of ['plays', 'moves', 'picture', 'captions', 'pauses', 'seeks', 'quality'])
        expect(`${level}: ${part} ${what}`, run.told?.[part]?.[what]);
    expect(`${level}: advertisements seen ${run.told?.seen.ads}`, on ? run.told?.seen.ads === 0 : run.told?.seen.ads === 6);
    expect(`${level}: other cards`, run.told?.seen.real === 4);
    // This is what cannot be told apart from the video, so it has to come through.
    expect(`${level}: what is served like the video`, run.told?.asked.inside && run.told?.asked.player);
  }
} finally {
  server.close(); server.closeAllConnections();
  await discard(data);
}
console.log(wrong.length ? `\nNot as it should be:\n- ${wrong.join('\n- ')}` : '\nAll as it should be.');
process.exit(wrong.length ? 1 : 0);
