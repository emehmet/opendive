# OpenDive ve Freefall incelemesi

**15 Aralık 2026 · OpenDive 0.6.0-1 deneme sürümü**

Freefall’ın bu revizyonu macOS’a öncelik veriyor. Windows için de çalışan bir Rust istemcisi, ekran yakalama, UI Automation ve kurulum betikleri var. Windows istemcisi komut satırından çalışıyor. Swift arayüzünün tamamı Windows’a taşınmamış. OpenDive kullanıcılarının iki platformda da aynı arayüzden ChatGPT, MCP ve hızlı kararlara erişmesi için bu üç özelliği mevcut Tauri uygulamasına ekledik.

[Kurulum ve ilk deneme](desktop-integrations.tr.md) · [Tüm dosyaların karşılaştırması](freefall-files.csv) · [İncelenen Freefall kaynağı](https://github.com/walidboulanouar/freefall/tree/a6bd2ef7f8ec3f9546e16b10a73d0e1864678286) · [Lisans](../native/LICENSE)

## Hangi özelliği nerede bulacağım?

| Özellik | Windows ve macOS kurucuları | Ayrı Swift uygulaması | Deneysel Windows istemcisi |
|---|---|---|---|
| Arayüz | OpenDive balonu ve ayarları | Menü çubuğu, kurulum, paylaşım ve geçmiş | Terminal |
| ChatGPT | Codex CLI üzerinden planlama | Codex app-server üzerinden planlama | Python sağlayıcısı Windows’ta güven denetimini geçemediği için kapalı |
| MCP | Oturuma bağlı dört araç, görev ve ekran için ayrı onay | Python köprüsü, dokuz araç | Aynı Python köprüsüne bağlı oturumla sınırlı |
| Karar verme | Yerel kurallar, isteğe bağlı hızlı hedef seçimi ve ana planlayıcı | Anlık komutlar, karar modeli ve planlayıcı | Paylaşılan Python motoru |
| Ekran kapsamı | Monitör tabanlı. MCP gözlemi birincil ekranı paylaşır | Tek uygulama ve ekran paylaşımı | Tam ekran varsayılan, tek uygulama için `--private` |
| Giriş | Rehber ve Otonom | Rehber, prova, arka plan ve izinli doğrudan denetim | Prova, arka plan ve rehber. Doğrudan denetim kapalı |
| Hatırlama | Mevcut yerel çalışma süreleri ve kullanıcı talimatları | Uygulama notları, görevler ve geçmiş | Bağlı motorun oturum özellikleri |

Swift ve deneysel Windows istemcisi [native](../native/README.md) dizininde. İkisi de ana yükleyiciden bağımsız kuruluyor. Native sürümün kendi uygulama kimliği, anahtarlık hizmeti, veri dizini ve 18765 numaralı yerel bağlantı noktası var. Kaynak projenin güncelleme kanalı kaldırıldı. Bu ayrım aynı bilgisayardaki asıl Freefall kurulumunun verilerini korur.

## Kaynağın kapsamı

[Dosya haritası](freefall-files.csv) 485 dosyanın kaynak yolunu, SHA-256 özetini, boyutunu, metin satırı sayısını ve karşılık gelen OpenDive yolunu gösterir. Envanterde testler dahil 194 Python dosyası (42.592 satır), 135 Swift dosyası (25.819 satır) ve 51 Rust dosyası (13.736 satır) var. Python dosyaları söz dizimi ağacına ayrıldı. El incelemesi aşağıdaki davranışları belirleyen kod yollarına odaklandı. Envanter her satırın elle denetlendiği anlamına gelmez.

| Dosya karşılığı | Sayı | Kapsam |
|---|---:|---|
| `same` | 191 | İçeriği aynı olan dosyalar |
| `adapted` | 142 | Uygulama kimliği, yollar, portlar, komutlar, ses denetimi ve testler için değişen dosyalar |
| `replaced` | 3 | Native README, gitignore ve uygulama simgesi |
| `omitted` | 149 | Linux istemcisi, özgün paketleme ve güncelleme sistemi, tanıtım sayfaları, bazı testler, betikler ve depo yapılandırmaları |

Swift kaynakları ve testlerinin tamamı aktarıldı. Python ve Rust tarafında masaüstü oturumu için gerekli bileşenler, Windows arka uçları ve testler seçildi. Uyumluluk amacıyla bazı modül ve protokol adları korunuyor. Kaynağın MIT telif bildirimi [native/LICENSE](../native/LICENSE) içinde.

## Uygulamada değişen davranışlar

### 1. Abonelik ve model erişimi

[Freefall sağlayıcısı](../native/src/freefall/providers/chatgpt.py) Codex app-server ile haberleşiyor. POSIX sahiplik denetimi nedeniyle Windows’ta CLI bulma yolu kapanıyor. [OpenDive sağlayıcısı](../src-tauri/src/codex.rs) Windows’ta yerel EXE ve npm dağıtımlarını, macOS’ta güvenilen çalıştırılabilir dosyaları arıyor. npm paketinin güncel `bin` ve eski `codex` dizin düzenleri hesaba katıldı.

OpenDive oturum tipini `codex login status` çıktısıyla doğruluyor. Model planı için geçici çalışma dizininde `codex exec` çalıştırıyor. Görev standart girdiden veriliyor. CLI’ye ekran görüntüsü geçici dosyayla iletiliyor. Genel ortam değişkenleri, sağlayıcı API anahtarları ve MCP ayarları aktarılmıyor. Beklenmeyen araç yanıtları ile yarım kalan planlar reddediliyor. Dönen plan [masaüstü döngüsündeki](../src-tauri/src/agent.rs) normal kontrollerden geçiyor.

**Sınır** · Her model adımında yeni CLI süreci başlıyor. Uzun görevlerde gecikme ve abonelik kotası ölçülmeli. Model çıktısının gerçek bir hesapla uyumu henüz doğrulanmadı. Hesap uygunluğu, istek sınırları ve hizmet şartları sağlayıcıya bağlı.

### 2. MCP ve izinler

[Native köprü](../native/src/freefall/mcp/__init__.py) oturumla haberleşiyor. Görev, durum, liste, gözlem, doğrudan eylem, hedefleme, karar, durdurma ve mod seçimi sunuyor. Bu geniş yetkiler için yerel, güvenilen bir istemci kullanılması gerekir.

[Tauri sunucusu](../src-tauri/src/mcp.rs) varsayılan olarak kapalıdır. Yalnızca yerel adrese bağlanır. Her açılışta yeni bir anahtar verir. Tarayıcı Origin başlığıyla gelen, yanlış Host kullanan veya geçersiz anahtarlı istekleri reddeder. Dört araçla sınırlıdır. Onay almadan durum okunabilir ve görev durdurulabilir. Yeni görev veya ekran paylaşımı için yerel onay gerekir. İstemcinin bir görevi değiştirerek yönlendirmesine ya da kendisini onaylamasına izin verilmez.

**Sınır** · MCP ile bir yerel masaüstü istemcisinin araç çağırması, Claude, Gemini veya Grok kişisel aboneliğinin OpenDive’a taşınmasını sağlamaz. ChatGPT için ayrı Codex girişi kullanılır. MCP gözlemini onaylamak ekranda görülen hassas içeriği de paylaşabilir.

### 3. Hız, tekrarlar ve öğrenme

[Anlık komutlar](../native/src/freefall/instant.py), [yerel kararlar](../native/src/freefall/decide/local.py), [güvenlik denetimi](../native/src/freefall/safety/gate.py) ve [planlama döngüsü](../native/src/freefall/brain/loop.py) farklı aşamalardır. Native sürüm İngilizce kısayolları ve yerel kararları korur. Tauri sürümündeki [karar kodu](../src-tauri/src/decide.rs) Türkçe ve İngilizce kısa komutları destekler. “İleri tıkla” gibi bir istek yalnızca bir etkin hedefle eşleşirse ana model çağrısını atlayabilir. Ekranda birden fazla benzer hedef varsa ikinci modelin seçimi onay gerektirir. Özel talimatlar varsa karar ana modele bırakılır.

Yeni yol mevcut [tekrar açma korumasını](../src-tauri/src/launch.rs) korur. Zamanlama verileri beklemeleri uyarlamaya yardımcı olur. Native taraftaki [uygulama notları](../native/src/freefall/app_notes.py) ve [görev veritabanı](../native/src/freefall/tasks/__init__.py) ek bağlam sağlar. Bu mekanizmalar model ağırlıklarını eğitmez veya uygulamanın kendi kaynak kodunu değiştirmez. Yerel çalışma günlükleri yazılan metin içerebilir. Günlük dizinleri Git takibinden çıkarıldı.

**Ölçüm** · Yalıtılmış Linux Xvfb masaüstünde bir ısınma turundan sonra her işlem ve fare hızı için 20 ölçüm alındı. [Test](../src-tauri/tests/form_timing.rs) gerçek giriş sürücüsü ve üç alanlı örnek form kullanır. Süre, komut dizisinin başlangıcıyla formun sonucu doğrulaması arasındadır.

| İşlem | Normal medyan | Ultra medyan |
|---|---:|---:|
| Tek düğmeye tıklama | 143 ms | 62 ms |
| Üç alanı doldurup formu tamamlama | 593 ms | 228 ms |

Bu ölçüm sadece fare ve klavye girişini karşılaştırır. Ekran analizi, model yanıtı, uygulama açılışı ve ses çözümleme ölçüme dahil değildir. Sonuçlardan gerçek kullanıcıya göre hız üstünlüğü veya önceki sürüme göre toplam kazanç çıkarılamaz.

### 4. macOS ve Windows

[Swift istemci](../native/app/Sources/FreefallClient) ekran yakalama, erişilebilirlik, öğe konumları, giriş ve durdurma denetimini yürütüyor. [Uygulama katmanı](../native/app/Sources/FreefallApp) izinleri, paylaşım seçimini, canlı oturumu, ses ayarlarını ve geçmişi yönetiyor. [Python oturumu](../native/src/freefall/server/session.py) model, görev ve istemci arasındaki akışı koordine ediyor. “OpenDive, dur” gibi seslenmeler ile Türkçe durdurma ifadeleri eklendi. Bunlar metne dönüştürülmüş konuşmada sınandı.

[Windows uygulama katmanı](../native/clients/windows/src/win) pencere kimliğini, görüntü yakalamayı, UI Automation erişimini ve klavye olaylarını işler. Tek uygulama yakalama, başka pencerelerden veri alınmasını azaltır. Arka planda yazma ve düğmeye basma, hedef uygulamanın sunduğu erişilebilirlik özelliklerine bağlıdır. Başsız istemci doğrudan denetim için izin toplayamadığından bu mod kapalı kalır. Tek uygulama modu henüz Tauri arayüzüne taşınmadı.

## Test kanıtları ve kalan işler

| Denetim | Sonuç |
|---|---|
| Kaynak Freefall | Python testlerinde 1.939 geçti, 36 atlandı. Rust istemci testlerinde 88 başarılı sonuç alındı. Platforma özel kodun tamamı bu sayılara dahil değil. |
| [Tauri ana uygulaması](https://github.com/hasanyahsitr/opendive/actions/runs/49657612155) | TypeScript, Vite, tarayıcı arayüz kontrolleri, Rust biçim ve Clippy denetimleri, Windows ve macOS testleri ile paketleme geçti. Yerelde 89 Rust birim testi ve HTTP entegrasyon testi geçti. |
| [Codex oturumu](../src-tauri/src/codex.rs) | Resmî CLI 0.177.4 ile Windows ve macOS’ta dosya bulma, seçenekler ve oturumsuz durum denetlendi. Başarılı plan yanıtı ve görüntü aktarımı için sahte CLI kullanıldı. |
| [MCP istemcisi](../tests/mcp_client.py) | Resmî Python SDK canlı Rust sunucusunda oturum başlattı, dört aracı listeledi ve masaüstü yokken görev ve görüntü isteklerinin reddedildiğini doğruladı. Arayüzde onay akışı sahte masaüstü olaylarıyla sınandı. |
| Hızlı karar | Yerel hedef, çakışan adlar, riskli işlem, hedefin taşınması, geçersiz model çıktısı ve zaman aşımı sınandı. İkinci model için yerel bir test sunucusu kullanıldı. |
| Native Python ve Rust | Linux’ta 1.252 Python testi geçti, 24 test atlandı. Rust testlerinde 88 başarılı sonuç alındı. Deneme motoru ve Windows istemcisinin simülasyonu birlikte beş komutu tamamladı. |
| [Windows Native](https://github.com/hasanyahsitr/opendive/actions/runs/49658501384) | GitHub Windows makinesinde tek uygulamaya arka planda yazma ve tıklama, parola alanını gizleme, ekran yakalama, basılı tuşları bırakma ve çift Escape ile durma dört ayrı senaryoda geçti. |
| [macOS Native](https://github.com/hasanyahsitr/opendive/actions/runs/49658501361) | 42 grupta 384 Swift testi ve 1.255 Python testi geçti. 21 Python testi atlandı. Swift uygulaması derlendi ve yerel imzası doğrulandı. |

**Bulunan ve düzeltilen hatalar** · Windows istemcisi eski bağlantı noktasını bekliyordu. Python ve Rust varsayılanları eşitlendi. Swift çizim testleri yoğunluk altında sıra bitmeden sonuç okuyordu. Testler sırayla çalışıyor ve her komutun tamamlandığını doğruluyor. Güncel npm paketindeki Codex dizini eklendi. Sesli durdurma, OpenDive adını ve Türkçe ifadeleri tanıyor.

### Kararlı yayımdan önce

1. Gerçek bir ChatGPT planıyla yazılı görev ve ekran görüntülü çok adımlı görev çalıştırılmalı. Kullanıcının kendi kotaları ve CLI sürümüyle gecikme ölçülmeli.
2. İki platformda da yerel kullanıcı onayından sonra gerçek bir MCP istemcisiyle görev tamamlama ve görüntü paylaşımı denenmeli. Reddetme, sürenin dolması ve bağlantının kesilmesi ayrıca kontrol edilmeli.
3. Fiziksel Mac üzerinde ekran kaydı, erişilebilirlik izni, mikrofon ve canlı ses sınanmalı. Windows’ta çoklu ekran, farklı ölçekler ve günlük uygulamalar denenmeli. Canlı YouTube ve Paint senaryoları bu sürümde tekrar edilmedi.
4. Tek uygulama yakalama ve arka planda işlem Tauri arayüzüne taşınırsa masaüstünün tamamını paylaşma gereği azaltılabilir. Öncesinde yetki ve pencere kimliği kontrolleri korunmalı.

## Sürüm kaydı

Ana uygulamanın [92cae57](https://github.com/hasanyahsitr/opendive/commit/92cae57) derlemesi 5 dakika 21 saniye sürdü. Bu süre GitHub’daki test ve paketleme işlerinin toplam duvar saatidir. Kullanıcı görevinin süresi değildir. Sonraki [44263db](https://github.com/hasanyahsitr/opendive/commit/44263db) değişikliği ayrı Native uygulamanın Türkçe ses denetimi ve testleriyle sınırlıdır.

[Windows arşivi](https://github.com/hasanyahsitr/opendive/actions/runs/49657612155/artifacts/16936680352) · [macOS Universal arşivi](https://github.com/hasanyahsitr/opendive/actions/runs/49657612155/artifacts/16935381185)

Dosyalar GitHub oturumu gerektirebilir ve 15 Mart 2027 tarihine kadar saklanacak şekilde oluşturuldu. Aşağıdaki SHA-256 değerleri GitHub Actions içinde paketlenen dosyalara aittir. Windows’ta arşivi açtıktan sonra PowerShell’de `Get-FileHash .\OpenDive_0.6.0-1_x64-setup.exe` komutuyla karşılaştırabilirsiniz. Bu ortamda arşiv indirme isteği HTTP 403 döndürdüğü için bağımsız kurulum denemesi yapılamadı.

```text
OpenDive_0.6.0-1_x64-setup.exe
0b60b60e0b2406bf7ecd029431183b2e39ee8309849ab67106fd94030a59b032

OpenDive_0.6.0-1_x64_en-US.msi
38f3e12256d71dbf715005177a7cad314e5c0400218770bb64fd988f3fc3340d

OpenDive_0.6.0-1_universal.dmg
6de21c473ab9d544ebaab581dd14e3d28be7b201f8a97a680534ca311514d44c
```
