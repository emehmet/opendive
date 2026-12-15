![OpenDive ses düğmesi ve çizim tuvalinde rakamlı bir saat](docs/opendive.svg)

<p align="center">
  <a href="README.md">English</a> ·
  <a href="https://github.com/hasanyahsitr/opendive/releases/latest"><strong>İndir</strong></a> ·
  <a href="docs/release.md">Sürüm notları</a> ·
  <a href="CONTRIBUTING.md">Katkıda bulun</a>
</p>

**OpenDive, Windows ve macOS için sesle veya yazıyla yönetilen bir masaüstü asistanıdır.** Ekranda nereye tıklayacağını gösterebilir. İzin verdiğinde fareyi ve klavyeyi kullanarak işlemleri yapabilir.

| 🧭 Rehber | 🖱️ Otonom | ⏹ Durdur |
| --- | --- | --- |
| İlk kurulumda açıktır. İpuçlarını izle, tıklamaları kendin yap. | Sistem tepsisinden aç. Hassas işlemlerde ayrıntıları inceleyip karar ver. | Windows’ta **Ctrl + Shift + X**, Mac’te **⌘ + Shift + X**. |

## Hızlı başlangıç

1. [Yayımlanmış son sürümü indir](https://github.com/hasanyahsitr/opendive/releases). SHA-256 değerini kontrol et. Topluluk paketleri imzasız olabilir. Mac’te masaüstü kontrolü için Ekran Kaydı ve Erişilebilirlik izinleri gerekir.
2. Yüzen noktalara **sağ tıkla**. Ayarlar’dan Gemini, OpenAI veya Anthropic anahtarını kaydet. Yerel model için Ollama’yı seç.
3. **Tıklayıp konuş** veya 0.5.0 sürümünde **Shift tuşuna basarak tıkla ve yaz**. Ses kısayolu Windows’ta Ctrl + Shift + Space, Mac’te ⌘ + Shift + Space.

> [!TIP]
> Önce Rehber modunda “Yazı boyutunu nereden değiştirebilirim?” diye sor. İşlemi OpenDive’ın yapmasını istediğinde Otonom moda geç.

<details>
<summary><strong>📷 Yüzen düğme ve Ayarlar penceresi</strong></summary>

![📷 Yüzen düğme ve Ayarlar penceresi](docs/settings-tr.png)

</details>

## 🌊 0.5.0 ile gelen yenilikler

| Komut | Beklenen davranış |
| --- | --- |
| **“YouTube aç”** | Önce görünür pencere başlıklarını kontrol eder. Aynı görevde aynı hedefi tekrar başlatmayı engeller. |
| **“Paint aç”** | Eşleşen pencereyi öne getirir. Zamanla uygulamanın bu cihazda ne kadar sürede açıldığını öğrenir. |
| **“10’u 10 geçeyi gösteren rakamlı bir saat çiz”** | Windows Paint’te boş tuval ve kalem seçiliyken çizim isteğini inceleyip onayla. Çemberi, sayıları ve ibreleri yerelde hesaplar. Bu özellik deneysel. |

🎬 **[Chrome veya Edge ile bir Short paylaş](extension/README.md)** · İsteğe bağlı eklenti seçtiğin videonun bağlantısını, başlığını, oynatma süresini ve görünür altyazısını iki dakikaya kadar paylaşır. Sekme değiştiğinde veya **Stop sharing** düğmesine bastığında paylaşım biter.

**Shorts için küçük bir ipucu** — Birden fazla video varsa bağlantıyı paylaş. Pencere başlığı arka plandaki tüm sekmeleri göstermez. Birkaç ekran görüntüsü videonun sesini veya tamamını incelemek için yeterli olmayabilir.

<details>
<summary><strong>🔐 Gizlilik ve öğrenme</strong></summary>

Seçtiğin görsel model ekran görüntüsünü, arayüz metinlerini, komutunu ve yakın geçmişi alabilir. Onayladığın araçların sonuçları da modele gidebilir. Görüntüdeki özel bilgileri önceden kapat. Sağlayıcılar kullanım ücreti alabilir.

Ses için Otomatik seçeneği kayıtlı Gemini veya OpenAI anahtarlarını kullanabilir. Web Speech uzak bir servise bağlanabilir. Yerel modelle ses servislerini kapatmak için **Ollama** ile `http://127.0.0.1:11434/v1` adresini, indirilmiş bir görsel modeli ve **Yalnızca metin** seçeneğini kullan. Siteler ve izin verilen araçlar ayrıca internete bağlanabilir.

Anahtarlar işletim sisteminin anahtarlığında tutulur. Varsayılan olarak açık olan öğrenme özelliği, tanımlı uygulama ve site kategorileri için süre ve sayaçları `learning-v1.json` dosyasına kaydeder. Ayarlar’dan kapatabilir veya **Belleği Sıfırla** ile silebilirsin. Bu özellik izinleri ya da model ağırlıklarını değiştirmez. Son 20 adımın sürelerini Ayarlar’dan görebilirsin.

</details>

[Test raporu](docs/test-raporu.tr.md) · [Kurulum ve test komutları](README.md#development) · [Hata bildir](https://github.com/hasanyahsitr/opendive/issues) · [MIT lisansı](LICENSE)
