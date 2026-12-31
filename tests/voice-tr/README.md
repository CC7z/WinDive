# Türkçe ses testi

Bu WAV dosyaları test için Piper tr_TR-fahrettin-medium sesinden üretildi.
Kaynak model [sherpa-onnx TTS](https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-tr_TR-fahrettin-medium.tar.bz2) paketindedir.
Model kartında NabuCasa voice-datasets eğitim verisi CC0 olarak belirtilmiştir.
Kayıtlar mono 22.050 Hz PCM16 biçimindedir.

| Dosya | Okutulan cümle |
|---|---|
| math.wav | Hesapla, yedi artı beş. |
| math2.wav | Hesapla, on iki çarpı üç. |
| note2.wav | Not al. Bugün hava çok güzel. |
| read.wav | Notları oku. |
| negative.wav | Hesap makinesini açma. |
| stop.wav | İptal et. |

Test, konuşma tanımaya hedef metinleri vermez. Sesi 16 kHz'e çevirip sessizliği denetler.
Sonuçları komut ve çıktılara göre kontrol eder.

`boru.wav` aynı sentetik sesin tek başına “Börü!” dediği kısa uyandırma örneğidir. Örnek, varsayılan ses şablonlarından birinin de kaynağıdır. Bu kayıttaki başarı, yeni bir konuşmacı için doğruluk ölçümü sayılmaz.
