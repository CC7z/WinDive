# BörüAI | Faz 2 ve 3

## İlk çalıştırma

Windows x64 için imzasız geliştirme paketini bir klasöre çıkarın. Önce eski BörüAI veya BörüAI oturumunu tepsiden kapatın. Ses ayarlarını denemek için `BörüAI.exe` dosyasını açabilirsiniz. Bulut yönlendiricisini kullanmak için uygulamayı her seferinde aşağıdaki başlatıcıyla açın.

### Ücretsiz profille başlama

1. Paket klasöründe PowerShell açıp aşağıdaki komutu çalıştırın. Kaynaktan çalıştırıyorsanız betik `scripts` dizinindedir ve ayrıca `-Exe .\target\debug\BörüAI.exe` gerekir.
2. Model kimliği olarak `openrouter/free` veya hesabınızdaki bir `:free` modelini girin. Güçlü model alanı isteğe bağlıdır. Ekran görüntüsü göndermeyi kabul ediyorsanız ve model destekliyorsa görüntü sorusuna `e` yazın. API anahtarı gizli girilir.
3. **Settings → Model → OpenAI (BYOK)** altında **BörüAI Router** seçeneğini açıp **Save** düğmesine basın. OpenAI anahtarı gerekmez. Bağlantı testi de kotayı kullanır. Yerel üretken model istemiyorsanız **Ultra-fast** kapalı kalsın.

```powershell
.\start-boru.ps1 -Provider OPENROUTER -Limit 100
```

Faturalandırmanın kapalı olduğunu doğruladığınız bir Google AI Studio projesi de varsa iki sağlayıcıyla başlatabilirsiniz. Gemini model kimliğini `models/` ön eki olmadan girin.

```powershell
.\start-boru.ps1 -Provider GEMINI,OPENROUTER -GeminiUnbilled -Limit 100
```

Betik anahtarları dosyaya yazmaz. Anahtarlar uygulamanın süreç ortamında bulunur ve bazı alt süreçlere aktarılabilir. Yalnızca güvendiğiniz hesap ve uygulamaları kullanın. Birden çok sağlayıcı seçerseniz aynı görev metni, konuşma geçmişi ve izin verdiğiniz görüntüler hata durumunda diğer seçili sağlayıcılara gidebilir.

### Yönlendirici nasıl seçiyor?

Yerel Rust kodu önce görüntü desteğini, maliyet ayarını ve hatadan sonraki beklemeyi denetler. Uzun istekler, analiz, montaj veya yüksek akıl yürütme düzeyi için güçlü modele öncelik verir. Aynı sınıftaki modelleri geçmiş ilk yanıt süresine ve hatalara göre sıralar. Yerel LLM veya eğitim gerekmez.

Bir sağlayıcı kota veya bağlantı hatası verirse yanıt metni başlamadan diğer uygun modele geçer. İlk veri için olağan bekleme 8 saniye, karmaşık işlerde 20 saniyedir. Yanıt metni başladıktan sonra aynı eylemi başka bir modelde tekrarlamaz. Sonuçları ve kullanılan istek sayısını görev kaydından izleyebilirsiniz. Sabit bir ekranda 2–12 ayrı erişilebilir öğeye tek model yanıtıyla tıklanabilir. Her tıklama normal denetimlerden geçer. WhatsApp'tan indirmenin veya CapCut'ta kurgunun her ekranda çalışacağı garanti edilmez.

| Ortam değişkeni | İşlev |
|---|---|
| `BORU_<P>_KEY`, `BORU_<P>_MODEL` | Sağlayıcı ve tam model kimliği. P için GEMINI, OPENROUTER, NVIDIA veya XAI (Grok) kullanın. |
| `BORU_<P>_STRONG_MODEL` | Karmaşık görevler için isteğe bağlı ikinci model |
| `BORU_<P>_VISION`, `BORU_<P>_STRONG_VISION` | İlgili modele görüntü gönderme izni için 1 |
| `BORU_GEMINI_UNBILLED` | 1 ile Google projesinin faturalandırmasının kapalı olduğunu siz beyan edersiniz. |
| `BORU_ALLOW_PAID` | 1 veya betikte `-AllowPaid` ücretli modelleri de açar. NVIDIA ve xAI bu izin olmadan seçilmez. |
| `BORU_REQUEST_LIMIT` | Süreç başına yönlendirici deneme sınırı. Varsayılan 100. Elle 0 verilirse tüm istekler engellenir. |

