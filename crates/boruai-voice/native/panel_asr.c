// Persistent local Whisper worker. Binary pipe protocol, little-endian length
// followed by float32 samples (in) or UTF-8 bytes (out). No microphone access.
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#endif
#include "sherpa-onnx/c-api/c-api.h"

static int send_text(const char *text) {
    size_t n = strlen(text);
    if (n > 65536) return 0;
    uint32_t len = (uint32_t)n;
    return fwrite(&len, sizeof(len), 1, stdout) == 1 &&
           fwrite(text, 1, len, stdout) == len && fflush(stdout) == 0;
}

// Match the 16 kHz signed mono format accepted by the existing cancellable player.
static int speak(void) {
    SherpaOnnxOfflineTtsConfig cfg = {0};
    cfg.model.vits.model = "tr_TR-fahrettin-medium.onnx";
    cfg.model.vits.tokens = "tokens.txt";
    cfg.model.vits.data_dir = "espeak-ng-data";
    cfg.model.num_threads = 3;
    cfg.model.provider = "cpu";
    cfg.max_num_sentences = 1;
    const SherpaOnnxOfflineTts *tts = SherpaOnnxCreateOfflineTts(&cfg);
    if (!tts) return 5;
    char line[4096];
    while (fgets(line, sizeof(line), stdin)) {
        const SherpaOnnxGeneratedAudio *a = SherpaOnnxOfflineTtsGenerate(tts, line, 0, 1.02f);
        if (!a || a->sample_rate <= 0 || a->n < 2) return 6;
        double step = a->sample_rate / 16000.0;
        for (double p = 0; p < a->n-1; p += step) {
            int i = (int)p;
            double v = a->samples[i] + (p-i)*(a->samples[i+1]-a->samples[i]);
            int16_t sample = (int16_t)(32767*(v>1 ? 1 : v< -1 ? -1 : v));
            if (fwrite(&sample, sizeof(sample), 1, stdout) != 1) return 7;
        }
        fflush(stdout);
        SherpaOnnxDestroyOfflineTtsGeneratedAudio(a);
    }
    SherpaOnnxDestroyOfflineTts(tts);
    return 0;
}

int main(int argc, char **argv) {
#ifdef _WIN32
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
#endif
    if (argc == 2 && strcmp(argv[1], "--speak") == 0) return speak();
    SherpaOnnxOfflineRecognizerConfig cfg = {0};
    cfg.feat_config.sample_rate = 16000;
    cfg.feat_config.feature_dim = 80;
    cfg.model_config.whisper.encoder = "small-encoder.int8.onnx";
    cfg.model_config.whisper.decoder = "small-decoder.int8.onnx";
    cfg.model_config.whisper.language = "tr";
    cfg.model_config.whisper.task = "transcribe";
    cfg.model_config.tokens = "small-tokens.txt";
    cfg.model_config.num_threads = argc == 2 ? atoi(argv[1]) : 4;
    cfg.model_config.provider = "cpu";
    cfg.decoding_method = "greedy_search";
    const SherpaOnnxOfflineRecognizer *engine = SherpaOnnxCreateOfflineRecognizer(&cfg);
    if (!engine || !send_text("tr")) return 1;
    static float pcm[30 * 16000];
    uint32_t len;
    while (fread(&len, sizeof(len), 1, stdin) == 1) {
        if (!len || len > sizeof(pcm)/sizeof(float) || fread(pcm, sizeof(float), len, stdin) != len) return 2;
        const SherpaOnnxOfflineStream *stream = SherpaOnnxCreateOfflineStream(engine);
        if (!stream) return 3;
        SherpaOnnxAcceptWaveformOffline(stream, 16000, pcm, (int32_t)len);
        SherpaOnnxDecodeOfflineStream(engine, stream);
        const SherpaOnnxOfflineRecognizerResult *result = SherpaOnnxGetOfflineStreamResult(stream);
        if (!result || !result->text || !send_text(result->text)) return 4;
        SherpaOnnxDestroyOfflineRecognizerResult(result);
        SherpaOnnxDestroyOfflineStream(stream);
    }
    SherpaOnnxDestroyOfflineRecognizer(engine);
    return 0;
}
