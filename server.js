#!/usr/bin/env node
/* =====================================================================
   Renstek Server — işletme içi yerel sunucu
   Raspberry Pi, mini PC veya sunucu: Linux, Windows ve macOS'ta çalışır.
   - Renstek PMS, POS ve POSM uygulamalarını aynı ağdaki cihazlara sunar
   - Uygulama verilerini SQLite veritabanında saklar
   - Değişiklikleri bağlı cihazlara anında iletir (Server-Sent Events)
   Bağımlılık yok: yalnızca Node.js 22.13+ (node:sqlite) gerekir.
   ===================================================================== */
'use strict';
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');

const VERSION = '1.0.0';
const PORT = +process.env.PORT || 3000;
const HOST = process.env.HOST || '0.0.0.0';
const APPS_DIR = path.resolve(process.env.APPS_DIR || path.join(__dirname, '..'));
const DATA_DIR = path.resolve(process.env.DATA_DIR || path.join(__dirname, 'data'));
const APPS = { 'renstek-pms': 'Renstek PMS', 'renstek-pos': 'Renstek POS', 'renstek-posm': 'Renstek POSM' };
const PLATFORM = ({ linux: 'Linux', win32: 'Windows', darwin: 'macOS', freebsd: 'FreeBSD' }[process.platform] || process.platform) + ' ' + process.arch;
const MAX_BODY = 20 * 1024 * 1024;
const KEEP_BACKUPS = 14;

let DatabaseSync;
try { ({ DatabaseSync } = require('node:sqlite')); } catch (e) {
  console.error('Bu sunucu Node.js 22.13 veya üstünü gerektirir (node:sqlite). Mevcut sürüm: ' + process.version);
  process.exit(1);
}

/* ---------- veritabanı ---------- */
fs.mkdirSync(path.join(DATA_DIR, 'backups'), { recursive: true });
const db = new DatabaseSync(path.join(DATA_DIR, 'renstek.db'));
db.exec(`PRAGMA journal_mode = WAL;
  CREATE TABLE IF NOT EXISTS docs (key TEXT PRIMARY KEY, version INTEGER NOT NULL, data TEXT NOT NULL, updated INTEGER NOT NULL, client TEXT);`);
const qGet = db.prepare('SELECT key, version, data, updated FROM docs WHERE key = ?');
const qAll = db.prepare('SELECT key, version, data, updated FROM docs ORDER BY key');
const qMeta = db.prepare('SELECT key, version, length(data) AS size, updated FROM docs ORDER BY key');
const qIns = db.prepare('INSERT INTO docs (key, version, data, updated, client) VALUES (?, 1, ?, ?, ?)');
const qUpd = db.prepare('UPDATE docs SET version = version + 1, data = ?, updated = ?, client = ? WHERE key = ? AND version = ?');
const qDel = db.prepare('DELETE FROM docs WHERE key = ?');
const KEY_RE = /^[a-z0-9][a-z0-9-]{0,63}$/;

/* ---------- canlı bağlantılar (SSE) ---------- */
const clients = new Set();
function broadcast(event, payload) {
  const msg = `event: ${event}\ndata: ${JSON.stringify(payload)}\n\n`;
  for (const c of clients) { try { c.res.write(msg); } catch (e) {} }
}
setInterval(() => { for (const c of clients) { try { c.res.write(': ping\n\n'); } catch (e) {} } }, 25000).unref();

/* ---------- yedekler: günde bir kez, son 14 gün ---------- */
function backup(force) {
  const day = new Date().toISOString().slice(0, 10);
  const file = path.join(DATA_DIR, 'backups', `renstek-${day}.json`);
  if (!force && fs.existsSync(file)) return null;
  const docs = qAll.all().map(r => ({ key: r.key, version: r.version, updated: r.updated, data: JSON.parse(r.data) }));
  if (!docs.length) return null;
  fs.writeFileSync(file, JSON.stringify({ app: 'renstek-server', version: VERSION, created: Date.now(), docs }));
  const old = fs.readdirSync(path.join(DATA_DIR, 'backups')).filter(f => /^renstek-\d{4}-\d\d-\d\d\.json$/.test(f)).sort();
  old.slice(0, Math.max(0, old.length - KEEP_BACKUPS)).forEach(f => fs.unlinkSync(path.join(DATA_DIR, 'backups', f)));
  return file;
}
setInterval(() => { try { backup(false); } catch (e) { console.error('Yedek alınamadı:', e.message); } }, 36e5).unref();

