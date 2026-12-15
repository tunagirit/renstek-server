/* =====================================================================
   Renstek Server — işlem kayıtları (activity log)
   Bir kayıt (doc) her kaydedildiğinde önceki hâliyle karşılaştırılır ve
   anlamlı olaylar çıkarılır: kim, nerede, ne yaptı.
   ===================================================================== */
'use strict';

const OUTLETS = { rest: 'Restoran', lobby: 'Lobi Bar', pool: 'Havuz Bar', rs: 'Oda servisi' };
const PAY = { cash: 'Nakit', card: 'Kredi kartı', room: 'Odaya yaz' };
const fmtMoney = n => '₺' + (Math.round((+n || 0) * 100) / 100).toLocaleString('tr-TR', { minimumFractionDigits: 0, maximumFractionDigits: 2 });
const SIZ = { a: 'sız', ı: 'sız', e: 'siz', i: 'siz', o: 'suz', u: 'suz', ö: 'süz', ü: 'süz' };
const siz = w => { const s = String(w).trim().toLocaleLowerCase('tr'), m = s.match(/[aıoueiöü](?=[^aıoueiöü]*$)/); return s + SIZ[m ? m[0] : 'e']; };
const capTr = s => s ? s.charAt(0).toLocaleUpperCase('tr') + s.slice(1) : s;
const rmText = l => l.rm && l.rm.length ? capTr(l.rm.map(siz).join(', ')) : '';
/** çeşit, çıkarılan malzemeler ve not: "Çikolata, Vanilya · Soğansız, turşusuz · Not: az pişmiş" */
const mods = (l, withNote = true) => [l.v && l.v.length ? l.v.join(', ') : '', rmText(l), withNote && l.note ? 'Not: ' + l.note : ''].filter(Boolean).join(' · ');
const plain = s => String(s == null ? '' : s).replace(/<[^>]*>/g, '')
  .replace(/&(amp|lt|gt|quot|#39);/g, (m, e) => ({ amp: '&', lt: '<', gt: '>', quot: '"', '#39': "'" }[e]));

/** key → çıkarıcı. Her biri [{ app, kind, who, place, text, detail, ref }] döndürür. */
function extract(key, prev, next, ctx = {}) {
  if (!prev || !next || typeof prev !== 'object' || typeof next !== 'object') return [];
  try {
    if (key === 'renstek-pos-v1') return pos(prev, next, ctx.src || '');
    if (key === 'renstek-pms-v1') return pms(prev, next);
  } catch (e) { return [{ app: 'server', kind: 'error', who: '', place: '', text: 'Kayıt çözümlenemedi', detail: key + ': ' + e.message }]; }
  return [];
}

/* ---------------- Renstek POS / POSM ---------------- */
function pos(P, N, src) {
  const out = [], tables = {}, outlets = { ...OUTLETS };
  // kapanınca kaldırılan geçici masaların adı önceki halden bulunur
  (P.tables || []).concat(N.tables || []).forEach(t => tables[t.id] = t);
  (N.outlets || []).forEach(o => outlets[o.id] = o.n);   // sunucudaki kurulumdan gelen satış noktaları
  const byId = o => { const m = {}; Object.values(o || {}).forEach(c => { if (c && c.id) m[c.id] = c; }); return m; };
  const listId = a => { const m = {}; (a || []).forEach(c => { if (c && c.id) m[c.id] = c; }); return m; };
  const pOpen = byId(P.open), nOpen = byId(N.open), pClosed = listId(P.checks), nClosed = listId(N.checks);

  // demo verisi yeniden oluşturulduysa / içe aktarıldıysa tek kayıt yaz
  const lost = Object.keys(pClosed).filter(id => !nClosed[id]).length;
  if (lost > 0 && lost >= Object.keys(pClosed).length / 2) {
    return [{ app: 'pos', kind: 'reset', who: '', place: '', text: 'POS verileri sıfırlandı veya içe aktarıldı', detail: `${Object.keys(nClosed).length} kapalı, ${Object.keys(nOpen).length} açık adisyon` }];
  }
  const cashier = N.staff || '';
  // telefondan (POSM) gelen değişiklik → masanın garsonu; kasadan (POS) gelen → kasiyer
  const actor = c => src === 'renstek-posm' ? (c && c.staff) || '' : cashier;
  const place = c => {
    const o = outlets[c.outlet] || c.outlet || '';
    const where = c.table ? (tables[c.table] ? tables[c.table].n : c.tn || c.table) : c.room ? 'Oda ' + c.room : '';
    return [o, where, c.id].filter(Boolean).join(' · ');
  };
  const ev = (c, kind, who, text, detail = '') => out.push({ app: 'pos', kind, who: who || '', place: c ? place(c) : '', text, detail, ref: c ? c.id : '' });
  const lineKey = l => [l.pid || l.n, l.note || '', (l.v || []).join('|'), (l.rm || []).slice().sort().join('|')].join('\u0001');
  const qtyMap = c => { const m = new Map(); (c.lines || []).forEach(l => { const k = lineKey(l); const e = m.get(k) || { l, q: 0, by: '' }; e.q += +l.qty || 0; e.by = l.by || ''; /* yeni adet sona eklenir: son satırı ekleyen */ m.set(k, e); }); return m; };
  const total = c => {
    let t = (c.lines || []).reduce((a, l) => a + (+l.price || 0) * (+l.qty || 0), 0);
    if (c.disc) t -= c.disc.t === 'pct' ? t * c.disc.v / 100 : +c.disc.v || 0;
    return Math.max(0, t);
  };
  const payText = ps => ps.map(p => (p.who ? p.who + ': ' : p.part ? 'Eşit pay · ' : '') + (PAY[p.m] ? PAY[p.m] + ' ' + fmtMoney(p.amt) + (p.room ? ` (Oda ${p.room}${p.guest ? ' · ' + p.guest : ''})` : '') : fmtMoney(p.amt))).join(', ');

  const lineChanges = (pc, c) => {
    const a = qtyMap(pc || { lines: [] }), b = qtyMap(c), keys = new Set([...a.keys(), ...b.keys()]);
    const adds = [], dels = [];
    keys.forEach(k => {
      const d = (b.get(k) ? b.get(k).q : 0) - (a.get(k) ? a.get(k).q : 0);
      if (d > 0) adds.push({ l: b.get(k).l, q: d, by: b.get(k).by });
      if (d < 0) dels.push({ l: a.get(k).l, q: -d });
    });
    // aynı ürün: bir yerden çıkıp aynı adette notla geri geldiyse → not değişikliği
    for (let i = adds.length - 1; i >= 0; i--) {
      const j = dels.findIndex(x => (x.l.pid || x.l.n) === (adds[i].l.pid || adds[i].l.n) && x.q === adds[i].q);
      if (j >= 0) {
        const a = dels[j].l, b = adds[i].l, what = [];
        if ((a.note || '') !== (b.note || '')) what.push(b.note ? 'Not: ' + b.note : 'Not kaldırıldı');
        if ((a.rm || []).slice().sort().join('|') !== (b.rm || []).slice().sort().join('|')) what.push(b.rm && b.rm.length ? rmText(b) : 'Tüm malzemelerle');
        if ((a.v || []).join('|') !== (b.v || []).join('|')) what.push(b.v && b.v.length ? b.v.join(', ') : 'Çeşitsiz');
        ev(c, 'note', adds[i].by || actor(c), `${adds[i].q}× ${b.n} değiştirildi`, what.join(' · '));
        adds.splice(i, 1); dels.splice(j, 1);
      }
    }
    adds.forEach(x => ev(c, 'add', x.by || actor(c), `${x.q}× ${x.l.n} eklendi`, [mods(x.l), fmtMoney(x.q * x.l.price)].filter(Boolean).join(' · ')));
    dels.forEach(x => ev(c, 'remove', actor(c), `${x.q}× ${x.l.n} çıkarıldı`, mods(x.l)));
  };

  // açılan adisyonlar ve açık adisyonlardaki değişiklikler
  for (const id in nOpen) {
    const c = nOpen[id], pc = pOpen[id];
    if (!pc) {
      if (pClosed[id]) continue;
      ev(c, 'open', c.staff, c.outlet === 'rs' ? 'Oda servisi siparişi açıldı' : 'Masa açıldı', [c.covers ? c.covers + ' kişi' : '', c.guest ? 'Misafir: ' + c.guest : '', c.src === 'posm' ? 'Telefondan' : ''].filter(Boolean).join(' · '));
    } else {
      if (pc.table !== c.table) ev(c, 'move', actor(c), `Masa taşındı: ${tables[pc.table] ? tables[pc.table].n : pc.table || '—'} → ${tables[c.table] ? tables[c.table].n : c.table || '—'}`);
      if (pc.staff !== c.staff) ev(c, 'staff', c.staff, `Masa devralındı: ${pc.staff || '—'} → ${c.staff || '—'}`);
      if ((pc.covers || 0) !== (c.covers || 0)) ev(c, 'covers', actor(c), `Kişi sayısı: ${pc.covers || 0} → ${c.covers || 0}`);
    }
    lineChanges(pc, c);
    if (pc) {
      const sent = (c.lines || []).filter((l, i) => l.sent && pc.lines && pc.lines[i] && !pc.lines[i].sent && (pc.lines[i].pid || pc.lines[i].n) === (l.pid || l.n));
      if (sent.length) ev(c, 'send', src === 'renstek-posm' ? sent.map(l => l.by).filter(Boolean).pop() || c.staff : cashier, 'Mutfağa / bara gönderildi', sent.map(l => `${l.qty}× ${l.n}${mods(l) ? ' (' + mods(l) + ')' : ''}`).join(', '));
      if (!pc.bill && c.bill) ev(c, 'bill', c.staff, 'Hesap istendi', fmtMoney(total(c)));
      if (pc.bill && !c.bill && nOpen[id]) ev(c, 'bill', c.staff, 'Hesap isteği kaldırıldı');
      if (JSON.stringify(pc.disc || null) !== JSON.stringify(c.disc || null)) ev(c, 'discount', actor(c), c.disc ? `İndirim: ${c.disc.t === 'pct' ? '%' + c.disc.v : fmtMoney(c.disc.v)}` : 'İndirim kaldırıldı');
      const np = (c.pays || []).slice((pc.pays || []).length);
      if (np.length) ev(c, 'pay', actor(c), 'Kısmi ödeme alındı', payText(np));
    }
  }
  // kapanan adisyonlar
  for (const id in nClosed) {
    const c = nClosed[id], pc = pClosed[id];
    if (!pc) {
      const was = pOpen[id];
      if (was) lineChanges(was, c);
      if (c.void) ev(c, 'void', actor(c), 'Adisyon iptal edildi', fmtMoney(total(c)) + ' · ' + (c.lines || []).map(l => `${l.qty}× ${l.n}`).join(', '));
      else {
        const np = (c.pays || []).slice(was ? (was.pays || []).length : 0);
        ev(c, 'close', actor(c), `Hesap kapatıldı · ${fmtMoney(total(c))}`, payText(np.length ? np : c.pays || []));
      }
    } else if (!pc.void && c.void) ev(c, 'void', actor(c), 'Kapalı adisyon iptal edildi', fmtMoney(total(c)));
  }
  // açıkken kaybolan (ödeme/iptal olmadan silinen) adisyonlar
  for (const id in pOpen) if (!nOpen[id] && !nClosed[id]) ev(pOpen[id], 'void', actor(pOpen[id]), 'Boş adisyon kapatıldı');

  // gün içinde eklenen ek masalar
  const pt = new Set((P.tables || []).map(t => t.id));
  (N.tables || []).forEach(t => {
    if (!t.extra || pt.has(t.id)) return;
    const c = Object.values(N.open || {}).find(x => x.table === t.id);
    ev({ outlet: t.outlet, table: t.id }, 'table', src === 'renstek-posm' ? (c && c.staff) || '' : cashier, `Ek masa eklendi: ${t.n}`, `${t.seats} kişilik${t.temp ? ' · geçici, hesap kapanınca kalkar' : ''}`);
  });

  // menü
  const pp = {}; (P.prods || []).forEach(p => pp[p.id] = p);
  const migrating = !P.optsV && N.optsV;
  (N.prods || []).forEach(p => {
    const o = pp[p.id];
    if (!o) return ev(null, 'menu', cashier, `Menüye eklendi: ${p.n}`, fmtMoney(p.price));
    if (o.price !== p.price) ev(null, 'menu', cashier, `Fiyat değişti: ${p.n}`, `${fmtMoney(o.price)} → ${fmtMoney(p.price)}`);
    if (o.n !== p.n) ev(null, 'menu', cashier, `Ürün adı değişti: ${o.n} → ${p.n}`);
    if (o.on !== p.on) ev(null, 'menu', cashier, `${p.n} ${p.on ? 'satışa açıldı' : 'satıştan kaldırıldı'}`);
    if (migrating) return;   // v1.0.2 geçişi: hazır seçenekler ilk açılışta eklenir, kayda yazılmaz
    if ((o.vars || []).join('|') !== (p.vars || []).join('|') || (o.pick || 1) !== (p.pick || 1)) ev(null, 'menu', cashier, `Çeşitler değişti: ${p.n}`, p.vars && p.vars.length ? p.vars.join(', ') + (p.pick > 1 ? ` (en fazla ${p.pick})` : '') : 'Çeşit yok');
    if ((o.ing || []).join('|') !== (p.ing || []).join('|')) ev(null, 'menu', cashier, `Malzemeler değişti: ${p.n}`, p.ing && p.ing.length ? p.ing.join(', ') : 'Malzeme listesi yok');
  });
  if (P.staff !== N.staff && N.staff) ev(null, 'staff', N.staff, 'Kasada oturum açıldı', P.staff ? 'Önceki: ' + P.staff : '');
  if (P.shift !== N.shift && P.shift && N.shift) ev(null, 'shift', cashier, 'Gün sonu (Z raporu) alındı');
  return out;
}

/* ---------------- Renstek PMS ---------------- */
function pms(P, N) {
  const pr = new Set((P.res || []).map(r => r.id)), nr = new Set((N.res || []).map(r => r.id));
  const lost = [...pr].filter(id => !nr.has(id)).length;
  if (lost > 0 && lost >= pr.size / 2) return [{ app: 'pms', kind: 'reset', who: '', place: '', text: 'PMS verileri sıfırlandı veya içe aktarıldı', detail: `${nr.size} rezervasyon` }];
  const last = Math.max(0, ...(P.log || []).map(l => +l.t || 0));
  const out = (N.log || []).filter(l => +l.t > last).sort((a, b) => a.t - b.t)
    .map(l => ({ app: 'pms', kind: l.icon || 'pms', who: '', place: '', text: plain(l.msg), detail: '', t: +l.t }));
  // POS'tan odaya yazılan harcamalar (folyo)
  const pres = {}; (P.res || []).forEach(r => pres[r.id] = r);
  (N.res || []).forEach(r => {
    const a = (pres[r.id] && pres[r.id].folio) || [], b = r.folio || [];
    b.slice(a.length).forEach(f => out.push({ app: 'pms', kind: 'folio', who: '', place: 'Oda ' + r.room, text: `Odaya yazıldı: ${r.guest}`, detail: [OUTLETS[f.outlet] || f.outlet, f.check, fmtMoney(f.amt)].filter(Boolean).join(' · '), ref: r.id }));
  });
  return out;
}

module.exports = { extract, fmtMoney };
