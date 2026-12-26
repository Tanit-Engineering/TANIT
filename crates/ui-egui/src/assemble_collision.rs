//! Assemble mode collision detection state, UI status and non-blocking WAV audio warning.
//!
//! Off by default so existing Assemble mode behaviour is unchanged. When enabled, drags and
//! rotations check the candidate motion with [`tanit_engine::cmd::assemble_collision::AssembleCollider`]
//! and stop at the last collision-free pose. On a rising-edge collision (throttled by
//! [`SOUND_COOLDOWN`]), the embedded [`COLLISION_WAV`] sound plays on a background thread without
//! blocking the UI. Set `TANIT_COLLISION_WAV` to a file path to override the warning sound at
//! runtime, or replace `assets/sounds/collision.wav` and rebuild.

#[cfg(test)]
use std::sync::atomic::AtomicU64;
#[cfg(all(not(test), not(target_arch = "wasm32")))]
use std::sync::atomic::{AtomicBool, Ordering};

use tanit_engine::cmd::assemble_collision::ContactShape;
use web_time::{Duration, Instant};

/// Embedded warning WAV played when movement or rotation is blocked by collision.
/// Replace `assets/sounds/collision.wav` to change the built-in sound.
pub const COLLISION_WAV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/package-inputs/assets/sounds/collision.wav"));

/// Minimum interval between consecutive warning sounds so continuous dragging never spams audio.
pub const SOUND_COOLDOWN: Duration = Duration::from_millis(350);

/// Guard ensuring at most one background playback thread runs at a time.
#[cfg(all(not(test), not(target_arch = "wasm32")))]
static PLAYING: AtomicBool = AtomicBool::new(false);

/// Count of warning sound triggers (used by tests to verify throttling without audio hardware).
#[cfg(test)]
static SOUND_TRIGGERS: AtomicU64 = AtomicU64::new(0);

/// Current collision indicator shown in the Assemble Mode floating window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Clear,
    Blocked(String),
}

/// Session state for Assemble mode collision detection (stored on [`crate::viewport::Viewport`]).
#[derive(Clone, Debug, Default)]
pub struct State {
    /// Whether collision detection is enabled in Assemble mode. OFF by default.
    pub enabled: bool,
    /// Status from the last drag/rotation frame.
    pub status: Status,
    /// World-space contact geometry (point / line / plane) sustained until collision clears.
    pub contact: Option<ContactShape>,
    /// Rising-edge latch so holding a component against a wall does not retrigger audio every frame.
    was_blocked: bool,
    /// Timestamp of the last warning sound playback attempt.
    last_played: Option<Instant>,
}

impl State {
    /// Record a clear frame (no collision blocking the move).
    pub fn mark_clear(&mut self) {
        self.status = Status::Clear;
        self.contact = None;
        self.was_blocked = false;
    }

    /// Record a blocked frame, highlight the contact shape (point / line / plane), and play the
    /// warning sound on a rising edge past cooldown.
    pub fn mark_blocked(&mut self, body: String, contact: Option<ContactShape>) {
        let should_play = !self.was_blocked && self.last_played.is_none_or(|t| t.elapsed() >= SOUND_COOLDOWN);
        self.status = Status::Blocked(body);
        self.contact = contact;
        self.was_blocked = true;
        if should_play {
            self.last_played = Some(Instant::now());
            play_warning();
        }
    }

    /// Reset transient status when collision detection is disabled or Assemble mode exits.
    pub fn reset(&mut self) {
        self.status = Status::Idle;
        self.contact = None;
        self.was_blocked = false;
    }

    /// On mouse release, reset the rising-edge audio latch while keeping the contact highlight
    /// sustained if the component stopped in collision.
    pub fn on_drag_end(&mut self) {
        self.was_blocked = false;
        if !matches!(self.status, Status::Blocked(_)) {
            self.status = Status::Idle;
            self.contact = None;
        }
    }
}

/// Play the collision warning sound asynchronously without blocking the UI thread.
pub fn play_warning() {
    #[cfg(test)]
    {
        SOUND_TRIGGERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    #[cfg(all(not(test), not(target_arch = "wasm32")))]
    {
        if PLAYING.compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed).is_err() {
            return;
        }
        let spawned = std::thread::Builder::new().name("tanit-collision-audio".into()).spawn(|| {
            play_blocking();
            PLAYING.store(false, Ordering::Release);
        });
        if spawned.is_err() {
            PLAYING.store(false, Ordering::Release);
        }
    }
}

#[cfg(all(not(test), not(target_arch = "wasm32")))]
fn resolve_wav_path() -> Option<std::path::PathBuf> {
    if let Ok(override_path) = std::env::var("TANIT_COLLISION_WAV") {
        let p = std::path::PathBuf::from(override_path);
        if p.is_file() {
            return Some(p);
        }
    }
    let path = std::env::temp_dir().join("tanit-collision.wav");
    if !path.is_file() || std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) != COLLISION_WAV.len() as u64 {
        std::fs::write(&path, COLLISION_WAV).ok()?;
    }
    Some(path)
}

#[cfg(all(not(test), not(target_arch = "wasm32")))]
fn play_blocking() {
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    {
        let Some(path) = resolve_wav_path() else { return };
        use std::process::{Command, Stdio};

        #[cfg(target_os = "linux")]
        {
            for player in ["pw-play", "paplay", "aplay"] {
                let status = Command::new(player).arg(&path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                if status.is_ok_and(|s| s.success()) {
                    return;
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("afplay").arg(&path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }

        #[cfg(target_os = "windows")]
        {
            let escaped = path.to_string_lossy().replace('\'', "''");
            let script = format!("(New-Object System.Media.SoundPlayer '{escaped}').PlaySync()");
            let _ = Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

#[cfg(test)]
pub(crate) fn sound_trigger_count() -> u64 {
    SOUND_TRIGGERS.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_is_valid_wav_header() {
        assert!(COLLISION_WAV.len() > 44);
        assert_eq!(&COLLISION_WAV[0..4], b"RIFF");
        assert_eq!(&COLLISION_WAV[8..12], b"WAVE");
    }

    #[test]
    fn default_is_disabled_and_idle() {
        let state = State::default();
        assert!(!state.enabled);
        assert_eq!(state.status, Status::Idle);
    }

    #[test]
    fn warning_triggers_on_rising_edge_without_spam() {
        let before = sound_trigger_count();
        let mut state = State { enabled: true, ..Default::default() };
        state.mark_blocked("Base".into(), None);
        state.mark_blocked("Base".into(), None);
        state.mark_blocked("Base".into(), None);
        assert_eq!(sound_trigger_count(), before + 1, "holding against a collision must not spam audio");
        // Clearing resets the edge latch, but cooldown still protects against rapid jitter.
        state.mark_clear();
        state.mark_blocked("Base".into(), None);
        assert_eq!(sound_trigger_count(), before + 1, "cooldown prevents rapid re-trigger spam");
    }
}
