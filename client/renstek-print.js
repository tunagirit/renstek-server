/* =====================================================================
   Renstek fiş yazıcısı ve ödeme (kart) cihazı yardımcıları
   Kaynak: github.com/tunagirit/renstek-server/client/renstek-print.js
   Yazıcılar ve ödeme cihazları sunucunun kurulum sayfasında tanımlanır
   (renstek-setup-v1 → printers, terminals).
   ===================================================================== */
(function () {
  'use strict';
  const SETUP = 'renstek-setup-v1';
  const setup = () => { try { const c = JSON.parse(localStorage.getItem(SETUP) || 'null'); return c && c.done ? c : null; } catch (e) { return null; } };
  const forOutlet = (x, outlet) => !x.outlet || !outlet || x.outlet === outlet;
  const printers = (role, outlet) => ((setup() || {}).printers || []).filter(p => (!role || (p.roles || []).includes(role)) && forOutlet(p, outlet));
  const terminals = outlet => ((setup() || {}).terminals || []).filter(t => forOutlet(t, outlet));
  const online = () => !!(window.RenstekSync && RenstekSync.mode && RenstekSync.mode() === 'server');

  /* Uygulamanın fiş HTML'ini (.receipt) yazıcı satırlarına çevirir: .c ortalı, .r2 sol/sağ, hr çizgi, .big büyük, b kalın */
  function htmlToJobs(html) {
    const box = document.createElement('div'); box.innerHTML = html;
    const recs = box.querySelectorAll('.receipt'), jobs = [];
    const tl = t => t.replace(/(-?)₺\s?(-?[\d.,]+)/g, '$1$2 TL');
    const txt = n => tl((n.textContent || '').replace(/\s+/g, ' ').trim());
    (recs.length ? [...recs] : [box]).forEach(r => {
      const out = [];
      const walk = el => {
        for (const n of el.childNodes) {
          if (n.nodeType === 3) { const t = txt(n); if (t) out.push({ l: t }); continue; }
          if (n.nodeType !== 1) continue;
          const c = n.classList;
          if (n.tagName === 'HR') out.push({ hr: true });
          else if (n.tagName === 'BR') continue;
          else if (c.contains('r2')) { const k = [...n.children]; const a = k[0], b = k[1]; out.push({ l: a ? txt(a) : txt(n), r: b ? txt(b) : '', b: (a && a.tagName === 'B') || (b && b.tagName === 'B') }); }
          else if (c.contains('c')) {
            let seg = [], bold = false; const flush = () => { const t = tl(seg.join('').replace(/\s+/g, ' ').trim()); if (t) out.push({ l: t, a: 'c', b: bold || c.contains('big'), big: c.contains('big') }); seg = []; bold = false; };
            for (const m of n.childNodes) { if (m.nodeName === 'BR') flush(); else { if (m.nodeName === 'B') bold = true; seg.push(m.textContent || ''); } }
            flush();
          }
          else if (c.contains('kl')) for (const m of n.children) out.push(m.tagName === 'B' ? { l: txt(m), b: true, big: true } : { l: '  ' + txt(m), b: m.classList.contains('x') });
          else if (c.contains('md')) out.push({ l: '   ' + txt(n) });
          else if (n.style && n.style.height && !txt(n)) out.push({ feed: 1 });
          else if (n.children.length) walk(n);
          else { const t = txt(n); if (t) out.push({ l: t, b: n.tagName === 'B' }); }
        }
      };
      walk(r);
      if (window.RenstekDemo && RenstekDemo.licensed && !RenstekDemo.licensed()) out.push({ hr: true }, { l: 'DEMO SÜRÜM - geçerli belge değildir', a: 'c', b: true });
      jobs.push(out);
    });
    return jobs;
  }

  async function send(p, html, opt = {}) {
    for (const lines of htmlToJobs(html)) {
      const r = await fetch('/api/print', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ printer: p.id, lines, cut: true, drawer: !!opt.drawer }) });
      const j = await r.json().catch(() => ({}));
      if (!r.ok) throw new Error(j.error || 'Yazdırılamadı');
    }
    return p.n;
  }
  /* role ('bill' | 'kitchen') için tanımlı yazıcıya gönderir. Yazıcı yoksa false döner (uygulama kendi yazdırma penceresini açar). */
  async function print(role, outlet, html, opt) {
    const p = online() && printers(role, outlet)[0];
    if (!p) return false;
    await send(p, html, opt);
    return p;
  }

  /* ---------- ödeme cihazı istekleri (adisyonun içinde: ck.preq) ---------- */
  const pid = () => 'PR' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5);
  /* yeni istek: { id, amt, tid, tn, kind, st: 'wait', at, by, who?, part?, n? } */
  function request(ck, term, amt, by, extra = {}) {
    ck.preq = Object.assign({ id: pid(), amt: Math.round(amt * 100) / 100, tid: term.id, tn: term.n, kind: term.kind || 'classic', st: 'wait', at: Date.now(), by: by || '' }, extra);
    return ck.preq;
  }
  /* sonucu adisyona işler: onaylanırsa kart ödemesi eklenir */
  function settle(ck, ok, info = {}) {
    const q = ck && ck.preq; if (!q || q.st !== 'wait') return null;
    q.st = ok ? 'ok' : 'fail'; q.done = Date.now(); if (info.ref) q.ref = String(info.ref).slice(0, 40); if (info.msg) q.msg = String(info.msg).slice(0, 160);
    if (ok) {
      const pay = { m: 'card', amt: q.amt, term: q.tn, at: q.done }; if (q.ref) pay.ref = q.ref;
      if (q.who) pay.who = q.who; if (q.part) { pay.part = true; ck.split = q.n; }
      (ck.pays = ck.pays || []).push(pay);
    }
    return q;
  }
  /* ---------- Ingenico yazarkasa POS (sunucu üzerinden, GMP3) ----------
     Adisyonun tamamı mali fişe yazılır; daha önce alınan nakit fişe nakit olarak, kalan kartla alınır. */
  const kr = x => Math.round(x * 100);
  function gmpLines(ck, st, tot) {
    const rate = l => +(((st && st.cats) || []).find(c => c.id === l.cat) || { vat: 10 }).vat;
    const lines = ck.lines.filter(l => l.qty > 0 && l.price > 0).map(l => {
      const whole = Number.isInteger(l.qty);
      return { name: String(l.n || 'Ürün').slice(0, 32), unit: whole ? kr(l.price) : kr(l.price * l.qty), qty: whole ? l.qty : 1, vat: rate(l), disc: 0 };
    });
    const amt = l => l.unit * l.qty - l.disc;
    const sum = lines.reduce((a, l) => a + amt(l), 0), disc = kr(tot.disc), svc = kr(tot.svc);
    if (disc > 0 && sum > 0) { let left = disc; lines.forEach((l, i) => { const d = Math.min(left, l.unit * l.qty - 1, i === lines.length - 1 ? left : Math.round(disc * l.unit * l.qty / sum)); l.disc = Math.max(0, d); left -= l.disc; }); }
    if (svc > 0) {   // servis ücreti, adisyonda en çok tutarı olan KDV oranıyla
      const by = {}; lines.forEach(l => { by[l.vat] = (by[l.vat] || 0) + amt(l); });
      const vat = +Object.keys(by).sort((a, b) => by[b] - by[a])[0];
      lines.push({ name: 'Servis ücreti', unit: svc, qty: 1, vat, disc: 0 });
    }
    // kuruş yuvarlaması: fiş toplamı adisyonla birebir aynı olmalı
    const total = kr(tot.total), diff = lines.reduce((a, l) => a + amt(l), 0) - total;
    if (diff && lines.length) {
      const one = lines.filter(l => l.qty === 1), x = (one.length ? one : lines).reduce((a, b) => amt(b) > amt(a) ? b : a);
      if (x.qty === 1) x.unit -= diff; else x.disc += diff;
      if (x.disc < 0) { x.unit -= x.disc; x.disc = 0; }
    }
    return { lines, total };
  }
  /* istek hazırlar (ck.preq) ve sunucuya gidecek gövdeyi döner; olmuyorsa { error } */
  function gmpStart(ck, st, tot, term, by, extra = {}) {
    if (!online()) return { error: 'Ingenico cihazı için kasanın Renstek Server\'a bağlı olması gerekir' };
    const pays = ck.pays || [];
    if (pays.some(p => p.m !== 'cash')) return { error: 'Bu adisyonda kart ya da odaya yazılmış ödeme var. Ingenico ile tüm hesap tek mali fişte alınır; kalanı başka yöntemle alın.' };
    const { lines, total } = gmpLines(ck, st, tot);
    const cash = pays.reduce((a, p) => a + kr(p.amt), 0), card = total - cash;
    if (!lines.length || card <= 0) return { error: 'Alınacak tutar yok' };
    const q = request(ck, term, card / 100, by, extra);
    return { q, body: { id: q.id, tid: term.id, lines, total, card, cash } };
  }
  async function gmpSend(body) {
    try {
      const r = await fetch('/api/gmp/sale', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
      return await r.json();
    } catch (e) { return await gmpResult(body.id); }
  }
  async function gmpResult(id) {
    try { return await (await fetch('/api/gmp/result/' + encodeURIComponent(id), { cache: 'no-store' })).json(); }
    catch (e) { return { pending: true, offline: true }; }
  }
  /* sunucunun cevabını adisyona işler; true: istek sonuçlandı */
  function gmpApply(ck, res) {
    const q = ck && ck.preq; if (!q || q.st !== 'wait' || !res || res.pending) return false;
    if (res.missing) { if (Date.now() - q.at < 30000) return false; settle(ck, false, { msg: 'İstek yazarkasaya ulaşmadı' }); return true; }
    if (res.ok) {
      const i = res.info || {};
      settle(ck, true, { ref: i.auth || i.rrn || '', fno: i.fno });
      if (i.fno) q.fno = i.fno; if (i.last4) q.card = i.last4; if (res.warn) q.msg = String(res.warn).slice(0, 160);
      const p = ck.pays[ck.pays.length - 1]; if (i.fno) p.fno = i.fno;
      return true;
    }
    if (res.unknown) { if (!q.unk) { q.unk = true; q.msg = String(res.error || '').slice(0, 200); return true; } return false; }
    settle(ck, false, { msg: res.error || 'Ödeme alınamadı' });
    return true;
  }
  const cancel = ck => { if (ck && ck.preq && ck.preq.st === 'wait') { ck.preq.st = 'cancel'; ck.preq.done = Date.now(); } };
  /* Android POS cihazında yerel ödeme köprüsü (cihaz markasına özel APK sürümünde) varsa onu kullanır */
  const nativePay = () => window.RenstekPay && typeof window.RenstekPay.pay === 'function' ? window.RenstekPay : null;

  window.RenstekPrint = { setup, printers, terminals, online, htmlToJobs, send, print, request, settle, cancel, nativePay, gmpLines, gmpStart, gmpSend, gmpResult, gmpApply };
})();
