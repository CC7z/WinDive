# Börü | Faz 4 · Bağımsız çalışma

Windows x64 paketini çıkarın. Eski Börü oturumunu tepsiden kapatıp `buadive.exe` dosyasını açın. **Settings → Controls → Bağımsız çalışma** seçeneğini açın ve kaydedin. Yeni komutlar tamamlanınca işlenir. Ayar kapalıyken tek görev için komutun başına **Arka planda** ekleyebilirsiniz.

Bu mod doğrudan yerel işlemleri ve ayrı bir tarayıcıyı kullanır. Desteklenmeyen istekler reddedilir. Kendi masaüstünüzde tıklama, tuş basma veya panoya kopyalama yapılmaz. Normal masaüstü modu önceki davranışını korur. Devam eden masaüstü işini önce durdurun.

## Hızlı deneme

Aşağıdaki satırlar bağımsız modda metin kutusuna ayrı ayrı yazılabilir.

```text
Hesapla 7 + 5
Not al Bugün hava çok güzel.
Notları oku
Öğren günlük: hesapla 12 x 3 >> not al Toplam {sonuç} >> tabloya ekle günlük | 36
Görev günlük
Görevleri listele
```

`>>` adımları ayırır. `{sonuç}` önceki adımın çıktısını nota veya CSV hücresine ekler. Hesaplama iki sayı ve tek işlem destekler. Görev, tüm adımlar başarıyla bittikten sonra adıyla kaydedilir. Aynı adın üzerine yazılmaz. Tekrar çalıştırma adımları yeniden uygular, önceki notlar ve satırlar korunur. Bir hata olursa daha önce bitmiş adımlar geri alınmaz.

Dosyalar Windows'ta `%LOCALAPPDATA%\Boru\background`, Linux'ta `$XDG_DATA_HOME/Boru/background` (varsayılan `~/.local/share/Boru/background`) altındadır. Notlar `notlar.txt`, tablo `tablo.csv`, öğrenilen görevler `tasks` dizininde düz metin olarak saklanır. Gizli bilgileri görev tanımına yazmayın.

## Ayrı tarayıcı

Edge, Chrome veya Chromium gerekir. Otomatik bulunmazsa `BORU_BROWSER` değişkenine tarayıcının tam dosya yolunu yazın. Her web adımı ayrı geçici profil açar. Normal pencereniz, oturumlarınız ve çerezleriniz kullanılmaz. Bir sayfadaki işlemleri aynı `web` adımının içine ekleyin. Tarayıcı işlemin sonunda kapatılır.

```powershell
.\buadive.exe background "başlık https://example.org"
.\buadive.exe background "sayfayı oku https://example.org"
.\buadive.exe background "youtube ara Türkçe gitar dersi"
.\buadive.exe background --plan .\ornek.json --learn "sayfa başlığı"
.\buadive.exe background "görev sayfa başlığı"
```

Tarayıcıda `title`, `read`, `fill`, `click` işlemleri desteklenir. Son üçü CSS seçicisi kullanır. `fill` ayrıca `value` alır. Yalnızca güvendiğiniz planları çalıştırın. Site üzerindeki işlemler gerçek sonuç doğurabilir. Tarayıcının geçici profili bunları geri almaz. Ağ erişimi, çerez onay sayfaları ve site değişiklikleri sonucu etkileyebilir.

## WhatsApp fotoğraflarını CapCut için hazırlama

```powershell
$env:BORU_WHATSAPP_IMAGES = 'D:\WhatsApp Fotoğrafları'
.\buadive.exe background "capcut hazırla 3"
```

Önceden indirilmiş JPG, PNG ve WebP dosyalarını değiştirilme zamanına göre seçer. 1–12 dosyayı yeni bir `CapCut` alt klasörüne kopyalar. Asıllar korunur. Canlı WhatsApp konuşmalarını açmaz ve CapCut içinde kurgu başlatmaz.

## Ses testi

Paketin `voice-tr` klasöründe altı sentetik Türkçe WAV kaydı bulunur. **Settings → Voice → Whisper Small (Türkçe)** seçip ses modelini kurun. Aşağıdaki komut tamamen yereldir. Üçüncü kayıt not dosyasına satır ekler.

```powershell
.\buadive.exe replay-voice --execute --background .\voice-tr\math.wav .\voice-tr\math2.wav .\voice-tr\note2.wav .\voice-tr\read.wav .\voice-tr\negative.wav .\voice-tr\stop.wav
```

Yalnızca tanıma için `--execute` ve `--background` seçeneklerini birlikte çıkarın. `--standby` uyanma sözcüğünü bekler. `--execute` tek başına yalnızca Hesap Makinesi veya Not Defteri açabilir.

### Çalışma alanındaki sonuçlar

- Linux'ta derlenen uygulama PCM16 verisini 16 kHz'e çevirdi. Varsayılan model sunucusuna erişilemediği için testte Whisper Small'ın ONNX sürümü ve RMS ses algılama kullanıldı.
- Seçilen altı kayıtta 7 + 5 ve 12 × 3 sonuçları 12 ve 36 çıktı. Bir not kaydedilip okundu. “Hesap makinesini açma” uygulama açmadı. “İptal et” durdurma sinyali olarak tanındı. Bu son testte çalışan bir iş kesilmedi.
- Farklı sentetik seslerle yapılan ek denemelerde bazı komutlar ve özellikle “Börü” yanlış tanındı. Altı örneğin sonucu genel tanıma doğruluğunu ölçmez.
- Linux'ta yerel test sayfasında alan doldurma, tıklama, sonucu okuma, nota ve tabloya yazma, kaydetme ve yeniden çalıştırma doğrulandı. Ön plandaki giriş alanına 64 karakter yazılırken klavye odağı, fare ve pano değişmedi.
- Windows x64 geliştirme derlemesi Wine üzerinde açıldı. Görev kaydetme ve tekrar çalıştırma denendi. Fiziksel mikrofon, gerçek Windows masaüstü ve canlı WhatsApp, CapCut veya YouTube oturumları test edilmedi.

### Kaynaktan test

```sh
cargo build --locked -p buadive-app
dbus-run-session -- xvfb-run -a python3 scripts/test-background.py
python scripts/test-turkish-replay.py --onnx-dir /tam/yol/sherpa-onnx-whisper-small
```

Tarayıcı testi Linux, Xvfb, Tkinter ve Chromium gerektirir. İsteğe bağlı ONNX testi için Python 3.12, `sherpa-onnx==2.0.4`, NumPy ve [Whisper Small ONNX](https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-whisper-small.tar.bz2) arşivindeki iki `.int8.onnx` dosyası ile `small-tokens.txt` gerekir. Ses testi normal mikrofon oturumu açmaz.
