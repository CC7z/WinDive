# Börü | Faz 5 · Telefon kumandası ve ses profili

Windows x64 geliştirme sürümüyle birlikte Android 8 ve üzeri için **Boru-Android-Faz5.apk** gelir. APK, telefonun yerel ağından uyandırma paketi yollar ve ev dışı uyandırma bağlantısını yönetir. Kumanda ve A7 paneli varsayılan tarayıcıda açılır. Güncel Chrome ve ekran kilidi olan bir telefon kullanın. Windows paketi imzasız, APK geliştirme anahtarıyla imzalıdır.

## İlk bağlantı

1. ZIP’i tamamen çıkarın. Çalışan Börü’yü sistem tepsisinden kapatın. Sesli komut kullanacaksanız bir kez `buadive.exe` açıp **Settings → Voice → Whisper Small (Türkçe)** paketini kurun, kaydedin ve tepsiden çıkın.
2. PC ve telefonları aynı özel Tailscale ağına ekleyin. Tailscale yönetiminden erişimi kendi cihazlarınızla sınırlayın. PC’de PowerShell açıp aşağıdaki komutu çalıştırın. Tailscale HTTPS için izin isterse ekrandaki yönergeleri izleyin.

   ```powershell
   tailscale serve --bg http://127.0.0.1:8789
   ```

3. `Telefon.cmd` çalıştırın ve Serve çıktısındaki **kendi** HTTPS adresinizi girin. Örnek biçim `https://pc.ornek.ts.net`. Hatırlama ve kapatma ayrı ayrı isteğe bağlıdır. Terminali açık tutun. Adres alanını boş geçerseniz PC’de `http://127.0.0.1:8789` ile yerel deneme yapabilirsiniz.
4. APK’yı telefona kurun, aynı HTTPS adresini yazın ve S25 kumandasını veya A7 panelini açın. PC terminalindeki **son sekiz haneli kodu** girin. İkinci telefon için yeni kod üretilir. APK kurmadan aynı adrese tarayıcıdan da gidebilirsiniz. Panel için adrese `/#panel` ekleyin.
5. Beş dakika boyunca geçerli olan kod beş yanlış denemeden sonra kilitlenir. Yeni kodu bekleyin. İki telefon aynı anda bağlı kalabilir. Telefonda da hatırlamayı seçmediyseniz 15 dakika hareketsizlikten sonra yeniden eşleşin.

