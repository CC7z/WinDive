# BörüAI hızlı paneli

Windows x64 paketini bir klasöre çıkart ve `BörüAI.exe` dosyasını aç. Panel ekranın üstünde durur. `ses` ve `speaker` klasörlerini uygulamanın yanında bırak. Pakette Türkçe konuşmayı tanıyan Whisper Small, konuşma algılama için Silero ve yanıtları okuyan Fahrettin sesi var. Bunlar ilk açılışta yerelde yüklenir.

**Kurt baloncuğu** — Soldaki kurda tıklayınca üst panel tek bir baloncuğa küçülür. Tekrar tıklayınca açılır. Yarım kalan metni ve son yanıtı korur. Yazmaya devam etmek için metin alanına tıkla. Küçültmek mikrofonu kapatmaz ve işi durdurmaz. Yeni yanıt geldiğinde veya Börü komut dinlemeye başladığında panel açılır.

1. Yazı alanına `hesapla 12 x 3` yazıp Enter'a bas. Panel 36 göstermeli.
2. Mikrofon iznini ver. `ses durumu` ile kontrol et. Mikrofon simgesi bekleme dinlemesini de açıp kapatır. Mikrofon açıkken ses bilgisayarda işlenir.
3. `uyandırmayı öğret` yaz ve aralarda birer saniye bekleyerek üç defa “Börü” de. Modelin kendi telaffuzunu öğrenmesi özellikle kısa sözcüklerde işe yarar.
4. “Börü” de. Panelde “Dinliyorum” yazınca yedi saniye içinde komuta başla. Tek nefeste “Börü, hesapla yedi artı beş” de denenebilir. Kısa adın otomatik yazımı her seste güvenilir olmayabilir.
5. Konuşmayı veya işi kesmek için “dur”, “iptal et” ya da kare düğmeyi kullan. Yeni komut devam eden işin yerini alır. Daha önce tamamlanmış yazma veya açma işlemleri geri alınmaz. Tamamen kapatmak için sistem tepsisinde BörüAI simgesine sağ tıkla ve **Çıkış** seç.

## Birlikte çalışma

- **İşaret etme** — Fareyi erişilebilir bir Windows denetiminin üzerinde tutup “Börü, bu ne?” diye sor. Okuma o anki görevi kesmez. BörüAI Windows erişilebilirlik etiketini yerelde arar. Özel çizilmiş alanların etiketi olmayabilir.
- **Arka plan** — `başlık https://example.org`, `sayfayı oku https://example.org`, `youtube ara yelken`, `not al yarın ara`, `notları oku` ve `tabloya ekle ürün | 3` komutlarını dene. Web görevleri Edge veya Chrome ile ayrı, geçici bir profilde çalışır. Açık oturumlarını paylaşmaz. İstenen adreslere ağ erişimi gerekir.
- **Uygulama açma** — Yazı alanına `CapCut` yazıp Enter'a bas veya sesle “Börü, CapCut” de. Tek başına söylenen ad, bilgisayardaki tek bir kayıtla eşleştiğinde uygulama başlatılır. `CapCut nedir?` gibi sorular uygulamayı açmaz. Uygulama bulunamıyorsa `CapCut aç` diyerek yerel eşleşmeyi kontrol et.
- **Birden fazla uygulama** — `Steam'i ve Discord'u aç` iki uygulamayı da başlatır. `Steam veya Discord aç` ilk başarılı başlatma isteğinde durur. `Steam'den ROBRUN'u aç` gibi komutlarda oyunun bilgisayara kurulu olması ve adının Steam kaydıyla eşleşmesi gerekir.
- **Windows uygulama listesi** — Panel, Başlat menüsünü, masaüstü kısayollarını, Windows App Paths kayıtlarını ve Steam kütüphanelerini açılışta tarar. Yeni kurduğun bir uygulama bulunamazsa BörüAI'ı yeniden başlat. Bu komutlar API gerektirmez. Panel fareyi veya klavyeyi kullanmaz. Açılan uygulama kendi penceresini öne getirebilir.
- **Erken çalışma** — Konuşma sürerken anlaşılabilen hesapları önizler, web komutlarında boş tarayıcıyı hazırlamaya başlar. Adrese gitmek, bir uygulama açmak, dosyaya yazmak ve buluta soru göndermek için son metni bekler. Konuşmacı doğrulaması açıksa erken önizleme devre dışıdır.

## Öğrenme

| Amaç | Sırayla verilecek komutlar |
|---|---|
| Kalıcı bilgi | `hatırla adım Deniz` → `hatırlat adım` → `hafıza` → `unut adım` |
| Bir işlem dizisi kaydet | `kayda başla sabah` → `hesapla 7 + 5` → `notları oku` → `kaydı bitir` |
| Tek komutla öğret | `öğren günlük: hesapla 12 x 3 >> not al Toplam {sonuç}` |
| Yeniden çalıştır | `görevler` → `görev günlük` |
| Fare hareketi bağla | `hareket öğren günlük` yaz. İki saniyede bir L çiz. Sonra `hareket` yazıp aynı şekli çiz. |

Kayıt sırasında adımlar gerçekten çalışır. Yalnızca başarıyla tamamlanan yerel görev adımları kayda girer. En fazla 16 adım kaydedilir. `kaydı iptal et` kaydı bırakır. Fare hareketi için yalnızca istek üzerine iki saniye konum örneklenir. Konum ve hızdan bağımsız bir şekil saklanır. Belirsiz şekiller çalıştırılmaz. Kamera ve genel klavye takibi kullanılmaz.

