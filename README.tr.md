![OpenDive](docs/opendive.jpg)

<p align="center">
  <a href="https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_x64-setup.exe"><b>↓ Windows x64</b></a>
  &nbsp; · &nbsp; <a href="https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_universal.dmg"><b>↓ macOS Universal</b></a>
  &nbsp; · &nbsp; <a href="docs/desktop-integrations.tr.md">Kurulum</a>
  &nbsp; · &nbsp; <a href="docs/release.md">v0.6.3</a>
  &nbsp; · &nbsp; <a href="README.md">English</a>
</p>

**OpenDive, Windows ve macOS için açık kaynaklı bir masaüstü asistanı.** Sesli veya yazılı komutlarla pencereler arasında geçiş yapın, dosya bulun, form doldurun ya da kullandığınız uygulamada bir ayarın yerini sorun.

**Rehber Modu** bir sonraki adımı ekranda işaretler. **Otonom Mod** fare ve klavyeyi kullanır. İşlem sürerken yeni bir talimat verebilir veya görevi durdurabilirsiniz.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide-tr.png">
  <img alt="Rehber Modu, Ayarlar penceresinde Sesli Yanıt kutusunu işaretliyor." src="docs/guide-tr.gif" width="100%">
</picture>

<sub>“Sesli yanıtı nasıl kapatırım?” &nbsp;·&nbsp; Bu örnekte OpenDive’ın ayarlar ekranı ve önceden hazırlanmış bir yanıt kullanıldı.</sub>

## 0.6.3 · Daha az bekleme, daha az tekrar

| Karşılaştığınız durum | OpenDive ne yapıyor? |
| --- | --- |
| Aynı uygulamada sık kullandığınız düğme | Daha önce doğruladığınız eşleşmeyi önerir. Düğme taşınmışsa yeniden bulur ve onayınızı ister. |
| İşlem iki ekran arasında gidip geliyor | Tekrarlanan adımı göndermeden durur. Modelden farklı bir yol ister. Aynı döngü sürerse görevi sonlandırır. |
| “İkinci fotoğrafa tıkla” | Uygulamanın tanıttığı görünür fotoğrafları sıralar. Yerel eşleşmede ekranı modele göndermez. Birden fazla hedef varsa ve sıra belirtmediyseniz sorar. |
| Model hizmeti geçici olarak yanıt vermiyor | Beklerken aşamayı ve geçen süreyi gösterir. Uygun 502, 503 ve 504 yanıtlarında model isteğini bir kez daha dener. |

