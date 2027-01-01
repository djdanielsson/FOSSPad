//! Theme presets, colour math, and resolution of persisted [`ThemeSettings`] into concrete
//! colours.  The formulas mirror the original web UI so saved workspaces look identical.

use fosspad_lib::ThemeSettings;
use rune::Color;
use rune_kit::{Kit, PaletteSeed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub bg_primary: &'static str,
    pub bg_secondary: &'static str,
    pub bg_tertiary: &'static str,
    pub text_primary: &'static str,
    pub text_secondary: &'static str,
    pub accent: &'static str,
    pub dark: bool,
}

pub const PRESET_LIGHT: Preset = Preset {
    id: "light",
    label: "Light",
    bg_primary: "#f3f2f1",
    bg_secondary: "#ffffff",
    bg_tertiary: "#e8e6e3",
    text_primary: "#1a1a1a",
    text_secondary: "#605e5c",
    accent: "#7B68EE",
    dark: false,
};

pub const PRESET_DARK: Preset = Preset {
    id: "dark",
    label: "Dark",
    bg_primary: "#1e1e2e",
    bg_secondary: "#282840",
    bg_tertiary: "#313147",
    text_primary: "#cdd6f4",
    text_secondary: "#a6adc8",
    accent: "#cba6f7",
    dark: true,
};

pub const PRESET_SOLARIZED: Preset = Preset {
    id: "solarized",
    label: "Solarized",
    bg_primary: "#fdf6e3",
    bg_secondary: "#eee8d5",
    bg_tertiary: "#e4dcc8",
    text_primary: "#073642",
    text_secondary: "#586e75",
    accent: "#268bd2",
    dark: false,
};

pub const PRESET_NORD: Preset = Preset {
    id: "nord",
    label: "Nord",
    bg_primary: "#2e3440",
    bg_secondary: "#3b4252",
    bg_tertiary: "#434c5e",
    text_primary: "#eceff4",
    text_secondary: "#d8dee9",
    accent: "#88c0d0",
    dark: true,
};

pub const PRESETS: [Preset; 4] = [PRESET_LIGHT, PRESET_DARK, PRESET_SOLARIZED, PRESET_NORD];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorField {
    BgPrimary,
    BgSecondary,
    BgTertiary,
    TextPrimary,
    TextSecondary,
    Accent,
}

impl ColorField {
    pub const ALL: [ColorField; 6] = [
        ColorField::BgPrimary,
        ColorField::BgSecondary,
        ColorField::BgTertiary,
        ColorField::TextPrimary,
        ColorField::TextSecondary,
        ColorField::Accent,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            ColorField::BgPrimary => "Background primary",
            ColorField::BgSecondary => "Background secondary",
            ColorField::BgTertiary => "Background tertiary",
            ColorField::TextPrimary => "Text primary",
            ColorField::TextSecondary => "Text secondary",
            ColorField::Accent => "Accent",
        }
    }
}

pub fn find_preset(id: &str) -> Option<Preset> {
    PRESETS.iter().copied().find(|p| p.id == id)
}

