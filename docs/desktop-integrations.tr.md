# OpenDive 0.6.3 kurulum kılavuzu

[Windows EXE](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_x64-setup.exe) · [Windows MSI](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_x64_en-US.msi) · [macOS Universal](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_universal.dmg) · [SHA-256](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/SHA256SUMS.txt) · [English](desktop-integrations.md)

Windows için EXE veya MSI dosyalarından birini seçin. Mac’te DMG dosyasını açın. Güncellerken önce çalışan OpenDive’ı kapatın. Paketlerde yayıncı imzası ve Apple noter onayı yok. İndirdiğiniz dosyanın SHA-256 değerini kontrol edin. İlk denemede özel pencereleri kapatın ve Rehber Modu’nu seçin.

## Windows’ta Paint ile ilk deneme

1. Otonom modu seçin. Yerel çizim yolunu denemek için özel talimat alanını boş bırakın.
2. Paint’te boş beyaz tuval ve koyu renkli kalem veya fırça seçin. OpenDive açık pencereyi kullanır.
3. “Paint aç ve rakamlı saat çiz” deyin. Varsayılan saat 10.10’dur. Farklı bir saat için “Paint’te 14:45 gösteren saat çiz” yazabilirsiniz.

Pencere değişirse işlem durur. Çizim doğrulanamazsa ikinci kez çizmez. Acil durdurma için **Ctrl + Shift + X** kullanın.

Arama alanı tanındığında arama yapmak için ek onay gerekmez. Sistem komutları, hassas dosya erişimi, ödeme ve belirsiz hedefler için onay istenebilir. Onay kartında işlemin olası etkisini ve hedef pencereyi kontrol edin. İstemediğiniz bir sistem komutunu iptal edin.

## ChatGPT hesabıyla çalıştırma

