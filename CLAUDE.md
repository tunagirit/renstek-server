# Sürümleme kuralı

Bu kural Renstek'in tüm projelerinde geçerlidir. Her yayında kendiliğinden uygulanır, numara için ayrıca onay istenmez.

- **İlk yayın:** `0.1.0`
- **Düzeltme (patch):** küçük hata düzeltmesi, performans ya da ufak arayüz ayarı üçüncü haneyi artırır: `0.1.1`, `0.1.2`, …, `0.1.9`, `0.1.10`
- **Yeni özellik (minor):** ikinci haneyi artırır, üçüncüyü sıfırlar: `0.2.0`, `0.3.0`
- **Yeni sürümden sonraki düzeltmeler:** `0.2.1`, `0.2.2`, …
- **`1.0.0`'a geçilmez**, `0.x.x` düzeninde kalınır. Harfli numara (`0.1.1a`) kullanılmaz.

Akış: `0.1.0` → `0.1.1` / `0.1.2` (düzeltmeler) → `0.2.0` (yeni özellik) → `0.2.1` (düzeltmeler)

Geçmiş sürümler de bu kurala göre numaralandı, eşleme `SURUMLER.md` dosyasında. Bu projenin bugünkü numarası: `0.13.0`

## Bu projede geçiş (tamamlandı)

`0.12.2` yeni numaralarla çıkan ilk yayındır; geçiş sürümü `1.1.3`, yeni sırada `0.12.1` sayılır. Güncelleme denetimi `0.x.x`'i `1.x.x`'ten yeni sayar, bu kural kaldırılmaz: kurulu bir uygulama hâlâ `1.x.x` olabilir. Android'in `versionCode` değeri hiç küçülmez.
