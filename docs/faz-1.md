# Börü | Faz 1

Börü, BUA Dive 5.0.0 tabanlı Windows asistanıdır. Rust paketleri, `buadive.exe` adı,
`BUADIVE_*` ortam değişkenleri ve `BUADive-Computer` veri klasörü uyumluluk için
korundu. Eski uygulamayla ayarlar ve kayıtlar ortak olabilir. Geçişte eski uygulamayı
tepsiden kapatın ve açıksa onun otomatik başlatma seçeneğini kapatın.

## Windows x64 üzerinde çalıştırma

Rustup, Visual Studio C++ Build Tools, Windows SDK ve PowerShell 7 gerekir.
Depo kökünde MSVC araçlarıyla aşağıdaki komutları çalıştırın.
Rustup sürümü `rust-toolchain.toml` dosyasından seçer.

```powershell
cargo build --locked -p buadive-app
./scripts/verify-windows.ps1 -Exe ./target/debug/buadive.exe
./target/debug/buadive.exe gui
```

DirectX 12 aygıtı olmayan ortamlarda pencere açılamazsa aynı PowerShell oturumunda
`$env:RUNE_CPU_FIRST = 'only'` ayarlayıp GUI komutunu tekrarlayın.
Bu seçenek pencereyi saydamlık olmadan CPU üzerinde çizer. Normal kullanımda
GPU ve Acrylic açık kalır.

İlk açılışta başlığı, sistem tepsisini ve pencereyi yeniden açmayı kontrol edin.
Ses paketi ve sağlayıcı hesabı yerel ölçüm için gerekmez.
Kurulum paketi için `./scripts/package.ps1` çalıştırın.
`target/release/Boru-Setup.exe` uygulamayı
`%LOCALAPPDATA%\Programs\Börü\buadive.exe` konumuna kurar ve Başlat menüsüne ekler.
Güncelleyici `CC7z/WinDive` deposunun kararlı sürümlerini kullanır.

## Performans

`verify-windows.ps1` ürün adını, sürümü ve 50 tekrarlı Arena sonuçlarını denetler.
Sonuçlar, işletim sistemi ve dosya özeti `target/boru-windows.md` dosyasına yazılır.
Windows CI bu dosyayı `boru-windows-baseline` adıyla saklar.
Sürüm iş akışı ayrıca geçici profilde kurulumu ve mevcut kurulumun değiştirilmesini sınar.

### Faz 1 sonuçları

Windows x64 GNU geliştirme derlemesi Wine 10 ve Xvfb ile çalıştırıldı.
Aşağıdaki ölçümler 50 tekrarlı `arena --trials 50` koşusundan alındı.

| Denetim | p50 | p95 | Eşik |
|---|---:|---:|---:|
| Durdurma onayı | 0 ms | 0 ms | <50 ms |
| Yerel komutu iletme | 0 ms | 0 ms | <100 ms |
| Akışta tamamlanan eylemi iletme | 0 ms | 0 ms | <30 ms |
| Ekran olayından sonraki eyleme hazır olma | 1 ms | 2 ms | <100 ms |

Eski, yinelenen veya yetkisiz eylem sayısı sıfırdı. Linux'ta aynı testin
marka değişikliği öncesindeki p95 değerleri sırasıyla 0, 5, 0 ve 30 ms,
sonrasında 0, 0, 0 ve 2 ms idi. İlk ölçüm sırasında derleme de sürdüğü için
bu farktan hız kazanımı çıkarılamaz.

Sanal ortamda DirectX 12 aygıtı bulunamadı. CPU modunda ilk kare tek açılışta
4.809 ms sürdü. Bunun 2.595 ms'lik kısmı ilk görünümün hazırlanmasına gitti.
Bu değerler donanım hızlandırmalı Windows performansını temsil etmez.
Gerçek Windows kurulumu, DirectX, mikrofon ve canlı masaüstü kontrolü henüz doğrulanmadı.

Linux'ta sıralı çalıştırılan son test paketinde 537 test geçti, 18 test atlandı.
`a_gemini_key_gets_one_request_for_the_whole_sentence` önceki koşuda
birden fazla kısmi komutu aynı isteğe eklediği için başarısız oldu.
Tekrarında geçti. Zamanlamaya duyarlı bu davranış ses aşamasında izlenmeli.

Arena kayıtlı senaryoları tekrarlayarak uygulama içindeki gecikmeleri ölçer.
0 ms, ölçümün milisaniye çözünürlüğünün altındaki süreleri de kapsar.
Mikrofon, bulut sağlayıcısı, gerçek uygulama açılışı ve SkyDive karşılaştırması bu ölçümün dışında.

## Bileşen kararları

| Bileşen | Faz 1 kararı | Gerekçe |
|---|---|---|
| Windows UI Automation, giriş denetimi, acil durdurma ve izin penceresi | Koru | Güvenli masaüstü kontrolü |
| Ses tanıma, VAD ve yönlendirme | Koru | Türkçe ses ve söz kesme için altyapı |
| Dive Reflex, OneJev, Dive Vision, llama.cpp | İsteğe bağlı bırak | Bulut odaklı akışta yerel üretken model gerekmiyor. Ultra Fast ayarı Reflex ve OneJev'i etkinleştirebildiği için bu profilde kapalı tutun. |
| training/dive_vision | Windows paketinin dışında tut | Eğitim araçları, uygulama çalışırken gerekmiyor |
| MCP, alternatif sağlayıcılar, diğer dillerin ses paketleri | İsteğe bağlı bırak | Temel test için hesap, sunucu veya ek indirme gerekmiyor |
| Linux ve macOS desteği | Koru | Platforma özel kod zaten koşullu derleniyor. Linux testleri ortak mantığı doğruluyor. |

Bu aşamada modül silinmedi. Faz 2'de model yönlendirmesi için aynı komut setiyle
ilk eylem süresi, toplam süre, hata oranı ve görev başına API çağrısı sayısı ayrı ölçülmeli.