1. [Resmî Codex CLI](https://developers.openai.com/codex/cli/) kurulumunu tamamlayın. Node.js ve npm yüklüyse aşağıdaki komutları kullanabilirsiniz. Windows’ta OpenDive ile **aynı Windows hesabında** çalıştırın. WSL içindeki kurulum Windows programından ayrı kalır.
2. Girişte **Sign in with ChatGPT** seçin. Son komutun çıktısında `Logged in using ChatGPT` yazmalı.

```sh
npm install -g @openai/codex@0.177.4
codex login
codex login status
```

3. OpenDive’ı yeniden başlatın. Balona sağ tıklayıp **Ayarlar → ChatGPT → Oturumu kontrol et** yolunu izleyin. Modeli `auto` olarak bırakın ve ayarları kaydedin.
4. Boş bir metin düzenleyici açın. Balona Shift ile tıklayın ve “Bu pencerede yazı boyutunu nereden değiştiririm?” yazın. Rehberin doğru pencereyi tarif ettiğini kontrol edin. Gerektiğinde Windows’ta Ctrl+Shift+X, Mac’te Cmd+Shift+X ile durdurun.

Oturumu Codex yönetir. OpenDive parola veya oturum dosyası istemez. Model çağrısında görev, yakın konuşma geçmişi, arayüz bilgileri ve ekran görüntüsü Codex’e gider. Görüntü, işlem süresince geçici klasörde tutulur. Codex erişimi ve kullanım kotası hesabınıza bağlıdır. API anahtarıyla açılmış Codex oturumu bu seçenekte reddedilir. Ses tanıma ve seslendirme ayrı ayarlanır. İlk denemeyi yazılı yapın.

CLI bulunamazsa güncel bir yerel kurulum kullanın. Gerekirse `OPENDIVE_CODEX_BIN` ortam değişkenini güvendiğiniz gerçek çalıştırılabilir dosyanın mutlak yoluna ayarlayıp uygulamayı yeniden açın. Windows’ta dosya adı `codex.exe` olmalıdır. PowerShell ve CMD başlatıcıları desteklenmez. Bu kurulumdaki Codex daha yeni bir sürüme güncellenirse seçenekler ve çıktı biçimi değişebilir.

## Hızlı kararları nasıl kontrol ederim?

Kişisel talimatlar boşken otonom moddaki tam düğme eşleşmeleri ve basit kaydırmalar her iki hız ayarında da cihazda işlenebilir. İsteğe bağlı ikinci model **En Hızlı (Anlık)** ayarındadır. Tanılama kaydında görev numarasının yanında hangi yolun kullanıldığını görebilirsiniz.

| Kayıt | Ne zaman seçilir? | Ne yapar? |
|---|---|---|
| `local` | Otonom modda “aşağı kaydır” veya arayüz ağacında tek bir etkin “İleri” düğmesi varken “İleri tıkla” | Bu karar için model çağrısını atlar. Rehber modunda tıklama hedefini işaretler. |
| `decider` | Kısa bir tıklama talebinde tam eşleşme yoksa ve ikinci bir model seçilmişse | Aynı sağlayıcının hızlı modeli en fazla 48 görünür seçenekten bir kimlik seçebilir. Otonom tıklama öncesi onay gerekir. |
| `photo` | “İkinci fotoğrafa tıkla” | Erişilebilir görseller arasından sırayla seçer ve hedefi tekrar kontrol eder. |
| `clarify` / `page-error` | Birden fazla aday veya başlıkta belirgin bir 503 hatası | Tıklamadan bilgi verir. |
| `learned` | Aynı uygulama, pencere başlığı ve komutta daha önce kullanılan düğme tek bir hedefle eşleşirse | Hedefi yeniden bulur ve onay ister. |
| `planner` | Çok adımlı iş, uygun hedef bulunamaması, geçersiz seçim veya zaman aşımı | Ana model görevi mevcut kurallarla planlar. |

**Hızlı karar modeli** alanını boş bırakmak yerel kuralları korur. Ayrı bir model seçerseniz ekran bilgileri bu modele de gönderilebilir. İkinci modelin bekleme sınırı 1,6 saniyedir. Bu süre aşılırsa ana modele dönülür ve toplam süre uzayabilir. Tıklama öncesi kontrolün yeri, adı, rolü veya pencere başlığı değişmişse işlem durur. Yerel kararın atladığı kısım model çağrısıdır. Ekran okuma ve giriş süreleri devam eder.

## OpenDive neyi öğreniyor?

- **Bekleme süreleri** uygulama tanınırsa tıklama, yazma, kaydırma, tuş ve sürükleme için ayrı hesaplanır. Üç görünür tepkiden sonra süre uyarlanır. Art arda iki tepkisiz işlem ölçümü sıfırlar.
- **Düğme tercihleri** için öğrenmeyi açın, kişisel talimatları boş bırakın ve otonom modu kullanın. Modelin tek bir düğmeye yönlendirdiği uygun isteklerde ekran değişirse geçici bir öneri oluşabilir. Aynı uygulama, pencere başlığı ve komutta benzersiz eşleşme yeniden bulunur. Öneriyi onayladığınızda ekran tekrar değişirse tanınan uygulamadaki eşleşme sonraki oturumlar için kaydedilebilir. Her öneri için yeniden onay gerekir.
- **Yerel kayıtlar** en fazla 128 düğme eşleşmesi içerir. Eşleştirme için tuzlanmış özet değerler kullanılır. Öğrenme dosyalarında ekran görüntüsü, koordinat veya açık komut metni tutulmaz. Ayarlar’dan öğrenmeyi kapatın veya **Belleği Sıfırla** ile kayıtları silin.

Ekrandaki değişiklik bir ipucudur. Animasyonlar bu kontrolü yanıltabilir. Model ağırlıkları değişmez. Erişilebilirlik verileri yetersizse görsel model ekranı ve görevi alabilir. Sağlayıcının veri kuralları geçerlidir.

## Takılma veya 503 bildirimi

Balonda görünen aşamayı, süreyi ve hata kodunu not edin. Web sayfasının kendi 503 hatası ile görsel modelin veya ses tanımanın hatası farklı kaynaklardan gelebilir. [Kısa bildirim formunu açın](https://github.com/hasanyahsitr/opendive/issues/new?template=hata-bildirimi.yml). Anahtar, kişisel bilgi veya özel ekran görüntüsü paylaşmayın.

## Yerel MCP bağlantısı

MCP, haricî bir istemcinin OpenDive’a istek göndermesini sağlar. Model hesabının aboneliğini aktarmaz. ChatGPT bağlantısını kullanmak için MCP’yi açmanız gerekmez. Claude, Gemini veya Grok hesabının tek başına OpenDive’a model erişimi verdiği varsayılmamalıdır.

1. Ayarlarda **MCP → Bu oturumda aç** seçin. Her oturum yeni bir adres ve gizli anahtar üretir.
2. Güvendiğiniz yerel istemcide Streamable HTTP bağlantısı seçin. **Adresi kopyala** ile URL’yi alın. **Anahtarı kopyala** ile aldığınız değeri yalnızca istemcinin Bearer alanına girin. Panoyu temizleyin. Anahtarı sohbete, kaynak koda veya ekran görüntüsüne eklemeyin.
3. Örneğin Codex CLI’yi ayrı bir MCP istemcisi olarak kullanmak için PowerShell’de önce adresi, sonra anahtarı kopyalayıp ilgili satırları çalıştırın. Bu adım istemcinin yerel yapılandırmasına sunucu kaydı ekler.

```powershell
# Adresi kopyaladıktan sonra
$odUrl = (Get-Clipboard -Raw).Trim()
# Anahtarı kopyaladıktan sonra
$env:OPENDIVE_MCP_TOKEN = (Get-Clipboard -Raw).Trim()
Set-Clipboard -Value ""
codex mcp add opendive --url $odUrl --bearer-token-env-var OPENDIVE_MCP_TOKEN
codex
```

4. İstemciden önce `opendive_status` çağırmasını isteyin. Sonra `opendive_observe` çağrısını OpenDive’da reddederek ekran paylaşılmadığını kontrol edin. Bağlantıyı kapatınca eski anahtar kullanılamaz. Çalışan bir görevi ayrıca durdurun. Codex’ten çıktıktan sonra kaydı ve oturum değişkenini kaldırabilirsiniz.

```powershell
codex mcp remove opendive
Remove-Item Env:OPENDIVE_MCP_TOKEN
```

| Araç | Yetki |
|---|---|
| `opendive_status` | Mod, durum ve adım numarasını verir. |
| `opendive_stop` | Çalışan görevi durdurur ve bekleyen onayı iptal eder. |
| `opendive_run_task` | Yerel onayla seçili modda yeni bir görev başlatır. Kabul yanıtı, görevin tamamlandığı anlamına gelmez. |
| `opendive_observe` | Her çağrıda ayrı onayla birincil ekranın **tam görüntüsünü** istemciye gönderir. Bildirimler ve başka pencereler de görünebilir. |

Onay bekleme süresi 45 saniyedir. Bağlantı yalnızca 127.0.0.1 üzerindedir. Uzak bir sohbet sitesinin bu adrese erişmesi beklenmez. Bağlantıyı internete açmayın. Onay verdiğiniz masaüstü görevi, OpenDive’ın kendi sağlayıcısına ekran bilgisi gönderebilir.

## Yerel Swift ve Windows istemcilerini denemek

[OpenDive Native](../native/README.md) ayrıca kurulur. Aynı anda tek masaüstü denetleyicisi çalıştırın. macOS 14 ve üzeri için Swift 6, Command Line Tools ve Python 3.12 ile depo kökünde aşağıdaki komutları kullanın.

```sh
cd native
./scripts/install.sh --open
```

Swift sürümünde tek uygulama seçimi, arka plan komutları, canlı oturum, uygulama notları ve görev geçmişi bulunur. Native MCP sunucusu için yerel istemcinize `native/.venv/bin/python` dosyasının tam yolunu ve `-m freefall.cli mcp` argümanlarını verin. Bu sürüm daha geniş yetkili dokuz araca sahiptir. Tauri sürümünün dört araçlı onay modeli bu sunucu için geçerli değildir. Yalnızca güvendiğiniz bir istemci kullanın ve önce dry-run modunu seçin.

Windows Native deneysel komut satırı sürümü [kurulum örneğinde](../native/README.md#experimental-windows-client) anlatılıyor. Tam ekran yerine tek uygulamayı paylaşmak için `--private` kullanın. Arayüzü ve ChatGPT seçeneğini birlikte denemek için üstteki Windows paketini kullanın.