Betik bu değişkenleri kendi sorularından oluşturur. Değişkenleri kendiniz ayarladıysanız aynı terminalde doğrudan `.\BörüAI.exe gui` çalıştırın. Sayaç uygulama kapanınca sıfırlanır. Hata ve yedek denemeleri sayılır. Bu sınır sağlayıcı faturası veya günlük kota takibi yapmaz. Ücretler, veri işleme koşulları ve ücretsiz erişim sağlayıcıya bağlıdır. Sohbet aboneliği tek başına API erişimini garanti etmez.

## Türkçe konuşma

**Settings → Voice → Whisper Small (Türkçe)** seçin ve yerel ses paketini indirin. Çok dilli Whisper Small ağırlıkları yaklaşık 194 MB. **Wake with “BörüAI”** seçeneğini açın. İsterseniz **Yanıtları Türkçe seslendir** seçeneğini de açın. Bunun için Windows'ta System.Speech tarafından görülebilen bir Türkçe masaüstü sesi (tr-TR) gerekir.

- “BörüAI” deyip dinlemeye geçmesini bekleyin. Ardından “CapCut’ı aç ve …” dediğinizde tanınan uygulama, cümlenin devamı gelirken açılabilir. Chrome, WhatsApp, Spotify, Discord, Not Defteri, Hesap Makinesi ve Dosya Gezgini de desteklenir.
- “Börü, hesap makinesini aç” da geçerlidir. Beklemede tek cümleyle verilen komut, sesin sonu doğrulandıktan sonra işlenir. Etkin dinlemede Whisper ilk kısmi çözümlemeyi yaklaşık bir saniyelik ses biriktiğinde başlatır.
- Çalışan görevi “Dur” veya “İptal et” ile kesin. Sesli yanıt okunuyorsa “Sus” veya “Dur” okumayı keser. Yankı koruması nedeniyle yeni komutu ayrı bir cümlede söyleyin. “Dinlemeyi bırak” sürekli dinlemeyi kapatır.

## Ölçüm

Linux'ta 545 test geçti, 18 atlandı. Dört örnek profille 1.000 yerel sıralamada ortanca süre 7,94 mikrosaniye, p95 9,26 mikrosaniye oldu. Bu ölçüm ağ, ses tanıma ve model yanıt süresini içermez.

Windows x64 geliştirme derlemesinin arayüzü Wine üzerinde CPU modunda açıldı. Her ölçüt için 50 tekrarlı Arena çalışmasında beş kontrol geçti. Faz 1 ve bu pakette yerel komutu iletmenin p95 değeri sırasıyla 0 ve 1 ms, ekran olayından sonraki eyleme geçişin p95 değeri 4 ve 3 ms oldu. 0 ms ölçüm çözünürlüğünün altındaki değerleri de içerir. Gerçek mikrofon, Windows Türkçe sesi ve canlı API'ler bu ortamda denenmedi.

### SkyDive karşılaştırması

Aynı bilgisayarda, aynı başlangıç ekranı ve komutlarla iki uygulamayı sırayla deneyin. Her eşleşmeye benzersiz bir `run_id` verin. Aynı başlangıç anından ilk görünür eyleme ve doğrulanmış sonuca kadar geçen milisaniyeleri iki ayrı CSV dosyasına kaydedin. Başarısız denemeler için `success` alanına 0, başarı için 1 yazın. İstek sayısı bilinmiyorsa son sütunu boş bırakın.

```csv
run_id,first_action_ms,total_ms,success,api_calls
```

```powershell
.\compare-skydive.ps1 -Boru .\boru.csv -SkyDive .\skydive.csv
```

Başarı oranları tüm denemeleri kapsar. p50 ve p95 yalnızca her iki tarafta da başarılı olan denemelerden hesaplanır. SkyDive kaydı bulunmadığı için gerçek bir hız oranı henüz ölçülmedi.