pub fn parse_hex(hex: &str) -> Option<(u8, u8, u8)> {
    let t = hex.trim();
    let s = t.strip_prefix('#').unwrap_or(t);
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

/// Returns normalized `#rrggbb` when `raw` is a complete six-digit colour.
pub fn normalize_color_input(raw: &str) -> Option<String> {
    let t = raw.trim();
    let stripped = t.strip_prefix('#').unwrap_or(t);
    if stripped.len() != 6 || !stripped.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{stripped}"))
}

fn hex_string(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn mix_hex(a: &str, b: &str, t: f64) -> String {
    let (Some((ar, ag, ab)), Some((br, bg, bb))) = (parse_hex(a), parse_hex(b)) else {
        return a.to_string();
    };
    let mix = |x: u8, y: u8| {
        (x as f64 + (y as f64 - x as f64) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    hex_string(mix(ar, br), mix(ag, bg), mix(ab, bb))
}

pub fn darken_hex(hex: &str, amount: f64) -> String {
    let Some((r, g, b)) = parse_hex(hex) else {
        return hex.to_string();
    };
    let d = |x: u8| (x as f64 * (1.0 - amount)).round().clamp(0.0, 255.0) as u8;
    hex_string(d(r), d(g), d(b))
}

pub fn luminance(hex: &str) -> f32 {
    let Some((r, g, b)) = parse_hex(hex) else {
        return 0.5;
    };
    (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0
}

/// Convert a hex colour into a Rune color.  Invalid inputs fall back to opaque black.
pub fn color(hex: &str) -> Color {
    let Some((r, g, b)) = parse_hex(hex) else {
        return Color::BLACK;
    };
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}

/// HSL to Rune color (h in degrees, s/l in 0..=1).
pub fn hsl_color(h: f32, s: f32, l: f32) -> Color {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match hp.floor() as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    Color {
        r: (r1 + m).clamp(0.0, 1.0),
        g: (g1 + m).clamp(0.0, 1.0),
        b: (b1 + m).clamp(0.0, 1.0),
        a: 1.0,
    }
}

/// Deterministic hue for tag chips (mirrors the legacy JavaScript hash).
pub fn tag_hue(tag: &str) -> f32 {
    let mut h: u32 = 0;
    for code in tag.encode_utf16() {
        h = (h.wrapping_mul(31).wrapping_add(code as u32)) % 360;
    }
    h as f32
}

pub fn tag_chip_colors(tag: &str) -> (Color, Color, Color) {
    let h = tag_hue(tag);
    (
        hsl_color(h, 0.42, 0.93),
        hsl_color(h, 0.48, 0.26),
        hsl_color(h, 0.35, 0.78),
    )
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedTheme {
    pub dark: bool,
    pub hex: ThemeHex,
    pub bg_primary: Color,
    pub bg_secondary: Color,
    pub bg_tertiary: Color,
    pub bg_hover: Color,
    pub bg_active: Color,
    pub border: Color,
    pub border_subtle: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_light: Color,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeHex {
    pub bg_primary: String,
    pub bg_secondary: String,
    pub bg_tertiary: String,
    pub text_primary: String,
    pub text_secondary: String,
    pub accent: String,
}

impl ThemeHex {
    pub fn fields(&self) -> [&str; 6] {
        [
            &self.bg_primary,
            &self.bg_secondary,
            &self.bg_tertiary,
            &self.text_primary,
            &self.text_secondary,
            &self.accent,
        ]
    }

    pub fn field(&self, field: ColorField) -> &str {
        match field {
            ColorField::BgPrimary => &self.bg_primary,
            ColorField::BgSecondary => &self.bg_secondary,
            ColorField::BgTertiary => &self.bg_tertiary,
            ColorField::TextPrimary => &self.text_primary,
            ColorField::TextSecondary => &self.text_secondary,
            ColorField::Accent => &self.accent,
        }
    }
}

fn pick_override(value: &Option<String>, fallback: &str) -> String {
    value
        .as_deref()
        .and_then(normalize_color_input)
        .unwrap_or_else(|| fallback.to_string())
}

impl ResolvedTheme {
    pub fn from_settings(theme: &ThemeSettings) -> Self {
        let mode = theme.mode.as_deref();
        let base =
            theme
                .preset
                .as_deref()
                .and_then(find_preset)
                .unwrap_or(if mode == Some("dark") {
                    PRESET_DARK
                } else {
                    PRESET_LIGHT
                });
        let hex = ThemeHex {
            bg_primary: pick_override(&theme.bg_primary, base.bg_primary),
            bg_secondary: pick_override(&theme.bg_secondary, base.bg_secondary),
            bg_tertiary: pick_override(&theme.bg_tertiary, base.bg_tertiary),
            text_primary: pick_override(&theme.text_primary, base.text_primary),
            text_secondary: pick_override(&theme.text_secondary, base.text_secondary),
            accent: pick_override(&theme.accent, base.accent),
        };
        let dark = match mode {
            Some("dark") => true,
            Some("light") => false,
            _ => luminance(&hex.bg_primary) < 0.45,
        };
        let derived = |primary: &str, secondary: &str, accent: &str| {
            let (bg_hover, bg_active, border, border_subtle, accent_light) = if dark {
                (
                    mix_hex(primary, "#ffffff", 0.08),
                    mix_hex(primary, "#ffffff", 0.16),
                    mix_hex(primary, "#ffffff", 0.14),
                    mix_hex(primary, "#ffffff", 0.08),
                    mix_hex(accent, primary, 0.75),
                )
            } else {
                (
                    darken_hex(primary, 0.04),
                    darken_hex(primary, 0.12),
                    darken_hex(primary, 0.08),
                    darken_hex(primary, 0.04),
                    mix_hex(accent, "#ffffff", 0.88),
                )
            };
            let text_muted = mix_hex(secondary, primary, 0.5);
            let accent_hover = darken_hex(accent, 0.12);
            (
                bg_hover,
                bg_active,
                border,
                border_subtle,
                accent_light,
                text_muted,
                accent_hover,
            )
        };
        let (bg_hover, bg_active, border, border_subtle, accent_light, text_muted, accent_hover) =
            derived(&hex.bg_primary, &hex.text_primary, &hex.accent);
        Self {
            dark,
            bg_primary: color(&hex.bg_primary),
            bg_secondary: color(&hex.bg_secondary),
            bg_tertiary: color(&hex.bg_tertiary),
            bg_hover: color(&bg_hover),
            bg_active: color(&bg_active),
            border: color(&border),
            border_subtle: color(&border_subtle),
            text_primary: color(&hex.text_primary),
            text_secondary: color(&hex.text_secondary),
            text_muted: color(&text_muted),
            accent: color(&hex.accent),
            accent_hover: color(&accent_hover),
            accent_light: color(&accent_light),
            hex,
        }
    }

    pub fn kit(&self) -> Kit {
        Kit::from_palette(PaletteSeed {
            bg: self.bg_primary,
            fg: self.text_primary,
            accent: self.accent,
        })
    }
}

/// Apply a curated preset, clearing custom colour overrides.
pub fn apply_preset(theme: &mut ThemeSettings, id: &str) {
    let Some(preset) = find_preset(id) else {
        return;
    };
    theme.preset = Some(preset.id.to_string());
    theme.mode = Some(if preset.dark { "dark" } else { "light" }.to_string());
    theme.bg_primary = None;
    theme.bg_secondary = None;
    theme.bg_tertiary = None;
    theme.text_primary = None;
    theme.text_secondary = None;
    theme.accent = None;
}

/// Apply an appearance mode (System / Light / Dark), clearing custom colour overrides.
pub fn apply_mode(theme: &mut ThemeSettings, mode: &str) {
    theme.mode = Some(mode.to_string());
    match mode {
        "light" => theme.preset = Some("light".to_string()),
        "dark" => theme.preset = Some("dark".to_string()),
        _ => theme.preset = None,
    }
    theme.bg_primary = None;
    theme.bg_secondary = None;
    theme.bg_tertiary = None;
    theme.text_primary = None;
    theme.text_secondary = None;
    theme.accent = None;
}

/// Reset to the built-in defaults (empty settings resolving to the light palette).
pub fn reset_theme(theme: &mut ThemeSettings) {
    *theme = ThemeSettings::default();
}

/// Store a custom colour override while keeping the current preset as the base palette.
pub fn set_custom_field(theme: &mut ThemeSettings, field: ColorField, hex: &str) {
    let value = Some(hex.to_string());
    match field {
        ColorField::BgPrimary => theme.bg_primary = value,
        ColorField::BgSecondary => theme.bg_secondary = value,
        ColorField::BgTertiary => theme.bg_tertiary = value,
        ColorField::TextPrimary => theme.text_primary = value,
        ColorField::TextSecondary => theme.text_secondary = value,
        ColorField::Accent => theme.accent = value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_resolves_to_light_preset() {
        let r = ResolvedTheme::from_settings(&ThemeSettings::default());
        assert!(!r.dark);
        assert_eq!(r.hex.bg_primary, PRESET_LIGHT.bg_primary);
        assert_eq!(r.hex.accent, PRESET_LIGHT.accent);
        assert_eq!(r.hex.text_secondary, PRESET_LIGHT.text_secondary);
    }

    #[test]
    fn presets_apply_and_set_mode() {
        let mut t = ThemeSettings::default();
        apply_preset(&mut t, "nord");
        assert_eq!(t.preset.as_deref(), Some("nord"));
        assert_eq!(t.mode.as_deref(), Some("dark"));
        let r = ResolvedTheme::from_settings(&t);
        assert!(r.dark);
        assert_eq!(r.hex.bg_primary, PRESET_NORD.bg_primary);
        apply_preset(&mut t, "solarized");
        assert_eq!(t.mode.as_deref(), Some("light"));
        assert!(!ResolvedTheme::from_settings(&t).dark);
    }

    #[test]
    fn mode_without_preset_dark_resolves_dark_base() {
        let t = ThemeSettings {
            mode: Some("dark".into()),
            ..Default::default()
        };
        let r = ResolvedTheme::from_settings(&t);
        assert!(r.dark);
        assert_eq!(r.hex.bg_primary, PRESET_DARK.bg_primary);
    }

    #[test]
    fn mode_overrides_luminance() {
        let t = ThemeSettings {
            bg_primary: Some("#808080".into()),
            mode: Some("dark".into()),
            ..Default::default()
        };
        let r = ResolvedTheme::from_settings(&t);
        assert!(r.dark);
        assert!(r.border.r > r.bg_primary.r);
    }

    #[test]
    fn custom_fields_preserve_preset_base() {
        let mut t = ThemeSettings::default();
        apply_preset(&mut t, "dark");
        set_custom_field(&mut t, ColorField::Accent, "#123456");
        assert_eq!(t.preset.as_deref(), Some("dark"));
        assert_eq!(t.accent.as_deref(), Some("#123456"));
        let r = ResolvedTheme::from_settings(&t);
        assert_eq!(r.hex.bg_primary, PRESET_DARK.bg_primary);
        assert_eq!(r.hex.accent, "#123456");
    }

    #[test]
    fn apply_mode_clears_overrides() {
        let mut t = ThemeSettings::default();
        apply_preset(&mut t, "dark");
        set_custom_field(&mut t, ColorField::BgPrimary, "#000000");
        apply_mode(&mut t, "light");
        assert!(t.bg_primary.is_none());
        assert_eq!(t.preset.as_deref(), Some("light"));
        apply_mode(&mut t, "system");
        assert!(t.preset.is_none());
        assert!(t.mode.as_deref() == Some("system"));
    }

    #[test]
    fn color_math_matches_legacy() {
        assert_eq!(parse_hex("#ff8000"), Some((255, 128, 0)));
        assert_eq!(parse_hex("nope"), None);
        assert_eq!(normalize_color_input("  abcdef "), Some("#abcdef".into()));
        assert_eq!(normalize_color_input("#AbCdEf"), Some("#AbCdEf".into()));
        assert_eq!(normalize_color_input("#abc"), None);
        assert_eq!(mix_hex("#000000", "#ffffff", 0.5), "#808080");
        assert_eq!(darken_hex("#ffffff", 0.12), "#e0e0e0");
        assert!((luminance("#ffffff") - 1.0).abs() < 1e-6);
    }

    #[test]
    fn derived_colors_follow_dark_and_light_formulas() {
        let mut dark = ThemeSettings::default();
        apply_preset(&mut dark, "dark");
        let r = ResolvedTheme::from_settings(&dark);
        assert_eq!(
            r.border,
            color(&mix_hex(PRESET_DARK.bg_primary, "#ffffff", 0.14))
        );
        assert_eq!(
            r.accent_light,
            color(&mix_hex(PRESET_DARK.accent, PRESET_DARK.bg_primary, 0.75))
        );

        let light = ResolvedTheme::from_settings(&ThemeSettings::default());
        assert_eq!(
            light.border,
            color(&darken_hex(PRESET_LIGHT.bg_primary, 0.08))
        );
        assert_eq!(
            light.accent_light,
            color(&mix_hex(PRESET_LIGHT.accent, "#ffffff", 0.88))
        );
        assert_eq!(
            light.text_muted,
            color(&mix_hex(
                PRESET_LIGHT.text_primary,
                PRESET_LIGHT.bg_primary,
                0.5
            ))
        );
    }

    #[test]
    fn tag_hue_is_deterministic() {
        assert_eq!(tag_hue("a"), 97.0);
        assert_eq!(tag_hue("rust"), tag_hue("rust"));
        let (bg, fg, border) = tag_chip_colors("rust");
        assert!(bg.r > 0.8 && fg.b > fg.r && border.r > 0.5);
    }
}
