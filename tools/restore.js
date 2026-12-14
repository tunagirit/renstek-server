#!/usr/bin/env node
/* Yedekten geri yükleme. Önce servisi durdurun:  sudo systemctl stop renstek
   Kullanım: node --disable-warning=ExperimentalWarning tools/restore.js <yedek.json> [veri klasörü]
   Sonra:    sudo systemctl start renstek */
'use strict';
const fs = require('node:fs'), path = require('node:path');
const { DatabaseSync } = require('node:sqlite');
const file = process.argv[2];
if (!file) { console.error('Kullanım: node tools/restore.js <yedek.json> [veri klasörü]'); process.exit(1); }
const dir = path.resolve(process.argv[3] || process.env.DATA_DIR || path.join(process.env.HOME || '.', 'renstek', 'data'));
const backup = JSON.parse(fs.readFileSync(file, 'utf8'));
if (backup.app !== 'renstek-server' || !Array.isArray(backup.docs)) { console.error('Bu dosya bir Renstek yedeği değil.'); process.exit(1); }
fs.mkdirSync(dir, { recursive: true });
const db = new DatabaseSync(path.join(dir, 'renstek.db'));
db.exec('CREATE TABLE IF NOT EXISTS docs (key TEXT PRIMARY KEY, version INTEGER NOT NULL, data TEXT NOT NULL, updated INTEGER NOT NULL, client TEXT);');
const get = db.prepare('SELECT version FROM docs WHERE key = ?');
const put = db.prepare('INSERT INTO docs (key, version, data, updated, client) VALUES (?, ?, ?, ?, ?) ON CONFLICT(key) DO UPDATE SET version = excluded.version, data = excluded.data, updated = excluded.updated, client = excluded.client');
for (const d of backup.docs) {
  const cur = get.get(d.key);
  // Sürüm numarası ileri alınır ki cihazlar geri yüklenen veriyi yeni sürüm olarak çeksin
  const v = Math.max(cur ? cur.version : 0, d.version) + 1;
  put.run(d.key, v, JSON.stringify(d.data), Date.now(), 'restore');
  console.log(`geri yüklendi: ${d.key} (sürüm ${v})`);
}
db.close();
console.log('Tamam. Servisi başlatın: sudo systemctl start renstek');
