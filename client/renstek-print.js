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
    q.st = ok ? 'ok' : 'fail'; q.done = Date.now(); if (info.ref) q.ref = String(info.ref).slice(0, 40); if (info.msg) q.msg = String(info.msg).slice(0, 80);
    if (ok) {
      const pay = { m: 'card', amt: q.amt, term: q.tn, at: q.done }; if (q.ref) pay.ref = q.ref;
      if (q.who) pay.who = q.who; if (q.part) { pay.part = true; ck.split = q.n; }
      (ck.pays = ck.pays || []).push(pay);
    }
    return q;
  }
  const cancel = ck => { if (ck && ck.preq && ck.preq.st === 'wait') { ck.preq.st = 'cancel'; ck.preq.done = Date.now(); } };
  /* Android POS cihazında yerel ödeme köprüsü (cihaz markasına özel APK sürümünde) varsa onu kullanır */
  const nativePay = () => window.RenstekPay && typeof window.RenstekPay.pay === 'function' ? window.RenstekPay : null;

  window.RenstekPrint = { setup, printers, terminals, online, htmlToJobs, send, print, request, settle, cancel, nativePay };
})();
