# Sürümleme kuralı

Bu kural Renstek'in tüm projelerinde geçerlidir. Her yayında kendiliğinden uygulanır, numara için ayrıca onay istenmez.

- **İlk yayın:** `0.1.0`
- **Düzeltme (patch):** küçük hata düzeltmesi, performans ya da ufak arayüz ayarı üçüncü haneyi artırır: `0.1.1`, `0.1.2`, …, `0.1.9`, `0.1.10`
- **Yeni özellik (minor):** ikinci haneyi artırır, üçüncüyü sıfırlar: `0.2.0`, `0.3.0`
- **Yeni sürümden sonraki düzeltmeler:** `0.2.1`, `0.2.2`, …
- **`1.0.0`'a geçilmez**, `0.x.x` düzeninde kalınır. Harfli numara (`0.1.1a`) kullanılmaz.

Akış: `0.1.0` → `0.1.1` / `0.1.2` (düzeltmeler) → `0.2.0` (yeni özellik) → `0.2.1` (düzeltmeler)

Geçmiş sürümler de bu kurala göre numaralandı, eşleme `SURUMLER.md` dosyasında. Bu projenin bugünkü numarası: `0.12.1`

## Bu projede geçiş

Yayındaki sürüm hâlâ eski numarayı taşıyor: `1.1.3` (geçiş sürümü). Kurulu uygulamalar yalnız daha büyük numarayı güncelleme sayar, bu yüzden sıra şöyledir:

1. **Geçiş sürümü:** eski numaralamayla son bir yayın. Güncelleme denetimi bu sürümde `0.x.x`'i `1.x.x`'ten yeni sayar.
2. **Yeni numaralar:** kurulu uygulamalar geçiş sürümünü aldıktan sonra ilk yayın `0.12.1`'den sonraki numarayı alır, eski yayınlar da eşlemeye göre adlandırılır. Android'in `versionCode` değeri hiç küçülmez.

Geçiş sürümü yayımlanmadan `0.x.x` numaralı yayın yapma ve `CHANGELOG.md`'deki eski numaraları değiştirme.
