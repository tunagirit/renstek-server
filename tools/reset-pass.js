#!/usr/bin/env node
/* Yönetici şifresini siler; kurulum sayfası yeniden şifre belirlemenizi ister.
   Kullanım: node --disable-warning=ExperimentalWarning tools/reset-pass.js [veri klasörü]
   Servis çalışırken de kullanılabilir. */
'use strict';
const path = require('node:path'), fs = require('node:fs');
const { DatabaseSync } = require('node:sqlite');
const dir = path.resolve(process.argv[2] || process.env.DATA_DIR || path.join(__dirname, '..', 'data'));
const file = path.join(dir, 'renstek.db');
if (!fs.existsSync(file)) { console.error('Veritabanı bulunamadı: ' + file); process.exit(1); }
const db = new DatabaseSync(file);
db.exec('CREATE TABLE IF NOT EXISTS settings (k TEXT PRIMARY KEY, v TEXT NOT NULL);');
const n = db.prepare("DELETE FROM settings WHERE k = 'adminPass'").run().changes;
db.close();
console.log(n ? 'Yönetici şifresi silindi. Kurulum sayfasını açıp yeni şifre belirleyin.' : 'Zaten şifre yok.');
