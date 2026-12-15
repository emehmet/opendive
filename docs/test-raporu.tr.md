# OpenDive 0.5.0 · Test raporu

Linux üzerinde Chromium ve sanal ekranda WebKit kullanan Tauri ile çalıştık. [Sürüm iş akışında](https://github.com/hasanyahsitr/opendive/actions/runs/49643351752) Windows ve macOS birim testleri ve paketleme adımları da geçti. Kişisel YouTube hesabı ve ücretli model anahtarı kullanılmadı.

## Doğrulanan davranışlar

| Deney | Gözlem |
| --- | --- |
| Aynı hedefe yedi YouTube ve üç Paint isteği | Simüle edilen masaüstünde pencere baştan görünüyorsa sıfır, iki yoklamadan sonra görünüyorsa hedef başına bir başlatma çağrısı. Araya giren alakasız pencere odaklanmadı. |
| Aynı görevde yön değişikliği ve farklı komut biçimleri | Hedef kaydı görev boyunca tutuluyor. Görevler arasında 15 saniyelik koruma var. Farklı Short kimlikleri ayrı kalıyor. |
| Açılış sürelerinin öğrenilmesi | Üç doğrulanmış örnekten sonra ağırlıklı ortalamaya göre süre sınırı hesaplandı. Yeniden başlatmada kayıt okundu. İki ardışık kaçırma sonrası varsayılan sınıra dönüldü. Sıfırlama dosyayı sildi. |
| Rakamlı saat | 1–12 etiketleri ve ibrelerin konumları kontrol edildi. Sahte fare sürücüsü 10.10 çizimini tamamladı. Her basma işlemi bırakma ile eşleşti. Çizim aracı geçici dosya kullanmıyor. |
| Tarayıcı paylaşımı | Yerel WebSocket bağlantısında kimlik doğrulama, farklı başlık, eski örnek ve bağlantı kapanışı sınandı. İki Node.js testi sahte sekmede video kimliğini, görünür altyazıyı ve paylaşımın kesilmesini denedi. |
| Durdurma ve veri erişimi | Geciken tarayıcı ses sonucu görev başlatmadı. Onay ekranında iki gerekçe ve eylem ayrıntısı görüldü. Yalnızca metin seçiliyken sesli yanıt çağrılmadı. |
| Ayarlar | Chromium’da 540 × 660, 480 × 540 ve 900 × 900 boyutlarında Kaydet düğmesine erişildi. Tauri’de sağ tıklamayla 540 × 660 pencere açıldı. |
| Yerel model | Ollama uyumlu deneme sunucusu biçim seçeneğini reddetti. İkinci istekte seçenek kaldırıldı, görüntü ve metin korundu, yanıt ayrıştırıldı. |

**Sonuç** — 80 Rust birim testi, bir yerel HTTP entegrasyon testi ve iki Node.js testi geçti. TypeScript kontrolü, Vite derlemesi, Rust derleme ve biçim kontrolleri, uyarıları hata sayan Clippy ve Chromium arayüz senaryoları geçti.

## Masaüstünde süre ölçümleri

[Windows testinde](https://github.com/hasanyahsitr/opendive/actions/runs/49645490109) Not Defteri ilk açılışta 144,8 ms içinde öne geldi. Bu tek ölçüm, ilk açılış için performans tahmini vermeye yetmez. Ardından aynı pencereyi 20 kez küçültüp geri çağırdık. Her seferinde pencere kimliğini ve odağı doğruladık. Ortanca süre 12,8 ms, en yavaş ikinci ölçüm 13,6 ms oldu.

Beş Windows sistem sorgusunun her biri için bir ısınma turu ve 20 ölçüm yaptık. Toplam 105 çağrı, doğrulamalarla birlikte 72,6 saniye sürdü. Klasör listeleme, işlem sıralama, kurulu programlar ve sistem bilgileri sorgularına PowerShell’in başlama süresi dahil. Metin okuma testi önbellekteki 2 KiB boyutunda bir dosyayla yapıldı.

Ayrı bir Linux sanal masaüstünde gerçek fare ve klavye olaylarını kullanan deneme uygulamasında her işlem ve hız ayarı için 20 tekrar yaptık. Uygulama 80 sonucun tamamını doğruladı. Test, hazırlık ve ısınma dahil 23,15 saniye sürdü. Formu doldurup gönderme süresinin ortanca değeri Normal ayarda 628,8 ms, Ultra’da 225,5 ms oldu. Tıklama süreleri sırasıyla 150,4 ms ve 61,2 ms idi.

Bu ölçümler ses tanımayı, model yanıtını veya kullanıcı onayını kapsamıyor. Skydive ile karşılaştırmalı bir test yapılmadı. [Windows verileri](benchmarks/windows.csv) · [Form verileri](benchmarks/form.csv) · [Ölçüm yöntemi](benchmarks/README.md)

## Gerçek cihazda kalan kabul testleri

1. **Paint** — Windows’ta tek ve çift monitörle boş tuval, kalem, farklı ölçekler ve yanlış odak durumlarını dene. Önceki geçici dosya hatasının kaynağı bilinmiyor. Pencere sınırı kontrolü tuval içindeki araç çubuklarını ayırt edemez. Çizim onayından önce konumu kontrol et.
2. **Shorts** — Ayrı bir test hesabında iki kanal ve aynı başlıklı farklı videolarla dene. Eklenti tek bir açık Short’a ait anlık veriyi okur. Arka plandaki bütün sekmeleri bulma, doğru kanalı otomatik seçme, oynatılan sesin tamamını inceleme ve zaman damgalı sahne analizi açık işler.
3. **Hız** — Sıcak ve soğuk açılışları ayrı tut. En az 20 tekrarda komutun alınmasından doğrulanmış sonuca kadar süreyi ölç. Açık pencereyi odaklamada bir saniye ve canlı saat çiziminde 30 saniye hedefleri gerçek cihazlarda henüz ölçülmedi.
4. **Öğrenme** — Bu sürüm açılış zamanlamasını cihazda öğrenir. Başarılı çok adımlı yöntemleri öğrenme, kullanıcı düzeltmelerinden yöntem seçme ve sürüme göre geri alma sonraki aşamada.
5. **Platformlar ve dağıtım** — Windows UI Automation, macOS erişilebilirliği, yüksek çözünürlüklü çoklu monitör, mikrofon, anahtarlık ve kurulum paketlerini yerel cihazlarda doğrula. İmzalama ve noter onayı bekliyor.

[Yeni sürüm notları](release.md) · [Türkçe kullanım kılavuzu](../README.tr.md) · [Sekme paylaşımı](../extension/README.md)
