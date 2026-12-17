//! User-configurable settings loaded from `mods/viper_chicken_coop.toml` and synced with
//! both the in-game Mod Menu and the VIper Launcher HTML UI (`viper_chicken_coop.ui.html`).

pub const SETTING_EGG_SPEED: &str = "egg_speed";
pub const SETTING_PROTECT_FLOCK: &str = "protect_flock";
pub const SETTING_SANDBOX_MODE: &str = "sandbox_mode";
pub const SETTING_STARTER_FLOCK: &str = "starter_flock";
pub const SETTING_COOP_RADIUS: &str = "coop_radius";
pub const SETTING_HUD_TOASTS: &str = "hud_toasts";
pub const SETTING_BIRD_CHATTER: &str = "bird_chatter";
pub const SETTING_SPAWN_PROPS: &str = "spawn_props";

pub const MIN_EGG_SPEED: f32 = 0.25;
pub const MAX_EGG_SPEED: f32 = 10.0;
pub const DEFAULT_EGG_SPEED: f32 = 1.0;

pub const MIN_COOP_RADIUS: f32 = 6.0;
pub const MAX_COOP_RADIUS: f32 = 30.0;
pub const DEFAULT_COOP_RADIUS: f32 = 14.0;

#[derive(Clone, Debug, PartialEq)]
pub struct CoopConfig {
    /// Multiplier for egg-laying & incubation speed (`0.25..=10.0`).
    pub egg_speed: f32,
    /// Make all coop birds invincible & non-ragdolling so traffic or stray shots can't hurt them.
    pub protect_flock: bool,
    /// Make poultry shop & feed/water free for cozy sandbox play or quick testing.
    pub sandbox_mode: bool,
    /// Automatically stock a cozy starter flock (2 Leghorn Hens, 1 Cubalaya Hen, 1 Leghorn Rooster)
    /// when placing a brand-new coop with 0 birds.
    pub starter_flock: bool,
    /// Soft yard tether radius in meters (`6.0..=30.0`).
    pub coop_radius: f32,
    /// Show brief on-screen toast notifications for coop actions and hatches.
    pub hud_toasts: bool,
    /// Show adorable speech bubbles above chickens when fed, laying eggs, or greeted.
    pub bird_chatter: bool,
    /// Spawn decorative hay-bale props around the coop when loaded in world memory.
    pub spawn_props: bool,
}

impl Default for CoopConfig {
    fn default() -> Self {
        Self {
            egg_speed: DEFAULT_EGG_SPEED,
            protect_flock: true,
            sandbox_mode: false,
            starter_flock: true,
            coop_radius: DEFAULT_COOP_RADIUS,
            hud_toasts: true,
            bird_chatter: true,
            spawn_props: true,
        }
    }
}

