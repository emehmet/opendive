![OpenDive](docs/opendive.jpg)

<p align="center">
  <a href="https://github.com/hasanyahsitr/opendive/releases/latest"><b>Windows ve macOS için indir</b></a>
  &nbsp; · &nbsp; <a href="README.md">English</a>
  &nbsp; · &nbsp; <a href="docs/test-raporu.tr.md">Test raporu</a>
  &nbsp; · &nbsp; <a href="CONTRIBUTING.md">Katkıda bulun</a>
</p>

OpenDive, sesle veya yazıyla kullanabileceğiniz açık kaynaklı bir masaüstü asistanı. Bir ayarı bulamadığınızda nerede olduğunu sorun. **Rehber Modu** ilgili düğmeyi ekranınızda işaretler. Fare ve klavyeyi OpenDive’ın kullanmasını isterseniz sistem tepsisinden **Otonom Mod**’u açın.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide-tr.png">
  <img alt="Rehber Modu, Ayarlar penceresinde Sesli Yanıt kutusunu işaretliyor." src="docs/guide-tr.gif" width="100%">
</picture>

<sub>Bu örnekte OpenDive’ın kendi arayüzü ve önceden hazırlanmış bir yanıt kullanıldı.</sub>

## İlk kullanım

1. [Kurulum dosyasını indirin](https://github.com/hasanyahsitr/opendive/releases/latest). Windows için **x64 setup.exe**, Mac için **universal.dmg** dosyasını seçin. Paketler imzasız olduğu için indirdiğiniz dosyanın SHA-256 değerini `SHA256SUMS.txt` ile karşılaştırın.
2. Ekrandaki **dört noktaya** sağ tıklayıp [Ayarlar’ı](docs/settings-tr.png) açın. Gemini, OpenAI veya Claude için API anahtarınızı kaydedin. Bilgisayarınızda çalışan bir görüntü modeli kullanıyorsanız Ollama’yı seçin.
3. Konuşmak için dört noktaya tıklayın. Yazmak için <kbd>Shift</kbd> tuşunu basılı tutarak tıklayın. İlk açılışta Rehber Modu etkindir.

**Görevi durdurmak için** Windows’ta <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd>, Mac’te <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> tuşlarına basın.

## Kaldığınız yerden devam edin

Paint’te bir çizim açıkken **“Paint aç”** dediğinizde OpenDive mevcut pencereyi bulup öne getirir. Paint henüz açılıyorsa aynı görevde gelen ikinci istek yeni bir pencere başlatmaz.

Bir YouTube Short’unu incelemek için videoyu Chrome veya Edge’de açıp [tarayıcı eklentisiyle](extension/README.md) paylaşabilirsiniz. Eklenti en fazla iki dakika boyunca videonun bağlantısını, başlığını, oynatma süresini ve ekranda görünen altyazıyı iletir. Ses kaydetmez. Sekme değiştirdiğinizde paylaşım biter.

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
