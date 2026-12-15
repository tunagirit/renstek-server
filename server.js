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
const activity = require('./lib/activity');

const VERSION = '1.1.0';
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

/* ---------- işlem kayıtları (kim, ne zaman, ne yaptı) ---------- */
db.exec(`CREATE TABLE IF NOT EXISTS log (id INTEGER PRIMARY KEY AUTOINCREMENT, t INTEGER NOT NULL, app TEXT NOT NULL, kind TEXT, who TEXT, place TEXT,
    text TEXT NOT NULL, detail TEXT, ref TEXT, client TEXT, s TEXT);
  CREATE INDEX IF NOT EXISTS log_t ON log (t);
  CREATE TABLE IF NOT EXISTS settings (k TEXT PRIMARY KEY, v TEXT NOT NULL);`);
const qSetGet = db.prepare('SELECT v FROM settings WHERE k = ?');
const qSetPut = db.prepare('INSERT INTO settings (k, v) VALUES (?, ?) ON CONFLICT (k) DO UPDATE SET v = excluded.v');
const getSetting = (k, d) => { const r = qSetGet.get(k); return r ? JSON.parse(r.v) : d; };
const setSetting = (k, v) => qSetPut.run(k, JSON.stringify(v));
const RETENTION = { 7: '1 hafta', 30: '1 ay', 90: '3 ay', 365: '1 yıl', 0: 'Süresiz (silme)' };
const retention = () => { const d = +getSetting('logRetentionDays', 365); return d in RETENTION ? d : 365; };
const qLogIns = db.prepare('INSERT INTO log (t, app, kind, who, place, text, detail, ref, client, s) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)');
const qLogPrune = db.prepare('DELETE FROM log WHERE t < ?');
const qLogStats = db.prepare('SELECT count(*) AS count, min(t) AS oldest, max(t) AS newest FROM log');
const qLogPeople = db.prepare("SELECT who, count(*) AS n FROM log WHERE who <> '' GROUP BY who ORDER BY n DESC LIMIT 200");
const LOGGED = new Set(['renstek-pos-v1', 'renstek-pms-v1']);

function recordActivity(key, prevJson, next, client) {
  if (!LOGGED.has(key) || !prevJson) return 0;
  let events;
  try { events = activity.extract(key, JSON.parse(prevJson), next, { src: clientApps.get(client) || '' }); } catch (e) { console.error('Kayıt çıkarılamadı:', e.message); return 0; }
  if (!events.length) return 0;
  const now = Date.now();
  db.exec('BEGIN');
  try {
    for (const e of events) {
      const t = e.t && Math.abs(now - e.t) < 7 * 864e5 ? e.t : now;
      qLogIns.run(t, e.app, e.kind || '', e.who || '', e.place || '', e.text, e.detail || '', e.ref || '', client || '',
        [e.who, e.place, e.text, e.detail].join(' ').toLocaleLowerCase('tr'));
    }
    db.exec('COMMIT');
  } catch (e) { db.exec('ROLLBACK'); console.error('Kayıt yazılamadı:', e.message); return 0; }
  broadcast('log', { added: events.length }, c => c.app === 'log' || c.app === 'home');
  return events.length;
}
function pruneLog() {
  const days = retention();
  if (!days) return 0;
  const n = qLogPrune.run(Date.now() - days * 864e5).changes;
  if (n) console.log(`${n} eski işlem kaydı silindi (saklama süresi: ${RETENTION[days]})`);
  return n;
}
setInterval(() => { try { pruneLog(); } catch (e) { console.error('Kayıt temizliği:', e.message); } }, 36e5).unref();

