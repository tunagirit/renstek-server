/* =====================================================================
   RenstekSync — Renstek uygulamaları için sunucu eşitleme katmanı
   - Uygulama Renstek Server'dan açıldıysa (aynı adreste /api/health
     cevap veriyorsa) verileri sunucudan alır, değişiklikleri gönderir,
     başka cihazlardaki değişiklikleri anında uygular.
   - data-ro ile verilen anahtarlar (ör. işletme kurulumu) yalnızca okunur:
     sunucudan alınır, cihazdan asla gönderilmez.
   - GitHub Pages ya da dosyadan açıldıysa hiçbir şey yapmaz (demo modu).
   - Bağlantı koparsa değişiklikler tarayıcıda bekler, bağlantı gelince
     gönderilir. Aynı anda yapılan değişiklikler birleştirilir.
   Kaynak: github.com/tunagirit/renstek-server/client/renstek-sync.js
   ===================================================================== */
(function () {
  'use strict';
  const KEYS = (document.currentScript && document.currentScript.dataset.keys || '').split(',').map(s => s.trim()).filter(Boolean);
  const APP = (document.currentScript && document.currentScript.dataset.app) || 'app';
  const RO = (document.currentScript && document.currentScript.dataset.ro || '').split(',').map(s => s.trim()).filter(Boolean);
  const ALL = KEYS.concat(RO);
  const META = k => '__rs_meta:' + k;
  const store = window.localStorage;
  const rawSet = Storage.prototype.setItem;
  const rawGet = Storage.prototype.getItem;
  const CLIENT = (() => { let id = sessionStorage.getItem('__rs_client'); if (!id) { id = Math.random().toString(36).slice(2) + Date.now().toString(36); sessionStorage.setItem('__rs_client', id); } return id; })();
  const S = { mode: 'demo', online: false, pending: new Set(), meta: {}, chain: {}, timers: {}, listeners: new Set() };
  const api = { mode: () => S.mode, online: () => S.online, onStatus: fn => S.listeners.add(fn), ready: null, flush: () => Promise.all(KEYS.map(k => queue(k))) };
  api.ro = RO.slice();
  window.RenstekSync = api;

  const offlineHost = /(^|\.)github\.io$/i.test(location.hostname) || location.protocol === 'file:';
  if (offlineHost || !KEYS.length || !window.fetch) { api.ready = Promise.resolve(); return; }

  /* ---------- JSON fark ve birleştirme ---------- */
  const isObj = v => v && typeof v === 'object' && !Array.isArray(v);
  const same = (a, b) => a === b || JSON.stringify(a) === JSON.stringify(b);
  function diff(base, cur, path = [], ops = []) {
    if (same(base, cur)) return ops;
    if (isObj(base) && isObj(cur)) {
      for (const k of new Set([...Object.keys(base), ...Object.keys(cur)])) {
        if (!(k in cur)) ops.push({ op: 'del', path: [...path, k] });
        else if (!(k in base)) ops.push({ op: 'set', path: [...path, k], value: cur[k] });
        else diff(base[k], cur[k], [...path, k], ops);
      }
      return ops;
    }
    if (Array.isArray(base) && Array.isArray(cur) && cur.length > base.length && same(base, cur.slice(0, base.length))) {
      ops.push({ op: 'append', path, value: cur.slice(base.length) }); return ops;
    }
    if (typeof base === 'number' && typeof cur === 'number' && path[path.length - 1] === 'seq') { ops.push({ op: 'inc', path, value: cur - base }); return ops; }
    ops.push({ op: 'set', path, value: cur }); return ops;
  }
  function apply(doc, ops) {
    for (const o of ops) {
      if (!o.path.length) { if (o.op === 'set') doc = JSON.parse(JSON.stringify(o.value)); continue; }
      let t = doc; const p = o.path;
      for (let i = 0; i < p.length - 1; i++) { if (!isObj(t[p[i]]) && !Array.isArray(t[p[i]])) t[p[i]] = {}; t = t[p[i]]; }
      const k = p[p.length - 1];
      if (o.op === 'del') { if (Array.isArray(t)) t.splice(+k, 1); else delete t[k]; }
      else if (o.op === 'set') t[k] = JSON.parse(JSON.stringify(o.value));
      else if (o.op === 'append') { if (Array.isArray(t[k])) t[k].push(...JSON.parse(JSON.stringify(o.value))); else t[k] = JSON.parse(JSON.stringify(o.value)); }
      else if (o.op === 'inc') t[k] = (typeof t[k] === 'number' ? t[k] : 0) + o.value;
    }
    return doc;
  }

  /* ---------- yerel kayıt ---------- */
  function loadMeta(k) { try { return JSON.parse(rawGet.call(store, META(k)) || 'null') || { version: 0, snap: null }; } catch (e) { return { version: 0, snap: null }; } }
  function saveMeta(k) { try { rawSet.call(store, META(k), JSON.stringify(S.meta[k])); } catch (e) { console.warn('RenstekSync: yerel alan dolu', e); } }
  function writeLocal(k, text) {
    const old = rawGet.call(store, k);
    if (old === text) return;
    rawSet.call(store, k, text);
    if (S.booted) window.dispatchEvent(new StorageEvent('storage', { key: k, oldValue: old, newValue: text, storageArea: store, url: location.href }));
  }
  Storage.prototype.setItem = function (k, v) {
    rawSet.call(this, k, v);
    if (this === store && KEYS.includes(k) && S.mode === 'server') schedule(k);
  };

  /* ---------- sunucu ile konuşma ---------- */
  async function req(method, url, body) {
    const r = await fetch(url, { method, headers: body ? { 'Content-Type': 'application/json' } : {}, body: body ? JSON.stringify(body) : undefined, cache: 'no-store' });
    let j = null; try { j = await r.json(); } catch (e) {}
    return { status: r.status, body: j };
  }
  function setOnline(v) { if (S.online === v) return; S.online = v; status(); }
  function status() { const st = { mode: S.mode, online: S.online, pending: S.pending.size }; S.listeners.forEach(fn => { try { fn(st); } catch (e) {} }); pill(st); }

  function schedule(k) { S.pending.add(k); clearTimeout(S.timers[k]); S.timers[k] = setTimeout(() => queue(k), 120); status(); }
  function queue(k) { S.chain[k] = (S.chain[k] || Promise.resolve()).then(() => sync(k)).catch(() => {}); return S.chain[k]; }

  // Yerel değişiklikleri sunucudaki son halin üzerine uygular ve gönderir.
  async function sync(k) {
    for (let attempt = 0; attempt < 6; attempt++) {
      const m = S.meta[k], local = rawGet.call(store, k);
      if (local == null) { S.pending.delete(k); status(); return; }
      if (m.snap === local) { S.pending.delete(k); status(); return; }
      let res;
      try { res = await req('PUT', `/api/docs/${encodeURIComponent(k)}`, { base: m.version, client: CLIENT, data: JSON.parse(local) }); }
      catch (e) { setOnline(false); retryLater(k); return; }
      setOnline(true);
      if (res.status === 200) {
        S.meta[k] = { version: res.body.version, snap: local }; saveMeta(k);
        if (rawGet.call(store, k) === local) { S.pending.delete(k); status(); return; }
        continue;
      }
      if (res.status === 409) { rebase(k, res.body.version, res.body.data); continue; }
      if (res.status === 402 && res.body && 'data' in res.body) {
        // demo süresi doldu: sunucu yeni kayıt kabul etmiyor; cihazdaki değişiklik geri alınır, sunucudaki hal gösterilir
        const text = res.body.data == null ? null : JSON.stringify(res.body.data);
        S.meta[k] = { version: res.body.version || 0, snap: text }; saveMeta(k);
        if (text != null) writeLocal(k, text);
        S.pending.delete(k); status();
        window.dispatchEvent(new CustomEvent('renstek-readonly', { detail: { key: k, error: res.body.error } }));
        return;
      }
      console.warn('RenstekSync: kaydedilemedi', k, res.status, res.body); retryLater(k); return;
    }
    retryLater(k);
  }
  function rebase(k, version, serverData) {
    const m = S.meta[k], local = rawGet.call(store, k);
    let merged;
    if (serverData == null) merged = local != null ? JSON.parse(local) : null;
    else if (m.snap && local != null) merged = apply(JSON.parse(JSON.stringify(serverData)), diff(JSON.parse(m.snap), JSON.parse(local)));
    else merged = serverData;
    S.meta[k] = { version, snap: serverData == null ? null : JSON.stringify(serverData) }; saveMeta(k);
    if (merged != null) writeLocal(k, JSON.stringify(merged));
  }
  function retryLater(k) { S.pending.add(k); status(); clearTimeout(S.timers[k]); S.timers[k] = setTimeout(() => queue(k), 4000); }

  // Salt okunur anahtar: sunucudaki hali aynen alınır; sunucuda yoksa cihazdan da silinir.
  async function pullRO(k) {
    let res;
    try { res = await req('GET', `/api/docs/${encodeURIComponent(k)}`); } catch (e) { setOnline(false); return; }
    setOnline(true);
    if (res.status !== 200 || !res.body) return;
    const text = res.body.data == null ? null : JSON.stringify(res.body.data);
    S.meta[k] = { version: res.body.version || 0, snap: text }; saveMeta(k);
    const old = rawGet.call(store, k);
    if (text == null) { if (old != null) { store.removeItem(k); if (S.booted) window.dispatchEvent(new StorageEvent('storage', { key: k, oldValue: old, newValue: null, storageArea: store, url: location.href })); } }
    else writeLocal(k, text);
  }
  // Sunucudaki yeni sürümü çeker; bekleyen yerel değişiklik varsa üzerine uygular.
  async function pull(k) {
    if (RO.includes(k)) return pullRO(k);
    let res;
    try { res = await req('GET', `/api/docs/${encodeURIComponent(k)}`); } catch (e) { setOnline(false); return; }
    setOnline(true);
    const m = S.meta[k], local = rawGet.call(store, k);
    if (res.status === 404 || (res.status === 200 && res.body && res.body.version === 0 && res.body.data == null)) {
      if (m.version !== 0) { S.meta[k] = { version: 0, snap: null }; saveMeta(k); }
      if (local != null) schedule(k);
      return;
    }
    if (res.status !== 200) return;
    if (res.body.version === m.version && m.snap === local) return;
    const dirty = local != null && m.snap != null && local !== m.snap;
    if (dirty) { rebase(k, res.body.version, res.body.data); schedule(k); }
    else { const text = JSON.stringify(res.body.data); S.meta[k] = { version: res.body.version, snap: text }; saveMeta(k); writeLocal(k, text); }
  }

  /* ---------- canlı olaylar ---------- */
  function listen() {
    const es = new EventSource(`/api/events?app=${encodeURIComponent(APP)}&client=${CLIENT}`);
    es.addEventListener('hello', e => { setOnline(true); const d = JSON.parse(e.data); RO.forEach(k => { const s = (d.docs || []).find(x => x.key === k); if ((s ? s.version : 0) !== S.meta[k].version) S.chain[k] = (S.chain[k] || Promise.resolve()).then(() => pull(k)).catch(() => {}); }); KEYS.forEach(k => { const s = (d.docs || []).find(x => x.key === k); if (!s || s.version !== S.meta[k].version || S.pending.has(k)) S.chain[k] = (S.chain[k] || Promise.resolve()).then(() => sync(k)).then(() => pull(k)).catch(() => {}); }); });
    es.addEventListener('doc', e => { const d = JSON.parse(e.data); if (!ALL.includes(d.key) || d.client === CLIENT || d.version === S.meta[d.key].version) return; S.chain[d.key] = (S.chain[d.key] || Promise.resolve()).then(() => pull(d.key)).catch(() => {}); });
    es.onerror = () => setOnline(false);
  }
  addEventListener('online', () => KEYS.forEach(queue));
  addEventListener('beforeunload', e => { if (S.pending.size) { KEYS.forEach(queue); e.preventDefault(); e.returnValue = ''; } });

  /* ---------- durum etiketi (yalnızca sorun varken görünür) ---------- */
  let pillEl, pillT;
  function pill(st) {
    clearTimeout(pillT);
    const bad = st.mode === 'server' && (!st.online || st.pending);
    pillT = setTimeout(() => {
      if (!pillEl) { pillEl = document.createElement('div'); pillEl.setAttribute('role', 'status'); pillEl.style.cssText = 'position:fixed;left:50%;top:10px;transform:translateX(-50%);z-index:9999;padding:6px 12px;border-radius:999px;font:500 12.5px Inter,system-ui,sans-serif;box-shadow:0 4px 14px rgba(0,0,0,.18);display:none;align-items:center;gap:7px;pointer-events:none'; document.body && document.body.appendChild(pillEl); }
      if (!bad) { pillEl.style.display = 'none'; return; }
      pillEl.style.display = 'flex';
      pillEl.style.background = st.online ? '#111827' : '#7c2d12'; pillEl.style.color = '#fff';
      pillEl.innerHTML = `<span style="width:7px;height:7px;border-radius:50%;background:${st.online ? '#F26B1F' : '#fbbf24'}"></span>` + (st.online ? 'Kaydediliyor…' : 'Sunucuya bağlanılamıyor · değişiklikler bu cihazda bekliyor');
    }, bad && st.online ? 1500 : bad ? 600 : 0);
  }

  /* ---------- açılış ---------- */
  api.ready = (async () => {
    let h = null;
    try {
      const ctl = new AbortController(); const t = setTimeout(() => ctl.abort(), 2500);
      const r = await fetch('/api/health', { cache: 'no-store', signal: ctl.signal }); clearTimeout(t);
      if (r.ok) h = await r.json();
    } catch (e) {}
    if (!h || h.app !== 'renstek-server') return; // demo modu
    S.mode = 'server'; S.online = true;
    ALL.forEach(k => { S.meta[k] = loadMeta(k); });
    await Promise.all(ALL.map(k => pull(k)));
    S.booted = true;
    listen(); status();
    // Açılıştan önce bekleyen yerel değişiklikleri gönder
    KEYS.forEach(k => { if (rawGet.call(store, k) != null && rawGet.call(store, k) !== S.meta[k].snap) schedule(k); });
  })().catch(e => { console.warn('RenstekSync:', e); });
})();
