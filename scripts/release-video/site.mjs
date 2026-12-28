// The pages in the pictures and the film of Auren: made up, drawn here, and served on this PC only.
//
//   node scripts/release-video/site.mjs [port]     http://valley.localhost/ and the others in PAGES
//
// The paper asks real advertising and measuring hosts for scripts, so that what Shield counts in the film is what it blocked.
// With Shield on, none of those requests leaves the PC.
import http from 'node:http';

const port = Number(process.argv[2] ?? 80);
// Title, a line below it, the sky from top to bottom, the ridges from far to near, the sun, the icon's colours.
const PAGES = {
  valley: ['The long valley', 'Three days on foot, from the last barn to the pass.', ['#2b3350', '#b8687a', '#f6b27a'], ['#8d6478', '#6a4d68', '#483a57', '#2c2843', '#171a2e'], '#ffe3b0', ['#f0915a', '#6a4d68']],
  huts: ['Huts along the ridge', 'Eleven roofs, one stove each, and who keeps the key.', ['#16324a', '#4f8a9c', '#d9d9b8'], ['#6fa0a4', '#4a7d88', '#2f5d6d', '#1c4052', '#0f2735'], '#fff4d2', ['#8fd0cc', '#2f5d6d']],
  carry: ['What to carry', 'A short list, made shorter by every hill.', ['#3a3226', '#a88752', '#f0d9a4'], ['#b89a63', '#917545', '#6b5533', '#463823', '#292116'], '#fff3cf', ['#e5c57e', '#6b5533']],
  coast: ['A letter from the coast', 'The ferry was late, and nobody minded.', ['#1d2b4a', '#5d7fb4', '#f2c9b0'], ['#7f9cc4', '#5a7cab', '#3d5f8f', '#26436d', '#152a49'], '#fff0dc', ['#9cc0ec', '#3d5f8f']],
  bread: ['Bread in four folds', 'Flour, water, salt and an unhurried morning.', ['#4a2b20', '#b9693f', '#f5cf9b'], ['#c98a56', '#a5683c', '#7c4a2a', '#54301c', '#331c11'], '#fff1d4', ['#f0b878', '#7c4a2a']],
  lamp: ['Repairing an old lamp', 'New wire, old brass, warm light.', ['#1a1a24', '#54466e', '#e0a070'], ['#6b5880', '#4f4166', '#382f4d', '#252036', '#151322'], '#ffd9a0', ['#ffc56b', '#4f4166']],
};
const wave = (seed, base, rise) => {
  let d = 'M0 900';
  for (let x = 0; x <= 1600; x += 20) {
    const y = base - rise * (0.55 * Math.sin(x / 260 + seed * 1.9) + 0.3 * Math.sin(x / 117 + seed * 3.1) + 0.12 * Math.sin(x / 43 + seed * 5.3));
    d += `L${x} ${y.toFixed(1)}`;
  }
  return d + 'L1600 900Z';
};
const land = ([, , sky, ridges, sun], id = ridges[0].slice(1)) => `<svg viewBox="0 0 1600 900" preserveAspectRatio="xMidYMax slice"><defs><linearGradient id="s${id}" x1=0 y1=0 x2=0 y2=1>
${sky.map((c, i) => `<stop offset="${[0, 0.42, 0.72][i]}" stop-color="${c}"/>`).join('')}</linearGradient>
<radialGradient id="g${id}"><stop offset=0 stop-color="${sun}" stop-opacity=.75 /><stop offset=1 stop-color="${sun}" stop-opacity=0 /></radialGradient></defs>
<rect width=1600 height=900 fill="url(#s${id})"/><circle cx=1130 cy=430 r=330 fill="url(#g${id})"/><circle cx=1130 cy=430 r=62 fill="${sun}"/>
${ridges.map((c, i) => `<path fill="${c}" d="${wave(i * 1.7 + ridges[0].charCodeAt(1) / 9, 520 + i * 82, 62 - i * 5)}"/>`).join('')}</svg>`;
const icon = ([, , , , , [a, b]]) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="9" fill="${b}"/><circle cx="16" cy="13" r="6" fill="${a}"/><path d="M0 24 Q8 16 16 22 T32 20 V23 A9 9 0 0 1 23 32 H9 A9 9 0 0 1 0 23Z" fill="${a}" opacity=".55"/></svg>`;
const STYLE = `<style>html{scrollbar-width:none}*{box-sizing:border-box}body{margin:0;background:#faf7f0;color:#26231f;font:20px/1.65 Georgia,serif}
.hero{position:relative;height:100vh;color:#fff8ea}.hero svg{position:absolute;inset:0;width:100%;height:100%}.hero div{position:absolute;left:0;right:0;top:15vh;text-align:center;padding:0 6vw}
h1{font:600 clamp(40px,6.2vw,92px)/1.05 Georgia,serif;letter-spacing:-.02em;margin:0 0 18px}.hero p{font-size:clamp(18px,1.7vw,25px);opacity:.88;margin:0}
main{max-width:760px;margin:auto;padding:70px 30px 200px}a{color:#a5522d}</style>`;
const story = (name) => `<!doctype html><html lang=en><meta charset=utf-8><title>${PAGES[name][0]}</title><link rel=icon href=/icon.svg>${STYLE}
<div class=hero>${land(PAGES[name])}<div><h1>${PAGES[name][0]}</h1><p>${PAGES[name][1]}</p></div></div>
<main><p>The path leaves the road behind the last barn and climbs along the wall. By eight the mist has gone from the lower fields,
and the far ridges stand one behind the other, each a little paler than the one before.</main>`;
const HOSTS = ['securepubads.g.doubleclick.net/tag/js/gpt.js', 'pagead2.googlesyndication.com/pagead/js/adsbygoogle.js', 'c.amazon-adsystem.com/aax2/apstag.js',
  'static.criteo.net/js/ld/ld.js', 'cdn.taboola.com/libtrc/loader.js', 'www.google-analytics.com/analytics.js', 'static.hotjar.com/c/hotjar.js',
  'sb.scorecardresearch.com/beacon.js', 'static.chartbeat.com/js/chartbeat.js'];
const card = (name) => `<article><a href="http://${name}.localhost${port === 80 ? '' : ':' + port}/"><i>${land(PAGES[name])}</i><h2>${PAGES[name][0]}</h2></a><p>${PAGES[name][1]}</p></article>`;
const PAPER = `<!doctype html><html lang=en><meta charset=utf-8><title>The Morning Paper</title><link rel=icon href=/icon.svg>${STYLE}
<style>header{text-align:center;padding:44px 0 22px;margin:0 5vw;border-bottom:1px solid #d9d2c4}header h1{font-size:62px;margin:0}header p{margin:6px 0 0;color:#7a7265;font-size:17px}
section{display:grid;grid-template-columns:repeat(3,1fr);gap:38px;padding:38px 5vw 120px}article i{display:block;aspect-ratio:16/10;border-radius:12px;overflow:hidden}article svg{width:100%;height:100%;display:block}
h2{font:600 29px/1.2 Georgia,serif;margin:18px 0 6px}article a{color:inherit;text-decoration:none}article p{margin:0;color:#6b6459;font-size:18px}</style>
${HOSTS.map((host) => `<script async src="https://${host}"></script>`).join('')}
<header><h1>The Morning Paper</h1><p>Slow news for an early hour</p></header><section>${['valley', 'coast', 'bread', 'huts', 'lamp', 'carry'].map(card).join('')}</section>`;

http.createServer((ask, answer) => {
  const name = (ask.headers.host ?? '').split('.')[0];
  const known = name === 'paper' || name in PAGES;
  const drawn = ask.url === '/icon.svg';
  answer.writeHead(known ? 200 : 404, { 'content-type': drawn ? 'image/svg+xml' : 'text/html; charset=utf-8', 'cache-control': 'no-store' });
  if (!known) return answer.end('Not one of the pages.');
  answer.end(drawn ? icon(name === 'paper' ? [0, 0, 0, 0, 0, ['#f7ead2', '#33302b']] : PAGES[name]) : name === 'paper' ? PAPER : story(name));
}).listen(port, 'localhost', () => console.log(`http://valley.localhost:${port}/`));
