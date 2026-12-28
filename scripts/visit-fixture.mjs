// A small server on this PC for trying what goes wrong on the way to a page.
//
//   node scripts/visit-fixture.mjs [port]
//
//   /page/NAME   a page with a title, a link and an icon of its own colour
//   /slow/MS     the same after a while     /hop/N   N redirects, then a page     /round   redirects without end
//   /hang        never answers              /cut     breaks off at once           /half    breaks off midway
//   /file        a download                 /gone    404 with a page              /hide    refuses with 403 and nothing
//   /many/N      a page of N pictures, whose title says how many milliseconds they took
//   /sound       a page that hums softly once it is clicked
//   /frag        a page with a fragment link         /log   what was asked for
//   /story/A-TITLE   a made-up article under a drawn landscape, for pictures of Auren over a page with detail
import { createServer } from 'node:http';

const port = Number(process.argv[2] ?? 8791);
const asked = [];
const hue = (name) => [...name].reduce((sum, c) => (sum * 31 + c.charCodeAt(0)) % 360, 7);
const page = (name) => `<!doctype html><title>Page ${name}</title><link rel="icon" href="/icon/${name}.svg">
<style>body{margin:0;height:100vh;display:grid;place-content:center;font:600 44px system-ui;color:#fff;background:hsl(${hue(name)} 45% 32%)}
a{color:inherit;font-size:20px}</style><h1>${name}</h1><a href="/page/next">Next</a><p id="here" style="margin-top:120vh">Down here</p>`;

const words = (slug) => (slug[0]?.toUpperCase() ?? '') + slug.slice(1).replaceAll('-', ' ');
// Ridges one before the other, darker the nearer they are. The same name always draws the same land.
function land(name) {
    const h = hue(name), at = (n, x) => Math.sin(x / (190 - n * 18) + h * n) * (52 - n * 4) + Math.sin(x / (61 - n * 5) + h + n) * (15 + n) + Math.sin(x / 13 + n * h) * (1 + n * 0.9);
    const ridge = (n) => {
        const points = Array.from({ length: 161 }, (_, i) => `${i * 10} ${(330 + n * 72 + at(n, i * 10)).toFixed(1)}`);
        return `<path d="M0 900L${points.join('L')}L1600 900Z" fill="hsl(${h + n * 7} ${26 + n * 5}% ${66 - n * 11}%)"/>`;
    };
    return `<svg viewBox="0 0 1600 760" preserveAspectRatio="xMidYMid slice"><defs><linearGradient id="s" x2="0" y2="1"><stop stop-color="hsl(${h + 180} 42% 58%)"/>
<stop offset=".62" stop-color="hsl(32 88% 80%)"/></linearGradient></defs><rect width="1600" height="900" fill="url(#s)"/><circle cx="1130" cy="262" r="62" fill="#fff3d9"/>${[0, 1, 2, 3, 4, 5].map(ridge).join('')}</svg>`;
}
const story = (name) => `<!doctype html><html lang="en"><title>${words(name)}</title><link rel="icon" href="/icon/${name}.svg">
<style>body{margin:0;font:19px/1.65 Georgia,serif;color:#23262b;background:#faf8f4}svg{display:block;width:100%;height:64vh}main{max-width:680px;margin:0 auto;padding:36px 24px 80px}
h1{font-size:46px;line-height:1.1;margin:0 0 8px}small{color:#6b7078}</style>${land(name)}<main><h1>${words(name)}</h1><small>A made-up story from Auren's own test server</small>
<p>The path leaves the road behind the last barn and climbs along the wall. By eight the mist has gone from the lower fields, and the far ridges stand one behind the other, each a little paler than the one before.</p>
<p>There is a bench where the wall ends. Somebody has cut the names of the hills into the back of it, from left to right, and the third is spelled wrong. Nobody has minded enough to mend it.</p></main>`;

createServer((request, response) => {
    const { pathname } = new URL(request.url, 'http://localhost');
    const [, kind, value = ''] = pathname.split('/');
    const send = (body, status = 200, type = 'text/html') => {
        response.writeHead(status, { 'content-type': `${type}; charset=utf-8`, 'cache-control': 'no-store' });
        response.end(body);
    };
    if (kind === 'log') return send(JSON.stringify(asked), 200, 'application/json');
    asked.push(pathname);
    switch (kind) {
        case 'page': return send(page(value));
        case 'story': return send(story(value));
        case 'many': return send(`<!doctype html><title>...</title><body><script>const t = performance.now();
for (let i = 0; i < ${Number(value)}; i++) { const p = new Image(16, 16); p.src = '/icon/' + i + '.svg'; document.body.append(p); }
onload = () => { document.title = 'took ' + Math.round(performance.now() - t); };</script>`);
        case 'sound': return send(`<!doctype html><title>Evening hum</title><style>body{margin:0;height:100vh;display:grid;place-content:center;font:600 34px system-ui;background:#1d2733;color:#dfe8f2}</style>Click to play<audio loop src="/hum"></audio><script>onclick = () => document.querySelector('audio').play();</script>`);
        case 'hum': {
            const rate = 8000, sound = Buffer.alloc(44 + rate * 2);
            sound.write('RIFF', 0); sound.writeUInt32LE(36 + rate * 2, 4); sound.write('WAVEfmt ', 8);
            sound.writeUInt32LE(16, 16); sound.writeUInt16LE(1, 20); sound.writeUInt16LE(1, 22);
            sound.writeUInt32LE(rate, 24); sound.writeUInt32LE(rate * 2, 28); sound.writeUInt16LE(2, 32); sound.writeUInt16LE(16, 34);
            sound.write('data', 36); sound.writeUInt32LE(rate * 2, 40);
            for (let i = 0; i < rate; i++) sound.writeInt16LE(Math.round(Math.sin((i * 2 * Math.PI * 220) / rate) * 300), 44 + i * 2);
            response.writeHead(200, { 'content-type': 'audio/wav', 'content-length': sound.length });
            return response.end(sound);
        }
        case 'frag': return send(page('frag'));
        case 'slow': return setTimeout(() => send(page(`slow${value}`)), Number(value));
        case 'hop':
            response.writeHead(302, { location: Number(value) > 1 ? `/hop/${Number(value) - 1}` : '/page/landed' });
            return response.end();
        case 'round':
            response.writeHead(302, { location: '/round' });
            return response.end();
        case 'hang': return undefined;
        case 'cut': return request.socket.destroy();
        case 'half':
            response.writeHead(200, { 'content-type': 'text/html', 'content-length': '100000' });
            response.write(page('half'));
            return setTimeout(() => request.socket.destroy(), 300);
        case 'file':
            response.writeHead(200, { 'content-type': 'application/octet-stream', 'content-disposition': 'attachment; filename="auren-check.bin"' });
            return response.end('A download from the visit fixture.');
        case 'gone': return send(page('missing'), 404);
        case 'hide': return send('', 403);
        case 'icon':
            return send(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="8" fill="hsl(${hue(value.replace('.svg', ''))} 80% 55%)"/></svg>`, 200, 'image/svg+xml');
        default: return send('Nothing here.', 404, 'text/plain');
    }
}).listen(port, '127.0.0.1', () => console.log(`http://localhost:${port}/page/one`));