function logQuery(sp) {
  const where = [], args = [];
  const num = k => { const v = +sp.get(k); return Number.isFinite(v) && v > 0 ? v : null; };
  if (num('from') != null) { where.push('t >= ?'); args.push(num('from')); }
  if (num('to') != null) { where.push('t < ?'); args.push(num('to')); }
  for (const k of ['app', 'who', 'kind']) { const v = sp.get(k); if (v) { where.push(k + ' = ?'); args.push(v); } }
  const q = (sp.get('q') || '').trim().toLocaleLowerCase('tr');
  if (q) for (const w of q.split(/\s+/).slice(0, 6)) { where.push("s LIKE ? ESCAPE '\\'"); args.push('%' + w.replace(/[\\%_]/g, m => '\\' + m) + '%'); }
  return { sql: where.length ? ' WHERE ' + where.join(' AND ') : '', args };
}
const csvCell = v => { const s = String(v == null ? '' : v); return /[";\n\r]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s; };
const APP_NAMES = { pos: 'POS', pms: 'PMS', server: 'Sunucu' };

/* ---------- işletme kurulumu (otel katları, satış noktaları, masalar, personel) ----------
   Kurulum renstek-setup-v1 belgesinde durur; cihazlar yalnızca okur ve kendi verilerine uygular.
   Yönetici şifresi belirlendikten sonra kurulumu yalnızca şifreyi bilen değiştirebilir. */
const SETUP_KEY = 'renstek-setup-v1';
const hashPass = (pass, salt) => crypto.scryptSync(String(pass), salt, 32).toString('hex');
const hasPass = () => !!getSetting('adminPass', null);
function passOk(pass) {
  const p = getSetting('adminPass', null);
  if (!p) return true;
  if (typeof pass !== 'string' || !pass) return false;
  const a = Buffer.from(hashPass(pass, p.salt), 'hex'), b = Buffer.from(p.hash, 'hex');
  return a.length === b.length && crypto.timingSafeEqual(a, b);
}
const fails = new Map(); // IP → { n, t } (art arda yanlış şifre denemelerini yavaşlatır)
function tooMany(req) { const f = fails.get(req.socket.remoteAddress); return f && f.n >= 5 && Date.now() - f.t < 5 * 6e4; }
function failed(req) { const ip = req.socket.remoteAddress, f = fails.get(ip); fails.set(ip, { n: f && Date.now() - f.t < 5 * 6e4 ? f.n + 1 : 1, t: Date.now() }); if (fails.size > 500) fails.delete(fails.keys().next().value); }
function adminCheck(req, res) {
  if (!hasPass()) return true;
  if (tooMany(req)) { send(res, 429, { error: 'Çok fazla yanlış deneme. 5 dakika sonra tekrar deneyin.' }); return false; }
  const h = req.headers['x-renstek-admin'];
  let pass = ''; try { pass = h ? decodeURIComponent(h) : ''; } catch (e) {}
  if (passOk(pass)) { fails.delete(req.socket.remoteAddress); return true; }
  failed(req); send(res, 401, { error: 'Yönetici şifresi yanlış' }); return false;
}
function setupInfo() {
  const r = qGet.get(SETUP_KEY); let d = null; try { d = r && JSON.parse(r.data); } catch (e) {}
  return { done: !!(d && d.done), hasPass: hasPass(), version: r ? r.version : 0, updated: r ? r.updated : 0, name: d && d.name || '', biz: d && d.biz || '' };
}
function setupSummary(d) {
  const rooms = (d.floors || []).reduce((a, f) => a + Object.keys(f.rooms || {}).length, 0);
  const tables = (d.outlets || []).reduce((a, o) => a + (o.areas || []).reduce((b, x) => b + (+x.cnt || 0), 0), 0);
  return [d.biz !== 'rest' ? `${(d.floors || []).length} kat, ${rooms} oda` : '', d.biz !== 'hotel' ? `${(d.outlets || []).length} satış noktası, ${tables} masa` : '', `${(d.staff || []).length} garson`].filter(Boolean).join(' · ');
}

/* ---------- canlı bağlantılar (SSE) ---------- */
const clients = new Set();
const clientApps = new Map(); // cihaz kimliği → uygulama (kayıtlarda kimin yaptığını bulmak için)
function rememberApp(id, app) { clientApps.delete(id); clientApps.set(id, app); if (clientApps.size > 2000) clientApps.delete(clientApps.keys().next().value); }
function broadcast(event, payload, only) {
  const msg = `event: ${event}\ndata: ${JSON.stringify(payload)}\n\n`;
  for (const c of clients) { if (only && !only(c)) continue; try { c.res.write(msg); } catch (e) {} }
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
    clients.add(c); rememberApp(c.id, c.app);
    res.write(`retry: 2000\nevent: hello\ndata: ${JSON.stringify({ docs: qMeta.all().map(r => ({ key: r.key, version: r.version })) })}\n\n`);
    broadcast('clients', { count: clients.size });
    req.on('close', () => { clients.delete(c); broadcast('clients', { count: clients.size }); });
    return;
  }

  /* --- işlem kayıtları --- */
  if (parts[1] === 'log') {
    if (parts.length === 2 && req.method === 'GET') {
      const { sql, args } = logQuery(url.searchParams);
      const limit = Math.min(500, Math.max(1, +url.searchParams.get('limit') || 100)), offset = Math.max(0, +url.searchParams.get('offset') || 0);
      const items = db.prepare(`SELECT id, t, app, kind, who, place, text, detail, ref FROM log${sql} ORDER BY t DESC, id DESC LIMIT ? OFFSET ?`).all(...args, limit + 1, offset);
      const total = db.prepare(`SELECT count(*) AS n FROM log${sql}`).get(...args).n;
      return send(res, 200, { items: items.slice(0, limit), more: items.length > limit, total });
    }
    if (parts[2] === 'csv' && req.method === 'GET') {
      const { sql, args } = logQuery(url.searchParams);
      const rows = db.prepare(`SELECT t, app, who, place, text, detail FROM log${sql} ORDER BY t DESC, id DESC LIMIT 200000`).all(...args);
      const pad = n => String(n).padStart(2, '0'), ts = t => { const d = new Date(t); return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`; };
      const lines = ['Zaman;Uygulama;Kişi;Yer;İşlem;Ayrıntı', ...rows.map(r => [ts(r.t), APP_NAMES[r.app] || r.app, r.who, r.place, r.text, r.detail].map(csvCell).join(';'))];
      return send(res, 200, '﻿' + lines.join('\r\n') + '\r\n', 'text/csv; charset=utf-8',
        { 'Content-Disposition': `attachment; filename="renstek-kayitlar-${new Date().toISOString().slice(0, 10)}.csv"` });
    }
    if (parts[2] === 'meta' && req.method === 'GET')
      return send(res, 200, { ...qLogStats.get(), retention: retention(), options: [7, 30, 90, 365, 0].map(d => ({ days: d, name: RETENTION[d] })), people: qLogPeople.all().map(r => r.who) });
    if (parts.length === 2 && req.method === 'DELETE') {
      const n = db.prepare('DELETE FROM log').run().changes;
      broadcast('log', { cleared: n }, c => c.app === 'log' || c.app === 'home');
      return send(res, 200, { deleted: n });
    }
  }
  if (parts[1] === 'settings') {
    if (req.method === 'GET') return send(res, 200, { logRetentionDays: retention() });
    if (req.method === 'PUT') {
      let body; try { body = JSON.parse(await readBody(req)); } catch (e) { return send(res, 400, { error: 'Geçersiz JSON' }); }
      if (body.logRetentionDays != null) {
        if (!(String(body.logRetentionDays) in RETENTION)) return send(res, 400, { error: 'Geçersiz saklama süresi' });
        setSetting('logRetentionDays', +body.logRetentionDays);
      }
      const pruned = pruneLog();
      broadcast('log', { pruned }, c => c.app === 'log' || c.app === 'home');
      return send(res, 200, { logRetentionDays: retention(), pruned });
    }
  }

  if (parts[1] === 'setup') {
    if (parts.length === 2 && req.method === 'GET') return send(res, 200, setupInfo());
    if (parts[2] === 'login' && req.method === 'POST') {
      if (tooMany(req)) return send(res, 429, { error: 'Çok fazla yanlış deneme. 5 dakika sonra tekrar deneyin.' });
      let body = {}; try { body = JSON.parse(await readBody(req) || '{}'); } catch (e) {}
      if (passOk(body.pass)) { fails.delete(req.socket.remoteAddress); return send(res, 200, { ok: true }); }
      failed(req); return send(res, 401, { error: 'Yönetici şifresi yanlış' });
    }
    if (parts[2] === 'password' && req.method === 'POST') {
      if (!adminCheck(req, res)) return;
      let body = {}; try { body = JSON.parse(await readBody(req) || '{}'); } catch (e) {}
      if (typeof body.pass !== 'string' || body.pass.length < 4 || body.pass.length > 200) return send(res, 400, { error: 'Şifre en az 4 karakter olmalı' });
      const salt = crypto.randomBytes(16).toString('hex');
      setSetting('adminPass', { salt, hash: hashPass(body.pass, salt) });
      return send(res, 200, { ok: true });
    }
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
    if (key === SETUP_KEY && req.method !== 'GET' && !adminCheck(req, res)) return;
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
      if (cur) recordActivity(key, cur.data, body.data, client);
      if (key === SETUP_KEY) {
        try { qLogIns.run(now, 'server', 'setup', 'Yönetici', '', 'İşletme kurulumu kaydedildi', setupSummary(body.data), '', client, ('yönetici işletme kurulumu kaydedildi ' + setupSummary(body.data)).toLocaleLowerCase('tr')); broadcast('log', { added: 1 }, c => c.app === 'log' || c.app === 'home'); } catch (e) {}
        broadcast('setup', setupInfo());
      }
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

const SETUP_ICON = '<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><path d="M14 17.5h7M17.5 14v7"/></svg>';
const LOG_ICON = '<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6M8 13h8M8 17h5"/></svg>';
function home(req, res) {
  const port = PORT, ips = lanAddresses(), docs = qMeta.all(), logStats = qLogStats.get(), su = setupInfo();
  const BIZ = { hotel: 'Otel', rest: 'Restoran / kafe', both: 'Otel + restoran' };
  const setupCard = su.done
    ? `<a class="app" href="/kurulum" style="margin-top:16px"><span class="lg">${SETUP_ICON}</span><span><b>İşletme kurulumu</b><small>${esc(su.name || 'İşletme')} · ${BIZ[su.biz] || ''} · katlar, masalar ve personeli düzenle</small></span></a>`
    : `<a class="app setup" href="/kurulum"><span class="lg">${SETUP_ICON}</span><span><b>Kurulum modu: işletmenizi tasarlayın</b><small>Otel katlarını blok blok çizin, satış noktalarını, masaları ve garsonları ekleyin. Kurulum bitene kadar uygulamalar demo verilerle açılır.</small></span><span class="go">Başla →</span></a>`;
  const host = req.headers.host || `localhost:${port}`;
  const appRows = Object.entries(APPS).map(([id, n]) => {
    const ok = fs.existsSync(path.join(APPS_DIR, id, 'index.html'));
    return `<a class="app" href="/${id}/"><img src="/${id}/assets/icon.svg" alt=""><span><b>${esc(n)}</b><small>${ok ? 'http://' + esc(host) + '/' + id + '/' : 'Klasör bulunamadı: ' + esc(path.join(APPS_DIR, id))}</small></span></a>`;
  }).join('');
  send(res, 200, `<!DOCTYPE html><html lang="tr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Renstek Server</title><link rel="icon" href="/assets/icon.svg"><link rel="apple-touch-icon" href="/assets/icon-180.png"><meta name="theme-color" content="#F26B1F"><link href="https://fonts.googleapis.com/css2?family=Inter:wght@400..700&family=Space+Grotesk:wght@600&display=swap" rel="stylesheet">
<style>:root{color-scheme:light dark}body{margin:0;font-family:Inter,system-ui,-apple-system,'Segoe UI',sans-serif;background:#f7f8fa;color:#111827}
@media (prefers-color-scheme:dark){body{background:#0d1117;color:#e6e9ef}.card,.app{background:#141a22!important;border-color:#242c38!important}small,.m{color:#97a0ae!important}.app .lg{background:#3a1f0e;color:#ff8a3d}}
main{max-width:640px;margin:0 auto;padding:32px 18px}.hd{display:flex;align-items:center;gap:14px}.hd img{width:52px;height:52px}h1{font-family:"Space Grotesk",Inter,system-ui,sans-serif;font-size:26px;font-weight:600;margin:0;letter-spacing:-.025em}h1 span{color:#F26B1F}.m{color:#5b6472;font-size:14px;margin:4px 0 22px}
.app{display:flex;gap:12px;align-items:center;padding:12px;border:1px solid #e3e7ed;border-radius:10px;background:#fff;text-decoration:none;color:inherit;margin-bottom:8px}
.app img,.app .lg{width:40px;height:40px;border-radius:9px;flex:none}.app .lg{display:grid;place-items:center;background:#fff0e6;color:#e05a0c}.app b{display:block}.app small{color:#5b6472;font-size:12.5px}
.card{border:1px solid #e3e7ed;border-radius:10px;background:#fff;padding:14px 16px;margin-top:16px;font-size:14px}.card h2{font-size:13px;margin:0 0 8px;text-transform:uppercase;letter-spacing:.05em;color:#5b6472}
table{width:100%;border-collapse:collapse;font-size:13px}td{padding:5px 0;border-top:1px solid rgba(127,127,127,.2)}td.r{text-align:right}
.app.setup{border:1.5px solid #F26B1F;background:#fff7f1;margin-bottom:22px}.app.setup .go{margin-left:auto;color:#e05a0c;font-weight:600;white-space:nowrap}@media (prefers-color-scheme:dark){.app.setup{background:#24160d!important;border-color:#F26B1F!important}}
.dot{display:inline-block;width:8px;height:8px;border-radius:50%;background:#15803d;margin-right:6px}a.btn{display:inline-block;margin-top:10px;color:#e05a0c;font-weight:600}</style></head>
<body><main>${su.done ? '' : setupCard}<div class="hd"><img src="/assets/icon.svg" alt=""><div><h1>renstek <span>server</span></h1><p class="m" style="margin:2px 0 0"><span class="dot"></span>Çalışıyor · v${VERSION} · <span id="cl">${clients.size}</span> bağlı cihaz</p></div></div><div style="height:22px"></div>
${appRows}${su.done ? setupCard : ''}
<div class="card"><h2>Bu ağdan bağlanmak için</h2>${ips.length ? ips.map(ip => `<div>http://${esc(ip)}:${port}/</div>`).join('') : 'Ağ adresi bulunamadı'}<div class="m" style="margin:6px 0 0">Telefon ve bilgisayarlar bu sunucuyla aynı ağda (Wi-Fi veya kablo) olmalı.</div></div>
<a class="app" href="/kayitlar" style="margin-top:16px"><span class="lg">${LOG_ICON}</span><span><b>İşlem kayıtları</b><small>${logStats.count.toLocaleString('tr-TR')} kayıt · saklama: ${RETENTION[retention()]} · kim, ne zaman, ne sipariş etti</small></span></a>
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
    if (url.pathname === '/kurulum' || url.pathname === '/kurulum/') return fs.readFile(path.join(__dirname, 'web', 'kurulum.html'), (e, b) => e ? send(res, 500, 'kurulum.html bulunamadı', 'text/plain; charset=utf-8') : send(res, 200, b, 'text/html; charset=utf-8'));
    if (url.pathname === '/kayitlar' || url.pathname === '/kayitlar/') return fs.readFile(path.join(__dirname, 'web', 'kayitlar.html'), (e, b) => e ? send(res, 500, 'kayitlar.html bulunamadı', 'text/plain; charset=utf-8') : send(res, 200, b, 'text/html; charset=utf-8'));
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
  try { pruneLog(); } catch (e) {}
});
const stop = () => { try { backup(true); } catch (e) {} server.close(); db.close(); process.exit(0); };
process.on('SIGINT', stop); process.on('SIGTERM', stop);
