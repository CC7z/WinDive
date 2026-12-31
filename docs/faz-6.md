# Börü | Faz 6 · Görsel kontrol

iPhone 8 Plus için Safari’de çalışan bir kamera sayfası, PC için yerel tarayıcıda açılan bir kontrol paneli ve dört yönlü hareket denetimi eklendi. S25 ve A7 kumandaları aynı anda bağlı kalabilir. iPhone için ek uygulama gerekmez.

## Kurulum

1. Windows x64 ZIP dosyasını tamamen çıkarın. Mevcut Börü oturumunu sistem tepsisinden kapatın. `vision` klasörünü `buadive.exe` yanında tutun.
2. PC ve telefon arasında özel HTTPS bağlantısı kurun. [Faz 5](faz-5.md) bağlantısı hazırsa aynı adresi kullanın. Yeni kurulumda Tailscale’i PC ve telefonda aynı özel ağa bağlayın, erişimi kendi cihazlarınızla sınırlandırın ve PC’de PowerShell’den `tailscale serve --bg http://127.0.0.1:8789` çalıştırın. Genel internete port açmayın. Eski iOS sürümünüz için uyumlu bir Tailscale istemcisi veya başka bir güvenilir özel HTTPS bağlantısı gerekir.
3. `Gorsel-Kontrol.cmd` açın. Kendi Tailscale HTTPS adresinizi girin. Hatırlama ve bilgisayarı kapatma izinleri isteğe bağlıdır. Görsel kontrol için ikisi de kapalı kalabilir. PC kamerasıyla yerel deneme yapacaksanız adresi boş bırakın.
4. Windows’ta panel varsayılan tarayıcıda açılır. Açılmazsa terminaldeki **yalnız PC** bağlantısını aynı PC’de açın. Bu bağlantının sonundaki anahtarı paylaşmayın. Terminali açık tutun.
5. iPhone’da Safari ile panelde yazan **kamera adresini** açın. Adres `/kamera` ile biter. PC panelindeki sekiz haneli kamera kodunu girin. Faz 5 terminal kodu yalnızca kumandalar içindir. **Kamerayı aç** düğmesine dokunup izin verin. Ön ve arka kamera arasında geçmek için önce kamerayı durdurun.
6. Telefonu sabitleyin, tek elinizi iyi aydınlatılmış bir ortamda kadraja alın. Safari’yi ön planda tutun. Kamera sayfası gizlenince çekim durur. İlk çalıştırmada el modeli ve WebAssembly dosyaları PC’den yüklenir.

Kamera görüntüsü telefonda işlenir. PC’ye görüntü, ses veya video yerine yalnızca 21 el noktasının iki boyutlu konumları ve sıra numarası iletilir. El görünmezse boş veri gönderilir. Kamera için ayrı ve geçici oturum açılır. Kamera anahtarı dosya yükleme, fare, kapatma veya masaüstü paneli yetkisi vermez. Kamera kodu beş dakika sonra değişir. Beş hatalı denemeden sonra PC’den kodu yenileyin. Tek kamera yuvasını boşaltmak için **Kamera bağlantısını kes** düğmesini kullanın.

## El hareketleri

Önce **Deneme** modunda hareketi deneyin. Bu mod sadece hareketin yönünü gösterir. Parmaklarınızı açın, başparmağınızla işaret parmağınızı birleştirip elinizi kadrajın yaklaşık beşte biri kadar kaydırın ve parmaklarınızı ayırın. Hareketi tek eksende yaklaşık bir saniyede tamamlayın. Bir sonrakinden önce kısa süre bekleyin.

PC panelinde **Pencere** veya **Dosya** seçin. Pencere için açılır listeden hedef seçip **90 saniye etkinleştir** düğmesine basın. Yeni açtığınız pencere görünmüyorsa yenileme düğmesini kullanın.

| Hareket | Pencere | Dosya |
|---|---|---|
| Sola | Sol yarıya yerleştir | Önceki dosya |
| Sağa | Sağ yarıya yerleştir | Sonraki dosya |
| Yukarı | Büyüt | Koleksiyon klasörüne kopyala |
| Aşağı | Normal boyuta döndür | İlk dosyaya dön |

- Dosya modu, Faz 5 kumandasından `%USERPROFILE%\Boru-Gelen` içine gönderilmiş son 100 JPEG, PNG ve TXT dosyasını listeler. Dosyalar özgün konumunda kalır. Aynı adlı kopyanın üzerine yazılmaz. Listeyi güncellemek için kontrolü durdurup yeniden açın.
- Pencere başlığı değişirse hedefi tekrar seçmeniz gerekebilir. Bazı programların en küçük pencere boyutu, ekranın yarısından büyük olabilir. Hareketle pencere kapatma veya dosya silme işlemi yoktur.
- **Kontrolü durdur** veya panel odaktayken **Esc** kullanın. Eylemler 90 saniyede, kamera iletimi iki saniye kesilince veya PC panelinden üç saniye haber gelmeyince durur. El kaybolduğunda yarım kalan hareket iptal edilir. Çok yavaş bağlantılarda veya arka plana alınan sekmelerde yeniden etkinleştirmeniz gerekebilir.
- Görsel özellikler için ücretli API veya ses modeli gerekmez. `Telefon.cmd` önceki kumandayı tek başına çalıştırır. Sesli komut ve ses profili kurulumu [Faz 5 kılavuzunda](faz-5.md) açıklanmıştır.

## Kaynaktan çalıştırma

```powershell
cargo build --locked -p buadive-app
python scripts/prepare-vision.py target/debug
.\target\debug\buadive.exe gui --phone --vision --phone-inbox "$env:USERPROFILE\Boru-Gelen"
```

Yerel denemede PC’de `http://127.0.0.1:8789/kamera` kullanılabilir. Özel HTTPS sunucusu için komuta `--phone-origin https://pc.ornek.ts.net` ekleyip adresi kendi alan adınızla değiştirin. HTTPS adresinde ek yol veya sonda eğik çizgi bulunmamalıdır. Sunucu 127.0.0.1 üzerinde kalır. Hazır paketteki [MediaPipe Hands 0.4.1675469240](https://www.npmjs.com/package/@mediapipe/hands) Apache 2.0 lisanslıdır. Hazırlama betiği paketin SHA-256 özetini denetler. Android APK Faz 5 ile aynıdır.

## Simülasyon

- `cargo test --locked -p buadive-app phone::` eşleşme, bozuk veriler, kararsız hareketler, yönler, zamanlama ve dosya sınırlarını sınar.
- İzole Linux masaüstünde Chromium, Playwright ve yazılımsal WebGL desteğiyle, boş bir klasör kullanarak `target/debug/buadive gui --phone --vision --phone-inbox /tmp/boru-test-inbox 2>vision.log` başlatın. Ayrı terminalde `python scripts/test-vision.py vision.log /tmp/boru-test-inbox --camera` çalıştırın. Test sanal bir video akışı üretir. Gerçek kamera gerektirmez. Log dosyasını paylaşmayın.
- Video testinde çizilmiş açık elden MediaPipe ile noktalar çıkarılır. Hareket testi ayrı olarak sentetik koordinat dizileri gönderir. Windows testine özel `--window` seçeneği yalnızca izole masaüstünde `F6-fixture.txt` adlı deneme dosyasının açık olduğu Not Defteri için kullanılır.
- Bu sürümde fiziksel iPhone 8 Plus, Safari performansı, gerçek el hareketleri, gerçek Windows donanımı veya dış ağ üzerinden erişim doğrulanmadı.
