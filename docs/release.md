## OpenDive 0.6.3 · App-specific learning and recovery

[**Download for Windows**](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_x64-setup.exe) · [Windows MSI](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_x64_en-US.msi) · [**Download for macOS**](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/OpenDive_0.6.3_universal.dmg) · [SHA-256](https://github.com/hasanyahsitr/opendive/releases/download/v0.6.3/SHA256SUMS.txt)

### What changed

- **Familiar controls.** OpenDive adapts its wait for each recognized app and interaction. A verified button suggestion can survive a restart after you approve its reuse. Suggestions still require approval. Reset Memory clears local matches and timings.
- **Fewer repeated steps.** A repeating sequence of screens prompts the planner to try a different approach. If the cycle persists, the task stops. A delayed click gets a fresh target check.
- **Photo selection.** Try “Click the second photo” with the photos visible. Local decisions skip image encoding and the vision request. The app must expose suitable controls. An ambiguous local match prompts a question.
- **Service delays.** Vision requests show the provider and elapsed time. Eligible HTTP vision and transcription requests retry once on 502, 503 or 504. This retry never replays a desktop action.

**Early release.** Local tests simulated service failures and photo targets. Live site behavior varies by browser, layout and permissions. Quit OpenDive before updating. Installers are unsigned. Check SHA-256 before opening. Stop with **Ctrl + Shift + X** on Windows or **⌘ + Shift + X** on macOS.

---

### Türkçe · İlk deneme

1. OpenDive’ı kapatın ve yukarıdaki paketi kurun. Kurucular imzasızdır. İndirdiğiniz dosyanın SHA-256 değerini kontrol edin.
2. Otonom modu seçin, kişisel talimatları boş bırakın ve öğrenmeyi açın. Önce kaydedilmemiş değişiklik bulunmayan bir pencerede yazılı olarak “Aşağı kaydır” komutunu deneyin.
3. Görseller ekrandayken “İkinci fotoğrafa tıkla” deyin. Uygulama uygun görselleri tanıtırsa seçim cihazda yapılır. Yetersiz bilgi varsa görsel model devreye girebilir. Windows’ta **Ctrl + Shift + X** ile durdurabilirsiniz.

**Bu sürümde** bekleme süreleri uygulamaya göre uyarlanıyor. Yeniden onaylanan düğme tercihleri cihazda hatırlanabiliyor. Tekrarlanan ekranlarda farklı bir yol deneniyor. Geçici 502, 503 ve 504 yanıtlarında uygun model istekleri bir kez daha deneniyor. Canlı Instagram oturumundaki 503 hatasının kaynağı henüz doğrulanmadı.

**Takılırsa** [Türkçe hata formuna](https://github.com/hasanyahsitr/opendive/issues/new?template=hata-bildirimi.yml) sürümü, işletim sistemini, uygulamayı, kişisel bilgilerden arındırılmış komutu, bekleme süresini ve hatanın nerede göründüğünü yazın. Bildirimler herkese açık. Anahtar veya özel görüntü paylaşmayın.

[Setup guide](https://github.com/hasanyahsitr/opendive/blob/v0.6.3/docs/desktop-integrations.md) · [Türkçe kurulum](https://github.com/hasanyahsitr/opendive/blob/v0.6.3/docs/desktop-integrations.tr.md) · [All changes](https://github.com/hasanyahsitr/opendive/compare/v0.6.2...v0.6.3) · [Report an issue](https://github.com/hasanyahsitr/opendive/issues)
