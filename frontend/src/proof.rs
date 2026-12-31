// Video proof pipeline: MediaPipe runs in the browser bridge (web/proof.ts),
// the verdict and rep count are computed here in Rust.
use serde::{Deserialize, Serialize};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::bridge;
use crate::reps::{analyze_angles, ELBOW_DOWN, ELBOW_UP, KNEE_DOWN, KNEE_UP};
use opu_core::{AiMode, Proof, MIN_AI_REPS};

pub const PROOF_ENGINE: &str = "mediapipe-pose-lite";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAnalysis {
    #[serde(default)]
    hash: String,
    #[serde(default)]
    fingerprint: String,
    #[serde(default)]
    duration_ms: i64,
    #[serde(default)]
    pose_frames: i64,
    #[serde(default)]
    sampled_frames: i64,
    #[serde(default)]
    motion: f64,
    #[serde(default)]
    frames: i64,
    #[serde(default)]
    angles: Vec<f64>,
    #[serde(default)]
    fail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProofAnalysis {
    pub ok: bool,
    pub reason: Option<String>,
    pub message: String,
    pub reps: i64,
    pub pose_frames: i64,
    pub sampled_frames: i64,
    pub duration_ms: i64,
    pub motion: f64,
    pub hash: String,
    pub fingerprint: String,
    pub engine: String,
}

impl ProofAnalysis {
    fn fail(reason: &str, message: &str, hash: &str) -> Self {
        ProofAnalysis {
            ok: false,
            reason: Some(reason.into()),
            message: message.into(),
            reps: 0,
            pose_frames: 0,
            sampled_frames: 0,
            duration_ms: 0,
            motion: 0.0,
            hash: hash.into(),
            fingerprint: String::new(),
            engine: PROOF_ENGINE.into(),
        }
    }

    pub fn to_proof(&self) -> Proof {
        Proof {
            hash: self.hash.clone(),
            fingerprint: self.fingerprint.clone(),
            ai_reps: self.reps,
            duration_ms: self.duration_ms,
            engine: self.engine.clone(),
            at: bridge::now_iso(),
            ai_verified: true,
        }
    }
}

pub fn reps_word(n: i64) -> &'static str {
    if n == 1 {
        "Wiederholung"
    } else {
        "Wiederholungen"
    }
}

/// Analyzes a recorded/picked video blob. `known_duration_ms` > 0 is used when the container has no duration.
pub async fn analyze_blob(
    blob: &web_sys::Blob,
    mode: AiMode,
    known_duration_ms: f64,
    on_progress: impl Fn(f64) + 'static,
) -> ProofAnalysis {
    let progress_cb = Closure::<dyn FnMut(f64)>::new(move |p: f64| on_progress(p));
    let promise = bridge::analyze_video(blob, match mode {
        AiMode::Knee => "knee",
        AiMode::Elbow => "elbow",
    }, known_duration_ms, &progress_cb);
    let value = match bridge::wait(promise).await {
        Ok(v) => v,
        Err(_) => return ProofAnalysis::fail("unreadable", "Das Video konnte nicht ausgewertet werden. Bitte versuche es noch einmal.", ""),
    };
    let json = value.as_string().unwrap_or_default();
    let raw: RawAnalysis = match serde_json::from_str(&json) {
        Ok(r) => r,
        Err(_) => return ProofAnalysis::fail("unreadable", "Das Video konnte nicht ausgewertet werden. Bitte versuche es noch einmal.", ""),
    };
    decide(raw, mode)
}

fn decide(raw: RawAnalysis, mode: AiMode) -> ProofAnalysis {
    let hash = raw.hash.as_str();
    let mut base = ProofAnalysis {
        ok: false,
        reason: None,
        message: String::new(),
        reps: 0,
        pose_frames: raw.pose_frames,
        sampled_frames: raw.sampled_frames,
        duration_ms: raw.duration_ms,
        motion: raw.motion,
        hash: raw.hash.clone(),
        fingerprint: raw.fingerprint.clone(),
        engine: PROOF_ENGINE.into(),
    };
    if let Some(fail) = raw.fail.as_deref() {
        let (reason, message) = match fail {
            "too_short" => ("too_short", "Das Video ist zu kurz. Nimm 4 bis 15 Sekunden auf."),
            "too_long" => ("too_long", "Das Video ist zu lang. Nimm 4 bis 15 Sekunden auf."),
            "model_error" => ("model_error", "Das KI-Modell konnte nicht geladen werden. Bitte versuche es noch einmal."),
            "timeout" => ("unreadable", "Das Video dauert zu lange für die Prüfung. Bitte nimm es noch einmal auf."),
            "static" => ("static", "Im Video ist keine Bewegung zu erkennen. Bitte film dich beim Trainieren."),
            "no_person" => ("no_person", "Die KI hat keine Person erkannt. Film deinen Körper von der Seite oder schräg von vorn."),
            _ => ("unreadable", "Das Video konnte nicht ausgewertet werden. Bitte nimm es noch einmal auf."),
        };
        base.reason = Some(reason.into());
        base.message = message.into();
        return base;
    }
    if raw.frames < 3 {
        base.reason = Some("unreadable".into());
        base.message = "Das Video konnte nicht ausgewertet werden. Bitte nimm es noch einmal auf.".into();
        return base;
    }
    let (down, up) = match mode {
        AiMode::Knee => (KNEE_DOWN, KNEE_UP),
        AiMode::Elbow => (ELBOW_DOWN, ELBOW_UP),
    };
    let analysis = analyze_angles(&raw.angles, down, up);
    base.reps = analysis.reps;
    if raw.pose_frames == 0 {
        base.reason = Some("no_person".into());
        base.message = "Die KI hat keine Person erkannt. Film deinen Körper von der Seite oder schräg von vorn.".into();
        return base;
    }
    if analysis.reps < MIN_AI_REPS {
        base.reason = Some("too_few_reps".into());
        base.message = format!(
            "Die KI hat nur {} {} erkannt. Nötig sind mindestens {}.",
            analysis.reps,
            reps_word(analysis.reps),
            MIN_AI_REPS
        );
        return base;
    }
    base.ok = true;
    base.message = format!(
        "KI-Prüfung bestanden: {} {} erkannt.",
        analysis.reps,
        reps_word(analysis.reps)
    );
    let _ = hash;
    base
}

/// Extracts a File/Blob from an `<input type="file">` change event.
pub fn file_from_input(input_id: &str) -> Option<web_sys::Blob> {
    let doc = web_sys::window()?.document()?;
    let el = doc.get_element_by_id(input_id)?;
    let input: web_sys::HtmlInputElement = el.dyn_into().ok()?;
    let files = input.files()?;
    if files.length() == 0 {
        return None;
    }
    let file = files.get(0)?;
    let size = file.size();
    // Reset the input so picking the same file again fires a change event.
    input.set_value("");
    Some(file.into())
}
