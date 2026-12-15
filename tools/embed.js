#!/usr/bin/env node
/* client/renstek-sync.js dosyasını PMS, PMSM, POS ve POSM uygulamalarının içine gömer;
   client/renstek-print.js (fiş yazıcısı ve ödeme cihazı) POS ve POSM'ye gömülür.
   Kullanım: node tools/embed.js [uygulamaların bulunduğu klasör]  (varsayılan: ..) */
'use strict';
const fs = require('node:fs'), path = require('node:path');
const dir = path.resolve(process.argv[2] || path.join(__dirname, '..', '..'));
const sync = fs.readFileSync(path.join(__dirname, '..', 'client', 'renstek-sync.js'), 'utf8').trim();
const APPS = { 'renstek-pms': ['renstek-pms-v1'], 'renstek-pos': ['renstek-pos-v1', 'renstek-pms-v1'], 'renstek-posm': ['renstek-pos-v1', 'renstek-pms-v1'], 'renstek-pmsm': ['renstek-pms-v1'] };
const RO = ['renstek-setup-v1'];   // işletme kurulumu: cihazlar yalnızca okur
const print = fs.readFileSync(path.join(__dirname, '..', 'client', 'renstek-print.js'), 'utf8').trim();
const PRINT_APPS = ['renstek-pos', 'renstek-posm'];
const PS = '<!-- renstek-print:start -->', PE = '<!-- renstek-print:end -->';
const START = '<!-- renstek-sync:start -->', END = '<!-- renstek-sync:end -->';
for (const [app, keys] of Object.entries(APPS)) {
  const file = path.join(dir, app, 'index.html');
  let s = fs.readFileSync(file, 'utf8');
  const block = `${START}\n<script data-app="${app}" data-keys="${keys.join(',')}" data-ro="${RO.join(',')}">\n${sync}\n</script>\n${END}\n`;
  if (s.includes(START)) s = s.replace(new RegExp(START + '[\\s\\S]*?' + END + '\\n'), () => block);
  else {
    // Uygulamanın ana betiğinin hemen önüne ekle ve betiği eşitleme hazır olunca çalıştır
    const i = s.lastIndexOf('\n<script>\n'); if (i < 0) throw new Error(app + ': ana <script> bulunamadı');
    let body = s.slice(i + 1);
    const j = body.indexOf('</script>');
    let code = body.slice('<script>\n'.length, j);
    const strict = code.match(/^(\s*(?:\/\*[\s\S]*?\*\/\s*)?)'use strict';\n/);
    code = strict ? strict[0] + 'RenstekSync.ready.then(() => {\n' + code.slice(strict[0].length) : 'RenstekSync.ready.then(() => {\n' + code;
    code = code.replace(/\s*$/, '\n}); // RenstekSync.ready\n');
    s = s.slice(0, i + 1) + block + '<script>\n' + code + body.slice(j);
  }
  if (PRINT_APPS.includes(app)) {
    const pb = `${PS}\n<script>\n${print}\n</script>\n${PE}\n`;
    if (s.includes(PS)) s = s.replace(new RegExp(PS + '[\\s\\S]*?' + PE + '\\n'), () => pb);
    else s = s.replace(START, () => pb + START);
  }
  fs.writeFileSync(file, s);
  console.log('gömüldü:', app);
}