[Hata bildir](https://github.com/hasanyahsitr/opendive/issues/new?template=hata-bildirimi.yml) · [Neyi nasıl öğreniyor?](docs/desktop-integrations.tr.md#opendive-neyi-öğreniyor)

### 0.6.2 · Ekranda ne değişti?

OpenDive bir tıklama, yazma, kaydırma, sürükleme veya klavye işleminden sonra ekranı yeniden kontrol eder. Çok adımlı görevlerde model, yeni görüntüyle birlikte önceki işlemin ekranda bir değişiklik oluşturup oluşturmadığını da görür. Görünür tepki yoksa aynı girdinin yanlışlıkla tekrarlanmasını önleyen bir kontrol devreye girer.

| Önce | Şimdi |
|:---:|:---:|
| <img width="246" src="docs/clock-before.png" alt="Çember görünmüyor ve rakamların yerinde çizgiler var"> | <img width="246" src="docs/clock-after.png" alt="Rakamları ve ibreleri görünen saat"> |

<sub>Fare hareketinin yalnızca başlangıç ve bitiş noktalarını kaydeden bir test tuvali. Windows Paint’te denemek için beyaz tuvalde koyu renkli kalem veya fırça seçin ve “Paint’te rakamlı saat çiz” deyin.</sub>

[Sürüm notları](docs/release.md) · [Karar yolları ve öğrenme](docs/desktop-integrations.tr.md)

## İlk adımlar

| Ne yapmak istiyorsunuz? | Nereden başlamalı? |
| --- | --- |
| **ChatGPT hesabımı kullanmak** | [Codex CLI ile giriş yapın](docs/desktop-integrations.tr.md), ardından Ayarlar → ChatGPT’yi seçin. Planınızın Codex erişimi ve kullanım sınırları geçerlidir. |
| **Bir düğmeye daha hızlı tıklamak** | Otonom modda özel talimatlar boşken “İleri tıkla” deyin. Tek bir etkin düğme tam eşleşirse OpenDive model yanıtını beklemeden hedefi seçer. |
| **Yerel bir MCP istemcisi bağlamak** | Ayarlar → MCP → **Bu oturumda aç** yolunu izleyin. Her yeni görev ve her ekran paylaşımı için ayrı onay verirsiniz. |

[İlk komutu deneyin](docs/desktop-integrations.tr.md) · [Swift ve Windows istemcileri](native/README.md) · [Freefall incelemesi](docs/freefall-inceleme.tr.md)

## OpenDive’da neler geliştirdik?

OpenAI’ın Skydive projesinden ilham aldık. OpenDive, Rust, Tauri ve React ile geliştirdiğimiz bağımsız bir uygulama. [Kaynak kodunu MIT lisansıyla paylaşıyoruz](LICENSE).

- **Model seçimi** · Gemini, OpenAI ve Claude arasında geçiş yapın. Yerel çalışmak için Ollama ile ekran görüntülerini okuyabilen bir model kullanın.
- **Pencere yönetimi** · OpenDive bir uygulamayı başlatmadan önce açık pencereleri kontrol eder. Aynı görevde tekrarlanan açma isteklerini birleştirir. Öğrenmeyi açarsanız tanıdığı uygulamalar için üç başarılı açılıştan sonra bekleme süresini cihazınıza göre ayarlar.
- **İşlem süreleri** · Ayarlar’da son 20 adımın ekran yakalama, arayüz okuma, model yanıtı ve işlem sürelerini ayrı ayrı görebilirsiniz. Gecikmenin hangi aşamada olduğunu buradan kontrol edebilirsiniz.

## Performans

Aşağıdaki ölçümler 0.5.0 sürümüne aittir. [0.6.0 ön sürümünün ölçümleri](docs/freefall-inceleme.tr.md) ayrı bir testte alındı.

### Fare hızını artırınca ne değişti?

Fare hızını **Normal** ayarından **Ultra** ayarına aldığımızda tek tıklamanın ortanca süresi **%59**, üç alanı doldurup formu gönderme süresi **%64** kısaldı.

![Normal ve Ultra ayarlarında tıklama 150 ve 61 ms, üç alanlı form 629 ve 225 ms sürdü.](docs/benchmarks/speed-tr.svg)

Her işlemi iki ayarda da 20 kez çalıştırdık. Ölçüm, sanal Linux masaüstünde ilk fare komutuyla başlar ve deneme uygulaması sonucu doğruladığında biter. Ses tanıma, modelin karar süresi ve internet gecikmesi bu ölçümün dışında.

### Windows’ta günlük işlemler

| İşlem | Ortanca süre |
| --- | ---: |
| Önbellekteki 2 KiB metin dosyasını okuma | 0,58 ms |
| Küçültülmüş pencereyi geri getirip odağı doğrulama | 12,8 ms |
| Bir klasördeki 20 dosyayı listeleme | 377 ms |
| Çalışan işlemleri bellek kullanımına göre sıralama | 380 ms |
| Kurulu programları listeleme | 873 ms |
| İşlemci, bellek, disk ve işletim sistemi bilgilerini alma | 1,71 sn |

GitHub’ın Windows test makinesinde her işlemi 20 kez ölçtük. Beş sistem sorgusu, ısınma turlarıyla birlikte toplam **105 çağrıda 72,6 saniye** sürdü. Pencere testinde her seferinde aynı pencerenin öne geldiğini doğruladık. Bu süreler OpenDive’ın ilgili aracı çalıştırdığı aşamayı kapsıyor.

[Ölçüm yöntemi ve ham veriler](docs/benchmarks/README.md) · [0.6.3 sürüm notları](docs/release.md) · [Test raporu](docs/test-raporu.tr.md)

## İlk kullanım

1. [Kurulum dosyasını indirin](https://github.com/hasanyahsitr/opendive/releases/latest). Windows için **x64 setup.exe**, Mac için **universal.dmg** dosyasını seçin. Paketler imzasız olduğu için indirdiğiniz dosyanın SHA-256 değerini `SHA256SUMS.txt` ile karşılaştırın.
2. Ekrandaki **dört noktaya** sağ tıklayıp Ayarlar’ı açın. [ChatGPT hesabınızı bağlayın](docs/desktop-integrations.tr.md) ya da Gemini, OpenAI veya Claude için API anahtarınızı kaydedin. Bilgisayarınızda çalışan bir görüntü modeli kullanıyorsanız Ollama’yı seçin.
3. ChatGPT seçildiğinde yazılı giriş etkindir. Bir ses hizmeti ayarladıysanız konuşmak için dört noktaya tıklayın. Yazmak için <kbd>Shift</kbd> tuşunu basılı tutarak tıklayın. İlk açılışta Rehber Modu etkindir.

**Görevi durdurmak için** Windows’ta <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd>, Mac’te <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> tuşlarına basın.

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

API anahtarları işletim sisteminin anahtarlığında saklanır. Yerel öğrenme açıksa süreler ve sayaçlar `learning-v1.json`, tekrar onaylanan düğmelerin özet değerleri `controls-v1.json` dosyasına kaydedilir. Ayarlar’dan öğrenmeyi kapatabilir veya **Belleği Sıfırla** ile kayıtları silebilirsiniz.

</details>

[Kaynak koddan kurulum](README.md#development) · [Hata bildir](https://github.com/hasanyahsitr/opendive/issues) · [MIT lisansı](LICENSE)