impl CoopConfig {
    pub fn apply_lookup<'a>(&mut self, mut get: impl FnMut(&str) -> Option<&'a str>) {
        if let Some(v) = get(SETTING_EGG_SPEED).and_then(parse_f32) {
            self.egg_speed = clamp_egg_speed(v);
        }
        if let Some(v) = get(SETTING_PROTECT_FLOCK).and_then(parse_bool) {
            self.protect_flock = v;
        }
        if let Some(v) = get(SETTING_SANDBOX_MODE).and_then(parse_bool) {
            self.sandbox_mode = v;
        }
        if let Some(v) = get(SETTING_STARTER_FLOCK).and_then(parse_bool) {
            self.starter_flock = v;
        }
        if let Some(v) = get(SETTING_COOP_RADIUS).and_then(parse_f32) {
            self.coop_radius = clamp_coop_radius(v);
        }
        if let Some(v) = get(SETTING_HUD_TOASTS).and_then(parse_bool) {
            self.hud_toasts = v;
        }
        if let Some(v) = get(SETTING_BIRD_CHATTER).and_then(parse_bool) {
            self.bird_chatter = v;
        }
        if let Some(v) = get(SETTING_SPAWN_PROPS).and_then(parse_bool) {
            self.spawn_props = v;
        }
    }

    /// Parses a `[mod]` TOML snippet directly (handy for unit tests and raw config checks).
    #[allow(dead_code)]
    pub fn apply_toml(&mut self, toml: &str) {
        let mut in_mod = false;
        for raw_line in toml.lines() {
            let line = strip_toml_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                let sec = line[1..line.len() - 1].trim();
                in_mod = sec.eq_ignore_ascii_case("mod");
                continue;
            }
            if !in_mod {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = unquote(v.trim());
            match key {
                SETTING_EGG_SPEED => {
                    if let Some(n) = parse_f32(val) {
                        self.egg_speed = clamp_egg_speed(n);
                    }
                }
                SETTING_PROTECT_FLOCK => {
                    if let Some(b) = parse_bool(val) {
                        self.protect_flock = b;
                    }
                }
                SETTING_SANDBOX_MODE => {
                    if let Some(b) = parse_bool(val) {
                        self.sandbox_mode = b;
                    }
                }
                SETTING_STARTER_FLOCK => {
                    if let Some(b) = parse_bool(val) {
                        self.starter_flock = b;
                    }
                }
                SETTING_COOP_RADIUS => {
                    if let Some(n) = parse_f32(val) {
                        self.coop_radius = clamp_coop_radius(n);
                    }
                }
                SETTING_HUD_TOASTS => {
                    if let Some(b) = parse_bool(val) {
                        self.hud_toasts = b;
                    }
                }
                SETTING_BIRD_CHATTER => {
                    if let Some(b) = parse_bool(val) {
                        self.bird_chatter = b;
                    }
                }
                SETTING_SPAWN_PROPS => {
                    if let Some(b) = parse_bool(val) {
                        self.spawn_props = b;
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn clamp_egg_speed(v: f32) -> f32 {
    if !v.is_finite() {
        DEFAULT_EGG_SPEED
    } else {
        v.clamp(MIN_EGG_SPEED, MAX_EGG_SPEED)
    }
}

pub fn clamp_coop_radius(v: f32) -> f32 {
    if !v.is_finite() {
        DEFAULT_COOP_RADIUS
    } else {
        v.clamp(MIN_COOP_RADIUS, MAX_COOP_RADIUS)
    }
}

pub fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "on" | "yes" => Some(true),
        "false" | "0" | "off" | "no" => Some(false),
        _ => None,
    }
}

pub fn parse_f32(s: &str) -> Option<f32> {
    s.trim().parse::<f32>().ok().filter(|v| v.is_finite())
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn unquote(s: &str) -> &str {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_parses_mod_section_and_clamps_bounds() {
        let toml = r#"
[keys]
menu = "F8"
coop_care = "E"

[mod]
egg_speed = 3.5 # speedy farm
protect_flock = false
sandbox_mode = true
starter_flock = false
coop_radius = 999.0
hud_toasts = false
bird_chatter = false
spawn_props = false
"#;
        let mut cfg = CoopConfig::default();
        cfg.apply_toml(toml);
        assert!((cfg.egg_speed - 3.5).abs() < 1e-6);
        assert!(!cfg.protect_flock);
        assert!(cfg.sandbox_mode);
        assert!(!cfg.starter_flock);
        assert!((cfg.coop_radius - MAX_COOP_RADIUS).abs() < 1e-6);
        assert!(!cfg.hud_toasts);
        assert!(!cfg.bird_chatter);
        assert!(!cfg.spawn_props);
    }

    #[test]
    fn config_ignores_invalid_values_and_other_sections() {
        let toml = r#"
[other]
egg_speed = 9.0
protect_flock = false

[mod]
egg_speed = nan
coop_radius = 1.0
protect_flock = "maybe"
"#;
        let mut cfg = CoopConfig::default();
        cfg.apply_toml(toml);
        assert!((cfg.egg_speed - DEFAULT_EGG_SPEED).abs() < 1e-6);
        assert!((cfg.coop_radius - MIN_COOP_RADIUS).abs() < 1e-6);
        assert!(cfg.protect_flock);
    }
}
