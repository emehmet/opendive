![OpenDive](docs/opendive.jpg)

<p align="center">
  <a href="https://github.com/hasanyahsitr/opendive/releases/latest"><b>Windows ve macOS için indir</b></a>
  &nbsp; · &nbsp; <a href="README.md">English</a>
  &nbsp; · &nbsp; <a href="docs/test-raporu.tr.md">Test raporu</a>
  &nbsp; · &nbsp; <a href="CONTRIBUTING.md">Katkıda bulun</a>
</p>

**OpenDive, Windows ve macOS için açık kaynaklı bir masaüstü asistanı.** Çalıştığınız uygulamadan ayrılmadan ne yapmak istediğinizi söyleyin ya da yazın. **Rehber Modu** nereye tıklayacağınızı ekranda gösterir. **Otonom Mod** açık bir pencereyi öne getirebilir, düğmelere tıklayabilir ve sizin için yazı yazabilir.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide-tr.png">
  <img alt="Rehber Modu, Ayarlar penceresinde Sesli Yanıt kutusunu işaretliyor." src="docs/guide-tr.gif" width="100%">
</picture>

<sub>“Sesli yanıtı nasıl kapatırım?” &nbsp;·&nbsp; Bu örnekte OpenDive’ın ayarlar ekranı ve önceden hazırlanmış bir yanıt kullanıldı.</sub>

## Paint zaten açıksa ne olur?

Bir çizimin ortasında başka bir pencereye geçtiniz. “Paint’i aç” dediğinizde OpenDive önce açık pencerelerin başlıklarını kontrol eder. Paint’i bulursa çiziminizi öne getirir. Paint hâlâ yükleniyorsa aynı görevde komutun tekrarlanması ikinci bir pencere açmaz.

İsterseniz OpenDive, tanıdığı uygulamaların ne kadar sürede açıldığını da ölçer. Üç başarılı açılıştan sonra her uygulama için bekleme süresini ayrı ayrı ayarlar. Kayıtları Ayarlar’dan görebilir veya silebilirsiniz.

<details>
<summary>Tekrarlanan komutları nasıl test ettik?</summary>

Masaüstünü simüle ettiğimiz testte YouTube için yedi, Paint için üç açma isteği gönderdik. Pencereler zaten görünüyorsa OpenDive hiçbirini yeniden açmadı. Pencereler gecikmeli göründüğünde her biri için tek açma komutu verdi. Bu test, komut tekrarlarını denetliyor. Gerçek bir bilgisayarda Paint’in açılış hızını ölçmüyor.

[Test raporu](docs/test-raporu.tr.md) · [Pencere seçimi ve test kodu](src-tauri/src/launch.rs)

</details>

## İlk kullanım

1. [Kurulum dosyasını indirin](https://github.com/hasanyahsitr/opendive/releases/latest). Windows için **x64 setup.exe**, Mac için **universal.dmg** dosyasını seçin. Paketler imzasız olduğu için indirdiğiniz dosyanın SHA-256 değerini `SHA256SUMS.txt` ile karşılaştırın.
2. Ekrandaki **dört noktaya** sağ tıklayıp [Ayarlar’ı](docs/settings-tr.png) açın. Gemini, OpenAI veya Claude için API anahtarınızı kaydedin. Bilgisayarınızda çalışan bir görüntü modeli kullanıyorsanız Ollama’yı seçin.
3. Konuşmak için dört noktaya tıklayın. Yazmak için <kbd>Shift</kbd> tuşunu basılı tutarak tıklayın. İlk açılışta Rehber Modu etkindir.

**Görevi durdurmak için** Windows’ta <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd>, Mac’te <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> tuşlarına basın.

## Deneyebileceğiniz iki komut

**“Paint’te 10.10’u gösteren rakamlı bir saat çiz.”** Windows’ta boş bir tuval açın, kalemi seçin ve Otonom Mod’a geçin. Onay vermeden önce çizim alanını kontrol edin. OpenDive, çizgilerin konumunu bilgisayarınızda hesaplar. Geçici resim dosyası oluşturmaz.

**“Şu anki altyazıyı Türkçeye çevir.”** Chrome veya Edge’de yabancı dilde altyazısı olan bir YouTube Short’u açıp [eklentiyle paylaşın](extension/README.md). Eklenti en fazla iki dakika boyunca bağlantıyı, başlığı, oynatma süresini ve görünen altyazıyı OpenDive’a iletir. Ses kaydetmez. Sekme değiştirdiğinizde paylaşım biter.

Her iki özellik de deneme aşamasında. [0.5.0 sürüm notlarını okuyun](docs/release.md).

<details>
<summary><strong>Kısayollar ve izinler</strong></summary>

| İşlem | Windows | macOS |
| --- | --- | --- |
| Konuş | Ctrl + Shift + Space | ⌘ + Shift + Space |
| Yaz | Shift + tıklama | Shift + tıklama |
| Durdur | Ctrl + Shift + X | ⌘ + Shift + X |

Ses kısayolu başka bir uygulamaya ayrılmışsa Alt + Shift + Space tuşlarını veya sistem tepsisini deneyin. Sesli komut için mikrofon izni gerekir. Mac’te ekranı incelemek için Ekran Kaydı, fare ve klavye kullanımı için Erişilebilirlik izni verin.

</details>

<details>
<summary><strong>Hangi bilgiler bilgisayarımdan çıkıyor?</strong></summary>

OpenDive ekran görüntüsünü, arayüz metinlerini, komutunuzu ve yakın konuşma geçmişini seçtiğiniz modele gönderir. Onayladığınız işlemlerin sonuçları da modele iletilebilir. Başlamadan önce özel bilgiler içeren pencereleri kapatın. API kullanımı ücretli olabilir.

Yerel kullanım için indirdiğiniz bir görüntü modelini Ollama’da çalıştırın. Sunucu adresini `http://127.0.0.1:11434/v1`, ses motorunu **Yalnızca metin** olarak seçin. Otomatik ses seçeneği kayıtlı Gemini veya OpenAI anahtarlarını kullanabilir. Web Speech uzak bir hizmete bağlanabilir. Açtığınız siteler ve onayladığınız araçlar ayrıca internete erişebilir.

API anahtarları işletim sisteminin anahtarlığında saklanır. Açılış sürelerini öğrenme özelliği, tanınan uygulama ve sitelerin sürelerini ve sayaçlarını `learning-v1.json` dosyasına kaydeder. Ayarlar’dan öğrenmeyi kapatabilir veya **Belleği Sıfırla** ile kayıtları silebilirsiniz.

</details>

[Kaynak koddan kurulum](README.md#development) · [Hata bildir](https://github.com/hasanyahsitr/opendive/issues) · [MIT lisansı](LICENSE)
