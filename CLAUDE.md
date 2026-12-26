# Sürümleme kuralı

Bu kural Renstek'in tüm projelerinde geçerlidir. Her yayında kendiliğinden uygulanır, numara için ayrıca onay istenmez.

- **İlk yayın:** `0.1.0`
- **Düzeltme (patch):** küçük hata düzeltmesi, performans ya da ufak arayüz ayarı üçüncü haneyi artırır: `0.1.1`, `0.1.2`, …, `0.1.9`, `0.1.10`
- **Yeni özellik (minor):** ikinci haneyi artırır, üçüncüyü sıfırlar: `0.2.0`, `0.3.0`
- **Yeni sürümden sonraki düzeltmeler:** `0.2.1`, `0.2.2`, …
- **`1.0.0`'a geçilmez**, `0.x.x` düzeninde kalınır. Harfli numara (`0.1.1a`) kullanılmaz.

Akış: `0.1.0` → `0.1.1` / `0.1.2` (düzeltmeler) → `0.2.0` (yeni özellik) → `0.2.1` (düzeltmeler)

## Bu projede 0.1.0'a geçiş

Proje sahibinin kararı: bu proje de `0.1.0`'dan başlar, sonrası yukarıdaki kurala göre ilerler. Yayındaki sürüm şu an `1.1.2` ve kurulu uygulamalar yalnız daha büyük numarayı güncelleme sayar. Bu yüzden sıra şöyledir:

1. **Geçiş sürümü:** eski numaralamayla son bir yayın. Güncelleme denetimi bu sürümde `0.x.x`'i `1.x.x`'ten yeni sayar.
2. **`0.1.0`:** kurulu uygulamalar geçiş sürümünü aldıktan sonra yayımlanır. Android'in `versionCode` değeri hiç küçülmez.

Geçiş sürümü yayımlanmadan `0.1.0` yayımlama.