/* ---------- yardımcılar ---------- */
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json; charset=utf-8',
  '.webmanifest': 'application/manifest+json', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.ico': 'image/x-icon', '.txt': 'text/plain; charset=utf-8', '.md': 'text/plain; charset=utf-8' };
function send(res, code, body, type = 'application/json; charset=utf-8', extra = {}) {
  const buf = Buffer.isBuffer(body) ? body : Buffer.from(typeof body === 'string' ? body : JSON.stringify(body));
  res.writeHead(code, { 'Content-Type': type, 'Content-Length': buf.length, 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', ...extra });
  res.end(buf);
}
function readBody(req) {
  return new Promise((resolve, reject) => {
    let size = 0; const chunks = [];
    req.on('data', c => { size += c.length; if (size > MAX_BODY) { reject(Object.assign(new Error('Veri çok büyük'), { code: 413 })); req.destroy(); } else chunks.push(c); });
    req.on('end', () => resolve(Buffer.concat(chunks).toString('utf8')));
    req.on('error', reject);
  });
}
function lanAddresses() {
  return Object.values(os.networkInterfaces()).flat().filter(i => i && i.family === 'IPv4' && !i.internal).map(i => i.address);
}
const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

/* ---------- API ---------- */
async function api(req, res, url) {
  const parts = url.pathname.split('/').filter(Boolean); // ['api', ...]
  if (parts[1] === 'health' && req.method === 'GET')
    return send(res, 200, { app: 'renstek-server', version: VERSION, time: Date.now(), clients: clients.size });

  if (parts[1] === 'events' && req.method === 'GET') {
    res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-store', Connection: 'keep-alive', 'X-Accel-Buffering': 'no' });
    const c = { res, id: url.searchParams.get('client') || crypto.randomUUID(), app: url.searchParams.get('app') || '?', since: Date.now() };
    clients.add(c);
    res.write(`retry: 2000\nevent: hello\ndata: ${JSON.stringify({ docs: qMeta.all().map(r => ({ key: r.key, version: r.version })) })}\n\n`);
    broadcast('clients', { count: clients.size });
    req.on('close', () => { clients.delete(c); broadcast('clients', { count: clients.size }); });
    return;
  }

  if (parts[1] === 'docs' && parts.length === 2 && req.method === 'GET')
    return send(res, 200, qMeta.all());

  if (parts[1] === 'docs' && parts.length === 3) {
    const key = parts[2];
    if (!KEY_RE.test(key)) return send(res, 400, { error: 'Geçersiz anahtar' });
    if (req.method === 'GET') {
      const r = qGet.get(key);
      if (!r) return send(res, 200, { key, version: 0, data: null }); // henüz kayıt yok
      return send(res, 200, `{"key":${JSON.stringify(r.key)},"version":${r.version},"updated":${r.updated},"data":${r.data}}`);
    }
    if (req.method === 'PUT') {
      let body;
      try { body = JSON.parse(await readBody(req)); } catch (e) { return send(res, e.code || 400, { error: e.code === 413 ? 'Veri çok büyük' : 'Geçersiz JSON' }); }
      const base = +body.base || 0, client = String(body.client || '').slice(0, 64);
      if (!body || typeof body.data !== 'object' || body.data === null) return send(res, 400, { error: 'data alanı nesne olmalı' });
      const json = JSON.stringify(body.data), now = Date.now();
      const cur = qGet.get(key);
      let ok = false;
      if (!cur && base === 0) { try { qIns.run(key, json, now, client); ok = true; } catch (e) { ok = false; } }
      else if (cur && cur.version === base) ok = qUpd.run(json, now, client, key, base).changes === 1;
      const r = qGet.get(key);
      if (!ok) return send(res, 409, `{"error":"Çakışma","key":${JSON.stringify(key)},"version":${r ? r.version : 0},"data":${r ? r.data : 'null'}}`);
      broadcast('doc', { key, version: r.version, client });
      return send(res, 200, { key, version: r.version, updated: r.updated });
    }
    if (req.method === 'DELETE') {
      qDel.run(key); broadcast('doc', { key, version: 0, client: '' });
      return send(res, 200, { key, deleted: true });
    }
  }

  if (parts[1] === 'backup' && req.method === 'GET') {
    const docs = qAll.all().map(r => ({ key: r.key, version: r.version, updated: r.updated, data: JSON.parse(r.data) }));
    return send(res, 200, JSON.stringify({ app: 'renstek-server', version: VERSION, created: Date.now(), docs }), 'application/json; charset=utf-8',
      { 'Content-Disposition': `attachment; filename="renstek-yedek-${new Date().toISOString().slice(0, 10)}.json"` });
  }
  if (parts[1] === 'backup' && req.method === 'POST') {
    const f = backup(true); return send(res, 200, { file: f ? path.basename(f) : null });
  }
  return send(res, 404, { error: 'Bulunamadı' });
}

/* ---------- statik dosyalar ---------- */
const OWN = path.join(__dirname, 'assets');
function serveOwn(res, url) {
  const name = path.basename(decodeURIComponent(url.pathname));
  if (!/^[\w.-]+\.(svg|png)$/.test(name)) return send(res, 404, 'Bulunamadı', 'text/plain; charset=utf-8');
  fs.readFile(path.join(OWN, name), (err, buf) => err ? send(res, 404, 'Bulunamadı', 'text/plain; charset=utf-8')
    : send(res, 200, buf, MIME[path.extname(name)], { 'Cache-Control': 'max-age=86400' }));
}
function serveStatic(req, res, url) {
  const parts = decodeURIComponent(url.pathname).split('/').filter(Boolean);
  const app = parts[0];
  if (!APPS[app]) return false;
  if (url.pathname === '/' + app) { res.writeHead(301, { Location: '/' + app + '/' + url.search }); res.end(); return true; }
  const root = path.join(APPS_DIR, app);
  let file = path.join(root, ...parts.slice(1));
  if (!file.startsWith(root + path.sep) && file !== root) { send(res, 403, { error: 'Yasak' }); return true; }
  if (parts.slice(1).some(p => p.startsWith('.'))) { send(res, 404, 'Bulunamadı', 'text/plain; charset=utf-8'); return true; }
  try { if (fs.statSync(file).isDirectory()) file = path.join(file, 'index.html'); } catch (e) {}
  fs.readFile(file, (err, buf) => {
    if (err) return send(res, 404, `${APPS[app]}: dosya bulunamadı. Uygulama ${root} klasöründe mi?`, 'text/plain; charset=utf-8');
    send(res, 200, buf, MIME[path.extname(file).toLowerCase()] || 'application/octet-stream', { 'Cache-Control': 'no-cache' });
  });
  return true;
}

function home(req, res) {
  const port = PORT, ips = lanAddresses(), docs = qMeta.all();
  const host = req.headers.host || `localhost:${port}`;
  const appRows = Object.entries(APPS).map(([id, n]) => {
    const ok = fs.existsSync(path.join(APPS_DIR, id, 'index.html'));
    return `<a class="app" href="/${id}/"><img src="/${id}/assets/icon.svg" alt=""><span><b>${esc(n)}</b><small>${ok ? 'http://' + esc(host) + '/' + id + '/' : 'Klasör bulunamadı: ' + esc(path.join(APPS_DIR, id))}</small></span></a>`;
  }).join('');
  send(res, 200, `<!DOCTYPE html><html lang="tr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Renstek Server</title><link rel="icon" href="/assets/icon.svg"><link rel="apple-touch-icon" href="/assets/icon-180.png"><meta name="theme-color" content="#F26B1F"><link href="https://fonts.googleapis.com/css2?family=Inter:wght@400..700&family=Space+Grotesk:wght@600&display=swap" rel="stylesheet">
<style>:root{color-scheme:light dark}body{margin:0;font-family:Inter,system-ui,-apple-system,'Segoe UI',sans-serif;background:#f7f8fa;color:#111827}
@media (prefers-color-scheme:dark){body{background:#0d1117;color:#e6e9ef}.card,.app{background:#141a22!important;border-color:#242c38!important}small,.m{color:#97a0ae!important}}
main{max-width:640px;margin:0 auto;padding:32px 18px}.hd{display:flex;align-items:center;gap:14px}.hd img{width:52px;height:52px}h1{font-family:"Space Grotesk",Inter,system-ui,sans-serif;font-size:26px;font-weight:600;margin:0;letter-spacing:-.025em}h1 span{color:#F26B1F}.m{color:#5b6472;font-size:14px;margin:4px 0 22px}
.app{display:flex;gap:12px;align-items:center;padding:12px;border:1px solid #e3e7ed;border-radius:10px;background:#fff;text-decoration:none;color:inherit;margin-bottom:8px}
.app img{width:40px;height:40px;border-radius:9px}.app b{display:block}.app small{color:#5b6472;font-size:12.5px}
.card{border:1px solid #e3e7ed;border-radius:10px;background:#fff;padding:14px 16px;margin-top:16px;font-size:14px}.card h2{font-size:13px;margin:0 0 8px;text-transform:uppercase;letter-spacing:.05em;color:#5b6472}
table{width:100%;border-collapse:collapse;font-size:13px}td{padding:5px 0;border-top:1px solid rgba(127,127,127,.2)}td.r{text-align:right}
.dot{display:inline-block;width:8px;height:8px;border-radius:50%;background:#15803d;margin-right:6px}a.btn{display:inline-block;margin-top:10px;color:#e05a0c;font-weight:600}</style></head>
<body><main><div class="hd"><img src="/assets/icon.svg" alt=""><div><h1>renstek <span>server</span></h1><p class="m" style="margin:2px 0 0"><span class="dot"></span>Çalışıyor · v${VERSION} · <span id="cl">${clients.size}</span> bağlı cihaz</p></div></div><div style="height:22px"></div>
${appRows}
<div class="card"><h2>Bu ağdan bağlanmak için</h2>${ips.length ? ips.map(ip => `<div>http://${esc(ip)}:${port}/</div>`).join('') : 'Ağ adresi bulunamadı'}<div class="m" style="margin:6px 0 0">Telefon ve bilgisayarlar bu sunucuyla aynı ağda (Wi-Fi veya kablo) olmalı.</div></div>
<div class="card"><h2>Sunucu</h2>${esc(os.hostname())} · ${esc(PLATFORM)} · Node.js ${process.versions.node}<div class="m" style="margin:6px 0 0">Veriler: ${esc(DATA_DIR)}</div></div>
<div class="card"><h2>Veriler</h2>${docs.length ? `<table>${docs.map(d => `<tr><td>${esc(d.key)}</td><td>sürüm ${d.version}</td><td class="r">${(d.size / 1024).toFixed(0)} KB · ${new Date(d.updated).toLocaleString('tr-TR')}</td></tr>`).join('')}</table>` : 'Henüz veri yok. Bir uygulamayı açınca demo veri oluşturulur.'}
<a class="btn" href="/api/backup">Yedeği indir (JSON)</a></div></main>
<script>new EventSource('/api/events?app=home').addEventListener('clients',e=>{document.getElementById('cl').textContent=JSON.parse(e.data).count});</script></body></html>`, 'text/html; charset=utf-8');
}

/* ---------- sunucu ---------- */
const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, 'http://x');
  try {
    if (url.pathname.startsWith('/api/')) return await api(req, res, url);
    if (url.pathname === '/' || url.pathname === '/index.html') return home(req, res);
    if (url.pathname === '/favicon.ico') { res.writeHead(302, { Location: '/assets/icon.svg' }); return res.end(); }
    if (url.pathname.startsWith('/assets/')) return serveOwn(res, url);
    if (serveStatic(req, res, url)) return;
    send(res, 404, 'Bulunamadı', 'text/plain; charset=utf-8');
  } catch (e) {
    console.error(e);
    if (!res.headersSent) send(res, 500, { error: 'Sunucu hatası' }); else res.end();
  }
});
server.listen(PORT, HOST, () => {
  console.log(`Renstek Server v${VERSION} çalışıyor (${PLATFORM}, Node.js ${process.versions.node})`);
  console.log(`  Uygulamalar: ${APPS_DIR}`);
  console.log(`  Veriler:     ${DATA_DIR}`);
  for (const ip of lanAddresses()) console.log(`  Adres:       http://${ip}:${PORT}/`);
  try { backup(false); } catch (e) {}
});
const stop = () => { try { backup(true); } catch (e) {} server.close(); db.close(); process.exit(0); };
process.on('SIGINT', stop); process.on('SIGTERM', stop);