Börü yalnızca 127.0.0.1 üzerinde dinler. HTTPS erişimi için özel [Tailscale Serve](https://tailscale.com/kb/1242/tailscale-serve) kullanın. Funnel kullanmayın, internete port açmayın. Tailscale Serve yapılandırması kalıcıdır. Yalnızca bu kurulum için kullandığınız HTTPS dinleyicisini `tailscale serve --https=443 off` ile kapatabilirsiniz. PC’yi yeniden başlatınca Windows oturumunuzu açıp `Telefon.cmd` çalıştırın. Windows parolası toplanmaz ve oturum kilidi atlanmaz.

**Cihazı kaldırmak için** telefondan “Bağlantıyı kes”e dokunun. Hatırlamayı hem PC’de hem telefonda seçtiyseniz erişim anahtarı 30 gün boyunca tarayıcıda saklanır. PC yalnızca özetini ve bitiş tarihini tutar. Kayıp telefonda Tailscale erişimini de iptal edin. Tüm cihazları kaldırmak için Börü’yü kapatın, `%LOCALAPPDATA%\Boru-telefonlar.json` dosyasını silin ve yeniden başlatın. Her eşleşmiş telefon gerçek imleci kontrol edebilir.

## Kullanım

- **Hava faresi** sekmesinde sensör izni verin. Telefonu dik tutup alana basılıyken bileğinizi döndürün, hareketi durdurmak için bırakın. Hassasiyeti kaydırıcıdan ayarlayın. İsterseniz dokunmatik alanı kullanın.
- **Panel** sekmesinde yüklü altı uygulama için kısayollar, görevi durdurma ve Windows medya denetimleri bulunur. Medya tuşlarının etkisi açık oynatıcıya bağlıdır. A7’yi yatay kullanabilirsiniz.
- **Dosya gönderimi** için JPEG, PNG veya UTF-8 TXT seçin. Dosya adının üzerinde en az 55 piksel yukarı kaydırın veya Gönder’e dokunun. Gelenler `%USERPROFILE%\Boru-Gelen` altında rastgele isimle saklanır ve otomatik açılmaz. Görseller yeniden kodlanır, konum gibi üst veriler silinir. Büyük görseller telefonda küçültülebilir. Aktarılan dosya en fazla 8 MiB olabilir. Her bağlantıda 30 gönderim denemesi hakkı vardır. HEIC kullanıyorsanız JPEG’e dönüştürün.
- **Bilgisayarı kapat** yalnızca Windows’ta ve PC’de izin verildiğinde görünür. Onayı 20 saniye içinde verin. Kapatma hemen istenir. Uygulamalar zorla kapatılmaz. Önce çalışmalarınızı kaydedin.

## Türkçe komut ve konuşmacı tanıma

Türkçe konuşmanın metne çevrilmesi için Whisper, konuşanın kayıtlı sese benzerliğini ölçmek için WeSpeaker CAM++ kullanılır. İkisi de PC’de çalışır. Ses filtresi başlangıçta kapalıdır.

1. Börü kapalıyken `Sesimi-Tanit.cmd` açın. Üç cümleyi ayrı ayrı Enter’a basarak yaklaşık dört saniye içinde okuyun. Ardından dördüncü cümleyle kontrol edin. `OwnerMatch` eşleşme, `NonOwner` eşleşmeme, `InsufficientAudio` yetersiz ses veya kullanılamayan profil demektir.
2. `Telefon.cmd` ile tekrar başlatın. Telefonda **Türkçe komut söyle** düğmesine dokunun. İzin verin, konuşun ve **Bitir ve tanı** düğmesine basın. Kayıt en fazla 10 saniye sürer. “Hesapla 12 çarpı 3” sonucu gösterir. “Not Defteri’ni aç” için tanınan kısayolu onaylayın. “Dur” mevcut görevi keser. Telefon ses komutları uygulama kısayolları, basit hesap ve durdurma ile sınırlıdır.
3. PC mikrofonuyla ses kontrolü için `.\buadive.exe speaker check` çalıştırın. Profili kaldırmak için Börü’yü kapatıp `.\buadive.exe speaker forget` çalıştırın. Tekrar kayıt eski profilin yerine geçer. Ham kayıtlar profil dosyasına yazılmaz. Ses vektörü `%APPDATA%\BUADive-Computer\voice-profile.json` içinde kalır.

Filtre açıkken konuşmanın bitmesi beklenir. Çok kısa komutlar veya farklı mikrofonlar hatalı reddedilebilir. “Dur” için eşleşme aranmaz. Ses benzerliği bir güvenlik doğrulaması değildir. Ses kaydıyla taklit edilebilir. Telefon düğmelerinin yetkisi eşleşmeye dayanır.

## Bilgisayarı uyandırma

- **Ev ağında** PC’nin Ethernet adaptöründe ve BIOS/UEFI’de Wake-on-LAN desteklenmeli ve etkin olmalıdır. Bilgisayarı adaptöre ve kablolu ağa bağlayın. `getmac /v` ile kablolu ağ kartının MAC adresini bulun. Android uygulamasındaki ev ağı bölümünden gönderin. Önce uykudan deneyin. Tam kapalı durumdan açma model, ağ kartı, güç ve Windows Hızlı Başlatma ayarlarına bağlıdır.
- **Ev dışından** evde açık kalan ayrı bir bilgisayar veya Raspberry Pi gerekir. Bu cihaza Python 3 ve Tailscale kurun. `wake_relay.py` dosyasını bu cihaza kopyalayın. İlk komutta örneği kendi PC’nizin Ethernet adresiyle değiştirin. İkinci komutu ayrı terminalde çalıştırın.

  ```sh
  python3 wake_relay.py 02:11:22:33:44:55
  tailscale serve --bg http://127.0.0.1:8790
  ```

  Betik çalışır durumda kalmalıdır. Telefonun ev dışı bölümüne bu ikinci cihazın özel HTTPS adresini ve cihazın ev dizinindeki `.boru-wake` dosyasından 43 karakterlik anahtarı girin. Anahtar uygulamada saklanmaz. Betik yalnızca önceden belirlenen MAC adresine 15 saniyede bir paket gönderir. Paketin gönderilmiş olması PC’nin açıldığını kanıtlamaz.

## Kaynaktan derleme ve test

- Rust uygulamasını `cargo build --locked -p buadive-app` ile derleyin. Windows’ta kaynak derlemesi için `.\scripts\install-speaker.ps1 -Exe .\target\debug\buadive.exe` model ve ONNX Runtime dosyalarını SHA-256 denetimiyle kurar. Hazır ZIP’te bunlar vardır.
- Android için JDK 17–21, Android SDK platform 35, Build Tools 35.0.0 ve zip gerekir. Linux’ta `ANDROID_HOME` ayarlandıktan sonra `bash mobile/android/build.sh` çalıştırın. Geliştirme anahtarı `artifacts/keys` altında kalır. Paylaşmayın.
- `python scripts/test-wake.py` yerel istekleri ve paket içeriğini gerçek yayın göndermeden sınar. `cargo test --locked -p buadive-app phone::` eşleşme, kısıtlı komutlar ve tek kullanımlık onayı sınar.
- İzole Linux masaüstünde Chromium, Playwright, xwininfo ve Mousepad kuruluysa `target/debug/buadive gui --phone --phone-port 17923 --phone-inbox artifacts/f5/photos --phone-trust artifacts/f5/pairs.json --phone-voice 2>phone.log` çalıştırın. Ayrı terminalde `python scripts/test-phone.py phone.log --test-voice` iki istemci ve sahte mikrofonla deneme yapar. Test gerçek imleci oynatır. Model yoksa son seçeneği kaldırın. Testteki alternatif Whisper arka ucu için ilk komuta `--phone-onnx-dir MODEL_DIZINI` ekleyin. Python ortamında sherpa-onnx ve NumPy gerekir.
- Model kaynakları [WeSpeaker CAM++](https://github.com/k2-fsa/sherpa-onnx/releases/tag/speaker-recongition-models) ve [ONNX Runtime 1.24.4](https://github.com/microsoft/onnxruntime/releases/tag/v1.24.4). APK ve Windows sürümü fiziksel S25 Ultra, A7 veya ASUS TUF üzerinde denenmedi.
