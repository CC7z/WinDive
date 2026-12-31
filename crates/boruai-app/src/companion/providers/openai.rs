//! OpenAI + OpenAI-compatible BYOK provider card.
//!
//! The OpenAI-compatible gateway covers Groq, Cerebras, Fireworks, OpenRouter,
//! DeepInfra, OpenCode Go, AI/ML API and local servers through the preset chips.

use super::super::*;
use super::ByokUi;

/// 1-click base URLs for the OpenAI-compatible BYOK provider. An empty URL means api.openai.com.
pub(crate) const PRESETS: &[(&str, &str)] = &[
    ("OpenAI", ""),
    ("Groq (Fast)", "https://api.groq.com/openai/v1"),
    ("Cerebras (Fast)", "https://api.cerebras.ai/v1"),
    ("Fireworks", "https://api.fireworks.ai/inference/v1"),
    ("NVIDIA NIM", "https://integrate.api.nvidia.com/v1"),
    ("xAI Grok", "https://api.x.ai/v1"),
    ("OpenRouter", "https://openrouter.ai/api/v1"),
    ("DeepInfra", "https://api.deepinfra.com/v1/openai"),
    ("OpenCode Go", "https://opencode.ai/inference/go/openai/v1"),
    ("AI/ML API", "https://api.aimlapi.com/v1"),
    ("MartLLM", "https://api.martllm.com/v1"),
    ("Ollama (Local)", "http://127.0.0.1:11434/v1"),
    ("LM Studio (Local)", "http://127.0.0.1:1234/v1"),
];

fn key_edit(s: &CompanionState) -> &TextEdit {
    &s.openai_key_edit
}

fn key_edit_mut(s: &mut CompanionState) -> &mut TextEdit {
    &mut s.openai_key_edit
}

fn url_edit(s: &CompanionState) -> &TextEdit {
    &s.openai_url_edit
}

fn url_edit_mut(s: &mut CompanionState) -> &mut TextEdit {
    &mut s.openai_url_edit
}

fn extras(s: &CompanionState, k: &Kit) -> El {
    col().w_full().gap(10.)
        .child(super::presets_row(&UI, s))
        .child(toggle_row(
            "BörüAI Router",
            "Route prompts, history and allowed images across configured BORU_* providers. Overrides the key, endpoint and model above. Test uses one request.",
            s.cfg_snapshot.api().boru_router,
            "sw-boru-router",
            |s: &mut CompanionState| {
                let api = s.cfg_snapshot.api_mut();
                api.boru_router = !api.boru_router;
                s.byok_test_status = None;
                s.commit_config(true);
            }, k,
        ))
}

pub(super) const UI: ByokUi = ByokUi {
    key_label: "OpenAI access key",
    key_placeholder: "sk-...",
    key_edit,
    key_edit_mut,
    endpoint_label: "Custom endpoint (optional)",
    url_placeholder: "https://api.openai.com/v1",
    url_edit: Some(url_edit),
    url_edit_mut: Some(url_edit_mut),
    url_note: None,
    presets: PRESETS,
    extras,
};
