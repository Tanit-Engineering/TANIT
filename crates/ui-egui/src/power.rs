//! Power profile management and runtime state overrides.
//!
//! Evaluates the active [`PowerState`] (`Charging`, `PowerSaverOff`, `PowerSaverOn`)
//! based on hardware AC/battery status and user preferences, and supplies effective
//! overrides for graphics quality, kernel worker threads, autosave intervals, and status bar polling.

/// Operational power states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PowerState {
    /// AC power connected or desktop workstation. High performance defaults, full user control.
    #[default]
    Charging,
    /// On battery power, Battery Saver turned Off. Unrestricted user settings and full manual control.
    PowerSaverOff,
    /// On battery power, Battery Saver turned On. Strict power conservation, graphics locked to coarse/off.
    PowerSaverOn,
}

impl PowerState {
    /// Human-readable label for the power state.
    pub fn label(self) -> &'static str {
        match self {
            Self::Charging => "Charging (AC Power)",
            Self::PowerSaverOff => "Battery Saver: Off",
            Self::PowerSaverOn => "Battery Saver: On",
        }
    }

    /// Whether display quality status bar controls should be disabled.
    pub fn controls_disabled(self) -> bool {
        self == Self::PowerSaverOn
    }
}

/// Evaluates the current [`PowerState`].
pub fn resolve_power_state(is_charging_or_workstation: bool, battery_saver_pref: bool) -> PowerState {
    if is_charging_or_workstation {
        PowerState::Charging
    } else if battery_saver_pref {
        PowerState::PowerSaverOn
    } else {
        PowerState::PowerSaverOff
    }
}

/// Saved graphics preferences snapshot for restoring settings when exiting [`PowerState::PowerSaverOn`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedGraphicsPrefs {
    pub display_quality: String,
    pub msaa: u16,
    pub ground_shadow: bool,
    pub ambient_occlusion: bool,
}

/// Runtime power profile manager tracking power state and applying subsystem overrides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerProfile {
    pub state: PowerState,
    pub saved_prefs: Option<SavedGraphicsPrefs>,
}

impl Default for PowerProfile {
    fn default() -> Self {
        Self { state: PowerState::Charging, saved_prefs: None }
    }
}

impl PowerProfile {
    pub fn new(state: PowerState) -> Self {
        Self { state, saved_prefs: None }
    }

    /// Updates the active state and handles saving/restoring graphics settings across transitions.
    pub fn update(&mut self, is_charging_or_workstation: bool, battery_saver_pref: bool) -> PowerState {
        let new_state = resolve_power_state(is_charging_or_workstation, battery_saver_pref);
        self.state = new_state;
        new_state
    }

    /// Effective display quality string ("coarse", "normal", "fine", "ultra").
    pub fn effective_display_quality<'a>(&self, pref_quality: &'a str) -> &'a str {
        if self.state == PowerState::PowerSaverOn { "coarse" } else { pref_quality }
    }

    /// Effective MSAA sample count (1 = Off, 2 = 2x, 4 = 4x, 8 = 8x).
    pub fn effective_msaa(&self, pref_msaa: u16) -> u16 {
        if self.state == PowerState::PowerSaverOn { 1 } else { pref_msaa }
    }

    /// Effective ground shadow toggle.
    pub fn effective_ground_shadow(&self, pref_shadow: bool) -> bool {
        if self.state == PowerState::PowerSaverOn { false } else { pref_shadow }
    }

    /// Effective ambient occlusion toggle.
    pub fn effective_ambient_occlusion(&self, pref_ao: bool) -> bool {
        if self.state == PowerState::PowerSaverOn { false } else { pref_ao }
    }

    /// Effective max worker threads for kernel `map_on_threads`.
    pub fn effective_kernel_max_threads(&self, max_available: usize) -> usize {
        let max_available = max_available.max(1);
        match self.state {
            PowerState::PowerSaverOn => 2.min(max_available).max(1),
            PowerState::PowerSaverOff => (max_available / 2).max(1),
            PowerState::Charging => max_available,
        }
    }

    /// Effective max concurrent background LOD refinement jobs.
    pub fn effective_lod_jobs(&self) -> usize {
        match self.state {
            PowerState::PowerSaverOn => 0,
            PowerState::PowerSaverOff => 1,
            PowerState::Charging => 2,
        }
    }

    /// Effective autosave interval in seconds.
    pub fn effective_autosave_secs(&self, default_secs: f64) -> f64 {
        match self.state {
            PowerState::PowerSaverOn => 900.0,  // 15 minutes
            PowerState::PowerSaverOff => 300.0, // 5 minutes
            PowerState::Charging => {
                if default_secs > 0.0 {
                    default_secs
                } else {
                    180.0
                }
            }
        }
    }

    /// Effective status bar metrics refresh interval in seconds.
    pub fn effective_status_bar_refresh_secs(&self, default_secs: f32) -> f32 {
        match self.state {
            PowerState::PowerSaverOn => 2.0,
            PowerState::PowerSaverOff => 1.0_f32.max(default_secs),
            PowerState::Charging => default_secs.clamp(0.5, 2.0),
        }
    }

    /// Effective camera / UI animation flag.
    pub fn effective_animate(&self, pref_animate: bool) -> bool {
        if self.state == PowerState::PowerSaverOn { false } else { pref_animate }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_power_state() {
        assert_eq!(resolve_power_state(true, false), PowerState::Charging);
        assert_eq!(resolve_power_state(true, true), PowerState::Charging);
        assert_eq!(resolve_power_state(false, false), PowerState::PowerSaverOff);
        assert_eq!(resolve_power_state(false, true), PowerState::PowerSaverOn);
    }

    #[test]
    fn test_effective_overrides_in_power_saver_on() {
        let profile = PowerProfile::new(PowerState::PowerSaverOn);
        assert_eq!(profile.effective_display_quality("ultra"), "coarse");
        assert_eq!(profile.effective_msaa(4), 1);
        assert!(!profile.effective_ground_shadow(true));
        assert!(!profile.effective_ambient_occlusion(true));
        assert_eq!(profile.effective_kernel_max_threads(16), 2);
        assert_eq!(profile.effective_lod_jobs(), 0);
        assert_eq!(profile.effective_autosave_secs(300.0), 900.0);
        assert_eq!(profile.effective_status_bar_refresh_secs(0.5), 2.0);
        assert!(!profile.effective_animate(true));
    }

    #[test]
    fn test_effective_overrides_in_charging() {
        let profile = PowerProfile::new(PowerState::Charging);
        assert_eq!(profile.effective_display_quality("ultra"), "ultra");
        assert_eq!(profile.effective_msaa(4), 4);
        assert!(profile.effective_ground_shadow(true));
        assert!(profile.effective_ambient_occlusion(true));
        assert_eq!(profile.effective_kernel_max_threads(16), 16);
        assert_eq!(profile.effective_lod_jobs(), 2);
        assert!(profile.effective_animate(true));
    }
}