Notlar, görevler ve hafıza yerelde `%LOCALAPPDATA%\Boru\background` altında şifresiz tutulur. Parola veya API anahtarı kaydetme. Uyandırma örneklerinin ses özellikleri `%LOCALAPPDATA%\Boru\uyandirma.json` dosyasındadır. Varsayılan örneklere dönmek için panel kapalıyken bu dosyayı kaldırabilirsin.

## Ayarlar ve hafıza

Mikrofonun solundaki sürgülere tıkla veya panele **ayarlar** yaz. Ayarlar varsayılan tarayıcıda yalnızca bu bilgisayara açık bir sayfada çalışır. Bağlantı 15 dakika geçerlidir. Sayfayı yenilersen veya süre biterse panelden yeniden aç. Ayarlar bağlantısını paylaşma.

**Hafıza** sekmesinde başlık ve değer girip kaydet. Örneğin başlık olarak `adım`, değer olarak `Deniz` gir. Panele `hatırlat adım` yaz. Kaydı düzenlemek veya silmek için listeden seç. Sesli komutlarla eklenen kayıtlar da aynı yerde saklanır.

**API ve modeller** sekmesinde anahtarlarını doğrudan ekle. Etkin anahtarların tümü aynı havuzda çalışır. Gemini için yalnızca faturalandırması kapalı projeyle devam et. OpenRouter için `openrouter/free` veya `sağlayıcı/model:free` seç. Öneriler sabittir. Hesabının erişebildiği başka modelleri kimliklerini yazarak ekleyebilirsin.

Birden fazla model seçebilirsin. İlk seçim kısa, ikinci seçim karmaşık komutlar için önceliklidir. Diğer seçimler yedektir. Seçimi kaldırıp tekrar seçmek sırasını değiştirir. Anahtarını kaydettikten sonra değişiklikler yeni komutlarda geçerli olur. `API durumu` etkin anahtar ve model eşleşmelerinin sayısını gösterir. Uygulama kapandığında anahtarlar silinir. Yeniden açınca sağlayıcıyı seç, anahtarını girip kaydet. Sağlayıcı ve model seçimleri yerelde saklanır.

## İsteğe bağlı ücretsiz API'ler

Anahtarsız yerel komutlar için bulut hesabı gerekmez. Alternatif olarak panel kapalıyken `Ucretsiz-API.cmd` aç. Buradan gelen modeller oturum boyunca ek olarak çalışır. Anahtarlar o oturum için maskeli istenir ve ayar dosyasına yazılmaz. İstemediğin alanı Enter ile geç. `API durumu` tanımlı model sayısını gösterir, sağlayıcıya istek yapmaz.

- OpenRouter için varsayılan `openrouter/free`. Belirli model seçersen `sağlayıcı/model:free` biçimini kullan.
- Gemini için yalnızca faturalandırması kapalı bir Google AI Studio projesinin anahtarını ve ücretsiz erişebildiğin model kimliğini gir. Panel hesap durumunu doğrulayamaz. Emin değilsen bu alanı geç.
- Hızlı panel ücretli yedek modele geçmez. Eski `BORU_ALLOW_PAID` ayarını dikkate almaz. Doğrudan EXE başlatırken tanımlı `BORU_OPENROUTER_*` ve `BORU_GEMINI_*` ortam değişkenlerini okuyabilir. Gemini için `BORU_GEMINI_UNBILLED=1` gerekir. Başlangıçta varsayılan oturum sınırı 100 bulut denemesidir. `BORU_REQUEST_LIMIT=0` bulut isteklerini kapatır.
- Model seçici bilgisayarda çalışır. Soru uzunluğu, içeriği, oturumdaki ilk yanıt süreleri ve hataları kullanır. Bulut yanıtları parçalar halinde gösterilir. Sağlayıcı limitleri ve hızları değişebilir. Ücretsiz rota kalmazsa yerel komutlar çalışmaya devam eder.

API açıksa yerel komut olarak tanınmayan son metin seçilen sağlayıcıya gönderilebilir. Ses kaydı, işaret edilen denetim ve hafıza dosyaları otomatik gönderilmez. Bulut metinle yanıt verir. Bu modda bilgisayarı yönetme yetkisi yoktur. Desteklenmeyen masaüstü işleri otomatik tıklamaya dönüştürülmez.

## Derleme ve kontrol

Windows'ta Rust araçlarıyla `cargo build --locked --release -p boruai-app` çalıştır. Python 3.12 ve MinGW x64 ile `python scripts/build-panel-voice.py target/release/BörüAI.exe` taşınabilir ses bileşenlerini kurar. `scripts/install-speaker.ps1` betiğinin `-Exe` seçeneğine aynı dosya yolunu vererek konuşmacı filtresinin ONNX çalışma zamanını ekleyebilirsin. `scripts/Ucretsiz-API.cmd` ile `scripts/ucretsiz-api.ps1` dosyalarını EXE'nin yanına koy.

```powershell
.\BörüAI.exe focus --ask "hesapla 12 x 3" --ask "API durumu"
.\BörüAI.exe replay-voice --panel --standby --execute --background .\deneme\boru.wav .\deneme\math2.wav
```

İkinci komut mikrofon açmadan paket içindeki örnekleri işler. Beklenen çıktı sırasıyla `wake` ve sonuç olarak `36`. Bu testteki uyandırma sesi varsayılan örneklerden biridir. Gerçek kullanıcı, gürültülü ortam ve farklı mikrofon performansı ayrıca ölçülmelidir. Eski tam arayüz `BörüAI.exe gui` komutuyla açılır ve kendi ayarlarını kullanır.
