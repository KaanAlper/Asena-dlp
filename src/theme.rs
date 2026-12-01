//! Port of Seal's colour engine (`color/.../monet`: PaletteStyle, TonalPalettes, dynamicColorScheme).
//! A seed colour and a palette style become the whole Material 3 colour scheme, light or dark.

use material_colors::color::Rgb;
use material_colors::hct::Hct;

/// `DEFAULT_SEED_COLOR` in Seal's Theme.kt.
pub const DEFAULT_SEED: u32 = 0xa3d48d;

/// Seal's `paletteStyles`: TonalSpot, Spritz, FruitSalad, Vibrant, Monochrome.
pub const STYLE_TONAL_SPOT: usize = 0;
pub const STYLE_SPRITZ: usize = 1;
pub const STYLE_FRUIT_SALAD: usize = 2;
pub const STYLE_VIBRANT: usize = 3;
pub const STYLE_MONOCHROME: usize = 4;

#[derive(Clone, Copy)]
enum Hue {
    Shift(f64),
    Rotation(&'static [(i32, i32)]),
}

/// `ColorSpec`: the chroma a palette uses and how far it turns the hue.
#[derive(Clone, Copy)]
struct Spec {
    /// None keeps the colour's own chroma (Seal's default `ColorSpec`).
    chroma: Option<f64>,
    hue: Hue,
}

struct Style {
    accent1: Spec,
    accent2: Spec,
    accent3: Spec,
    neutral1: Spec,
    neutral2: Spec,
}

const fn spec(chroma: f64, hue: f64) -> Spec {
    Spec { chroma: Some(chroma), hue: Hue::Shift(hue) }
}

const KEEP: Spec = Spec { chroma: None, hue: Hue::Shift(0.0) };

const VIBRANT_SECONDARY: &[(i32, i32)] =
    &[(0, 18), (41, 15), (61, 10), (101, 12), (131, 15), (181, 18), (251, 15), (301, 12), (360, 12)];
const VIBRANT_TERTIARY: &[(i32, i32)] =
    &[(0, 35), (41, 30), (61, 20), (101, 25), (131, 30), (181, 35), (251, 30), (301, 25), (360, 25)];

fn style(i: usize) -> Style {
    match i {
        STYLE_SPRITZ => Style {
            accent1: spec(12.0, 0.0),
            accent2: spec(8.0, 0.0),
            accent3: spec(16.0, 30.0),
            neutral1: spec(2.0, 0.0),
            neutral2: spec(2.0, 0.0),
        },
        STYLE_FRUIT_SALAD => Style {
            accent1: spec(48.0, -50.0),
            accent2: spec(36.0, -30.0),
            accent3: spec(36.0, 0.0),
            neutral1: spec(10.0, 0.0),
            neutral2: spec(16.0, 0.0),
        },
        STYLE_VIBRANT => Style {
            accent1: spec(48.0, 0.0),
            accent2: Spec { chroma: Some(24.0), hue: Hue::Rotation(VIBRANT_SECONDARY) },
            accent3: Spec { chroma: Some(32.0), hue: Hue::Rotation(VIBRANT_TERTIARY) },
            neutral1: spec(10.0, 0.0),
            neutral2: spec(12.0, 0.0),
        },
        STYLE_MONOCHROME => Style {
            accent1: spec(0.0, 0.0),
            accent2: spec(0.0, 0.0),
            accent3: spec(0.0, 0.0),
            neutral1: spec(0.0, 0.0),
            neutral2: spec(0.0, 0.0),
        },
        _ => Style {
            // TonalSpot
            accent1: spec(36.0, 0.0),
            accent2: spec(16.0, 0.0),
            accent3: spec(24.0, 60.0),
            neutral1: spec(6.0, 0.0),
            neutral2: spec(8.0, 0.0),
        },
    }
}

/// `Double.hueRotation`: the shift for the hue's range, or none.
fn hue_rotation(hue: f64, list: &[(i32, i32)]) -> f64 {
    for w in list.windows(2) {
        if (w[0].0 as f64) <= hue && hue < (w[1].0 as f64) {
            return (hue + w[0].1 as f64).rem_euclid(360.0);
        }
    }
    hue
}

fn rgb(argb: u32) -> Rgb {
    Rgb { red: (argb >> 16) as u8, green: (argb >> 8) as u8, blue: argb as u8 }
}

pub fn to_argb(c: Rgb) -> u32 {
    0xFF00_0000 | (c.red as u32) << 16 | (c.green as u32) << 8 | c.blue as u32
}

/// `Color.transform(tone, spec)`.
fn transform(key: u32, tone: f64, s: Spec) -> u32 {
    let mut h = Hct::new(rgb(key));
    h.set_tone(tone);
    let chroma = s.chroma.unwrap_or(h.get_chroma());
    h.set_chroma(chroma);
    let shift = match s.hue {
        Hue::Shift(d) => d,
        Hue::Rotation(l) => hue_rotation(h.get_hue(), l),
    };
    // Seal: setHue(spec.hueShift(hue) + hue); a rotation list returns the new hue itself
    let base = h.get_hue();
    let new_hue = match s.hue {
        Hue::Shift(_) => shift + base,
        Hue::Rotation(_) => shift + base,
    };
    h.set_hue(new_hue);
    to_argb(Rgb::from(h))
}

/// The Material 3 colour roles Asena's UI uses.
#[derive(Clone, Copy, Debug)]
pub struct Scheme {
    pub background: u32,
    pub surface: u32,
    pub on_surface: u32,
    pub on_surface_variant: u32,
    pub outline: u32,
    pub outline_variant: u32,
    pub primary: u32,
    pub on_primary: u32,
    pub primary_container: u32,
    pub on_primary_container: u32,
    pub secondary: u32,
    pub tertiary: u32,
    pub tertiary_container: u32,
    pub secondary_container: u32,
    pub on_secondary_container: u32,
    pub surface_container_lowest: u32,
    pub surface_container_low: u32,
    pub surface_container: u32,
    pub surface_container_high: u32,
    pub surface_container_highest: u32,
    pub primary_fixed: u32,
    pub primary_fixed_dim: u32,
    pub on_primary_fixed: u32,
    pub on_primary_fixed_variant: u32,
    pub secondary_fixed: u32,
    pub secondary_fixed_dim: u32,
    pub on_secondary_fixed: u32,
    pub on_secondary_fixed_variant: u32,
    pub tertiary_fixed: u32,
    pub tertiary_fixed_dim: u32,
    pub on_tertiary_fixed: u32,
    pub on_tertiary_fixed_variant: u32,
}

/// `dynamicColorScheme(isLight)` for a seed colour and a palette style.
pub fn scheme(seed: u32, style_index: usize, light: bool, high_contrast: bool) -> Scheme {
    let st = style(style_index);
    build(
        light,
        high_contrast,
        &|t| transform(seed, t, st.accent1),
        &|t| transform(seed, t, st.accent2),
        &|t| transform(seed, t, st.accent3),
        &|t| transform(seed, t, st.neutral1),
        &|t| transform(seed, t, st.neutral2),
    )
}

/// The same scheme from the system's dynamic colours (`ColorScheme.toTonalPalettes`): each palette is the
/// key colour at other tones. `keys` = primary, secondary, tertiary, surface, surfaceVariant of the dark system scheme.
pub fn scheme_from_keys(keys: [u32; 5], light: bool, high_contrast: bool) -> Scheme {
    build(
        light,
        high_contrast,
        &|t| transform(keys[0], t, KEEP),
        &|t| transform(keys[1], t, KEEP),
        &|t| transform(keys[2], t, KEEP),
        &|t| transform(keys[3], t, KEEP),
        &|t| transform(keys[4], t, KEEP),
    )
}

fn build(
    light: bool,
    high_contrast: bool,
    a1: &dyn Fn(f64) -> u32,
    a2: &dyn Fn(f64) -> u32,
    a3: &dyn Fn(f64) -> u32,
    n1: &dyn Fn(f64) -> u32,
    n2: &dyn Fn(f64) -> u32,
) -> Scheme {
    let mut s = if light {
        Scheme {
            background: n1(98.0),
            surface: n1(98.0),
            on_surface: n1(10.0),
            on_surface_variant: n2(30.0),
            outline: n2(50.0),
            outline_variant: n2(80.0),
            primary: a1(40.0),
            on_primary: a1(100.0),
            primary_container: a1(90.0),
            on_primary_container: a1(10.0),
            secondary: a2(40.0),
            tertiary: a3(40.0),
            tertiary_container: a3(90.0),
            secondary_container: a2(90.0),
            on_secondary_container: a2(10.0),
            surface_container_lowest: n1(100.0),
            surface_container_low: n1(96.0),
            surface_container: n1(94.0),
            surface_container_high: n1(92.0),
            surface_container_highest: n1(90.0),
            primary_fixed: a1(90.0),
            primary_fixed_dim: a1(80.0),
            on_primary_fixed: a1(10.0),
            on_primary_fixed_variant: a1(30.0),
            secondary_fixed: a2(90.0),
            secondary_fixed_dim: a2(80.0),
            on_secondary_fixed: a2(10.0),
            on_secondary_fixed_variant: a2(30.0),
            tertiary_fixed: a3(90.0),
            tertiary_fixed_dim: a3(80.0),
            on_tertiary_fixed: a3(10.0),
            on_tertiary_fixed_variant: a3(30.0),
        }
    } else {
        Scheme {
            background: n1(6.0),
            surface: n1(6.0),
            on_surface: n1(90.0),
            on_surface_variant: n2(80.0),
            outline: n2(60.0),
            outline_variant: n2(30.0),
            primary: a1(80.0),
            on_primary: a1(20.0),
            primary_container: a1(30.0),
            on_primary_container: a1(90.0),
            secondary: a2(80.0),
            tertiary: a3(80.0),
            tertiary_container: a3(30.0),
            secondary_container: a2(30.0),
            on_secondary_container: a2(90.0),
            surface_container_lowest: n1(4.0),
            surface_container_low: n1(10.0),
            surface_container: n1(12.0),
            surface_container_high: n1(17.0),
            surface_container_highest: n1(22.0),
            primary_fixed: a1(90.0),
            primary_fixed_dim: a1(80.0),
            on_primary_fixed: a1(10.0),
            on_primary_fixed_variant: a1(30.0),
            secondary_fixed: a2(90.0),
            secondary_fixed_dim: a2(80.0),
            on_secondary_fixed: a2(10.0),
            on_secondary_fixed_variant: a2(30.0),
            tertiary_fixed: a3(90.0),
            tertiary_fixed_dim: a3(80.0),
            on_tertiary_fixed: a3(10.0),
            on_tertiary_fixed_variant: a3(30.0),
        }
    };
    // Theme.kt: high contrast on a dark theme turns the surfaces black
    if high_contrast && !light {
        let black = 0xFF00_0000;
        s.surface = black;
        s.background = black;
        s.surface_container_lowest = black;
        s.surface_container_low = black;
        s.surface_container = black;
        s.surface_container_high = black;
        s.surface_container_highest = black;
    }
    s
}

/// Seal's `ColorList`: ten seeds, `Hct(hue, 40, 40)` at hues 140, 175, ..., 350 then 35, 70, 105.
pub fn color_list() -> Vec<u32> {
    ((4..=10).chain(1..=3))
        .map(|i| (i as f64) * 35.0)
        .map(|hue| to_argb(Rgb::from(Hct::from(hue, 40.0, 40.0))))
        .collect()
}

/// Colours for one swatch of the picker (`ColorButtonImpl`): accent1(80), accent2(90), accent3(60).
pub fn swatch(seed: u32, style_index: usize) -> (u32, u32, u32) {
    let st = style(style_index);
    (transform(seed, 80.0, st.accent1), transform(seed, 90.0, st.accent2), transform(seed, 60.0, st.accent3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monochrome_is_grey() {
        let s = scheme(DEFAULT_SEED, STYLE_MONOCHROME, false, false);
        for c in [s.background, s.surface_container, s.primary] {
            let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
            assert!((r as i32 - g as i32).abs() <= 1 && (g as i32 - b as i32).abs() <= 1, "{c:06x}");
        }
        // dark surface is tone 6
        assert!(((s.background >> 8) & 255) < 30);
    }

    #[test]
    fn tonal_spot_light_and_dark_differ() {
        let l = scheme(DEFAULT_SEED, STYLE_TONAL_SPOT, true, false);
        let d = scheme(DEFAULT_SEED, STYLE_TONAL_SPOT, false, false);
        assert_ne!(l.background, d.background);
        assert!((l.background & 255) > (d.background & 255));
    }

    #[test]
    fn colour_list_has_ten_seeds() {
        assert_eq!(color_list().len(), 10);
    }

    #[test]
    fn high_contrast_makes_black_surfaces() {
        let s = scheme(DEFAULT_SEED, STYLE_TONAL_SPOT, false, true);
        assert_eq!(s.surface_container, 0xFF00_0000);
    }

    #[test]
    fn fixed_roles_stay_constant_across_light_and_dark() {
        let l = scheme(DEFAULT_SEED, STYLE_TONAL_SPOT, true, false);
        let d = scheme(DEFAULT_SEED, STYLE_TONAL_SPOT, false, false);
        assert_eq!(l.primary_fixed, d.primary_fixed);
        assert_eq!(l.on_primary_fixed, d.on_primary_fixed);
        assert_eq!(l.tertiary_fixed, d.tertiary_fixed);
        assert_eq!(l.on_tertiary_fixed, d.on_tertiary_fixed);
    }
}
