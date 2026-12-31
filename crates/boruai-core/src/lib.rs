pub mod app_command;
pub mod app_notes;
pub mod config;
pub mod indonesian;
pub mod memory;
pub mod network;
pub mod paths;
pub mod arabic;
pub mod french;
pub mod romanian;
pub mod russian;
pub mod steer;
pub mod trace;
pub mod turkish;

pub use app_command::AppCommand;
pub use app_notes::{sanitize_note_line, AppNoteEntry, AppNotesStore};
pub use config::{
    default_excluded_apps, find_moonshine_medium, is_excluded_app, moonshine_medium_installed,
    AppConfig, ByokConfig, Dive4ExperimentsConfig, HotkeyConfig, NotchMode, ProviderKind,
    ReasoningEffort, SpeechModel, VoiceConfig, VoiceFeedbackMode,
};
pub use memory::{MemoryHit, MemoryStore, RecentVisit};
pub use network::{
    detect_quota_or_rate_limit, diagnose_provider_error, diagnose_slow_turn, FailureDiagnosis,
    NetworkMonitor, NetworkSnapshot, NetworkStatus,
};
pub use steer::{ControlPriority, SteerEvent, SteerSignal, SteerSource, SteeringHub};
pub use trace::{
    fnv1a_64, AttemptOutcome, AttemptSpan, CorrelationIds, ImageSourceKind, ImageTelemetry,
    LatencyStats, RunMetrics, RunTrace, TraceEvent, TraceEventKind, TraceStore, VerificationState,
    TRACE_SCHEMA_VERSION,
};

pub use uuid::Uuid;

/// Match the branded window and portable executable without stripping Turkish vowels.
pub fn is_boru_name(name: &str) -> bool {
    matches!(name.trim().to_lowercase().as_str(), "börüai" | "boruai" | "börüai.exe" | "boruai.exe" | "börü" | "boru" | "börü.exe" | "boru.exe")
}

#[test]
fn branded_names_do_not_match_unrelated_windows() {
    for name in ["BörüAI.exe", "BörüAI", "Börü", " BÖRÜ ", "Boru.exe", "BÖRÜ.EXE"] {
        assert!(is_boru_name(name));
    }
    assert!(!is_boru_name("Börü docs - Browser"));
    assert!(!is_boru_name("br"));
}

/// The English phrase the local matchers know for a Russian, Arabic, Indonesian, Romanian or French one.
pub fn to_english(raw: &str) -> Option<String> {
    russian::interpret(raw)
        .or_else(|| arabic::interpret(raw))
        .or_else(|| indonesian::command(raw).map(Into::into))
        .or_else(|| romanian::interpret(raw))
        .or_else(|| french::interpret(raw))
}

#[cfg(target_os = "linux")]
pub mod linux;
