//! Bounded, data-only material descriptions. Numeric theme values use whole DIP
//! and byte alpha. Glass delegates geometry and colours to the existing role.
use std::collections::BTreeMap;
pub mod pixel;

macro_rules! tokens {
    ($name:ident { $($variant:ident => $key:literal),+ }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub fn key(self) -> &'static str {
                match self { $(Self::$variant => $key),+ }
            }
            pub fn parse(s: &str) -> Option<Self> {
                match s { $($key => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}
tokens!(Style { Glass=>"glass", FrostedPastel=>"frosted_pastel", AcrylicThick=>"acrylic_thick", Glow=>"glow", Pixel=>"pixel" });
tokens!(Corner { Round=>"round", Square=>"square", Stepped=>"stepped" });
tokens!(Font { Segoe=>"Segoe UI", Consolas=>"Consolas", Cascadia=>"Cascadia Mono", Courier=>"Courier New" });
tokens!(LayerKind { Shadow=>"shadow", Glow=>"glow" });
tokens!(Tone { Accent=>"accent", Light=>"light", Dark=>"dark" });

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layer {
    pub kind: LayerKind,
    pub x: i8,
    pub y: i8,
    pub blur: u8,
    pub color: Tone,
    pub opacity: u8,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialParams {
    pub style: Style,
    pub radius: u8,
    pub stroke: u8,
    pub blur: u8,
    pub fill: Tone,
    pub opacity: u8,
    pub corner: Corner,
    pub font: Font,
    pub noise: bool,
    pub layers: [Option<Layer>; 4],
}
impl Style {
    pub fn preset(self) -> MaterialParams {
        let mut p = MaterialParams {
            style: self,
            radius: 0,
            stroke: 0,
            blur: 0,
            fill: Tone::Light,
            opacity: 255,
            corner: Corner::Round,
            font: Font::Segoe,
            noise: false,
            layers: [None; 4],
        };
        let layer = |kind, x, y, blur, color, opacity| {
            Some(Layer {
                kind,
                x,
                y,
                blur,
                color,
                opacity,
            })
        };
        match self {
            Self::Glass => {} // Inherited from the surface at render time.
            Self::FrostedPastel => {
                p.radius = 24;
                p.stroke = 1;
                p.blur = 24;
                p.opacity = 205;
                p.fill = Tone::Accent;
                p.layers[0] = layer(LayerKind::Shadow, 0, 3, 10, Tone::Dark, 48);
            }
            Self::AcrylicThick => {
                p.radius = 16;
                p.stroke = 2;
                p.blur = 40;
                p.opacity = 224;
                p.fill = Tone::Accent;
                p.noise = true;
            }
            Self::Glow => {
                p.radius = 12;
                p.stroke = 2;
                p.blur = 8;
                p.fill = Tone::Dark;
                p.layers[0] = layer(LayerKind::Glow, 0, 0, 12, Tone::Accent, 160);
            }
            Self::Pixel => {
                p.stroke = 3;
                p.corner = Corner::Stepped;
                p.font = Font::Consolas;
                p.fill = Tone::Accent;
                p.layers[0] = layer(LayerKind::Shadow, 3, 3, 0, Tone::Dark, 255);
            }
        }
        p
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct InvalidMaterial;

fn number(value: &str, low: i16, high: i16) -> Result<i16, InvalidMaterial> {
    let v = value.parse::<f64>().map_err(|_| InvalidMaterial)?;
    if !v.is_finite() {
        return Err(InvalidMaterial);
    }
    Ok(v.round().clamp(low.into(), high.into()) as i16)
}
impl MaterialParams {
    pub fn validate(&self) -> bool {
        self.radius <= 32
            && self.stroke <= 8
            && self.blur <= 64
            && self
                .layers
                .iter()
                .flatten()
                .all(|l| l.x.unsigned_abs() <= 32 && l.y.unsigned_abs() <= 32 && l.blur <= 64)
            && (self.style != Style::Glass || *self == Style::Glass.preset())
    }
    pub fn decode(body: &str) -> Result<Self, InvalidMaterial> {
        let mut fields = BTreeMap::new();
        for line in body.lines() {
            let (k, v) = line.split_once('=').ok_or(InvalidMaterial)?;
            if fields.len() >= 15 || fields.insert(k, v).is_some() {
                return Err(InvalidMaterial);
            }
        }
        if fields.remove("version") != Some("1") {
            return Err(InvalidMaterial);
        }
        let style = fields
            .remove("style")
            .and_then(Style::parse)
            .ok_or(InvalidMaterial)?;
        let mut p = style.preset();
        if style == Style::Glass && !fields.is_empty() {
            return Err(InvalidMaterial);
        }
        for (k, v) in fields {
            match k {
                "radius" => p.radius = number(v, 0, 32)? as u8,
                "stroke" => p.stroke = number(v, 0, 8)? as u8,
                "blur" => p.blur = number(v, 0, 64)? as u8,
                "opacity" => p.opacity = number(v, 0, 255)? as u8,
                "fill" => p.fill = Tone::parse(v).ok_or(InvalidMaterial)?,
                "corner" => p.corner = Corner::parse(v).ok_or(InvalidMaterial)?,
                "font" => p.font = Font::parse(v).ok_or(InvalidMaterial)?,
                "noise" => p.noise = v.parse().map_err(|_| InvalidMaterial)?,
                "layer0" | "layer1" | "layer2" | "layer3" => {
                    let slot = (k.as_bytes()[5] - b'0') as usize;
                    p.layers[slot] = if v == "none" {
                        None
                    } else {
                        let mut parts = v.split(',');
                        let mut next = || parts.next().ok_or(InvalidMaterial);
                        let layer = Layer {
                            kind: LayerKind::parse(next()?).ok_or(InvalidMaterial)?,
                            x: number(next()?, -32, 32)? as i8,
                            y: number(next()?, -32, 32)? as i8,
                            blur: number(next()?, 0, 64)? as u8,
                            color: Tone::parse(next()?).ok_or(InvalidMaterial)?,
                            opacity: number(next()?, 0, 255)? as u8,
                        };
                        if parts.next().is_some() {
                            return Err(InvalidMaterial);
                        }
                        Some(layer)
                    };
                }
                _ => return Err(InvalidMaterial),
            }
        }
        Ok(p)
    }
    pub fn setting_value(&self) -> String {
        self.encode()
            .trim_start_matches("version=1\nstyle=")
            .replace('\n', "|")
    }
    pub fn encode(&self) -> String {
        let mut body = format!("version=1\nstyle={}", self.style.key());
        if self.style == Style::Glass {
            return body;
        }
        use std::fmt::Write;
        write!(
            body,
            "\nradius={}\nstroke={}\nblur={}\nopacity={}\nfill={}\ncorner={}\nfont={}\nnoise={}",
            self.radius,
            self.stroke,
            self.blur,
            self.opacity,
            self.fill.key(),
            self.corner.key(),
            self.font.key(),
            self.noise
        )
        .unwrap();
        for (i, l) in self.layers.iter().enumerate() {
            match l {
                Some(l) => write!(
                    body,
                    "\nlayer{i}={},{},{},{},{},{}",
                    l.kind.key(),
                    l.x,
                    l.y,
                    l.blur,
                    l.color.key(),
                    l.opacity
                ),
                None => write!(body, "\nlayer{i}=none"),
            }
            .unwrap();
        }
        body
    }
}
/// Mix display-channel values without introducing platform-specific colour types.
pub fn mix(base: Rgb, tint: Rgb, amount: u8) -> Rgb {
    let weight = u32::from(amount);
    std::array::from_fn(|i| {
        ((u32::from(base[i]) * (255 - weight) + u32::from(tint[i]) * weight + 127) / 255) as u8
    })
}

pub fn pastel(accent: Rgb, dark: bool) -> Rgb {
    if dark { mix([32, 28, 48], accent, 49) } else { mix([255, 249, 242], accent, 45) }
}

/// Premultiplied white grain, generated once when a compositor first needs it.
pub const NOISE_SIDE: usize = 64;
pub fn acrylic_grain() -> Vec<u8> {
    let mut state = 0x621f_93a7u32;
    let mut bytes = Vec::with_capacity(NOISE_SIDE * NOISE_SIDE * 4);
    for _ in 0..NOISE_SIDE * NOISE_SIDE {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let alpha = (state >> 27) as u8;
        bytes.extend_from_slice(&[alpha; 4]);
    }
    bytes
}

/// A large surface gets one edge glow; sparse content can add one heading.
pub fn glow_budget(elements: usize, detail: bool, suspended: bool) -> u8 {
    if detail || suspended {
        0
    } else if elements > 12 {
        1
    } else {
        2
    }
}

pub type Rgb = [u8; 3];
impl Tone {
    pub fn rgb(self, accent: Rgb) -> Rgb {
        match self {
            Self::Light => [246, 246, 248],
            Self::Dark => [20, 20, 24],
            Self::Accent => accent,
        }
    }
}
fn luminance(rgb: Rgb) -> f64 {
    let [r, g, b] = rgb.map(|v| {
        let c = f64::from(v) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
#[derive(Debug, Clone, Copy)]
pub struct ContrastColors {
    pub fill: Rgb,
    pub opacity: u8,
    pub text: Rgb,
    pub icon: Rgb,
    pub outline: Rgb,
    pub corrected: bool,
}
/// Guarantee contrast across black and white backdrop extremes. If neither
/// foreground polarity works across both extremes, make the fill opaque.
pub fn enforce_contrast(
    fill: Rgb,
    opacity: u8,
    text: Rgb,
    icon: Rgb,
    outline: Rgb,
) -> ContrastColors {
    let choose = |opacity: u8, fg: Rgb, min: f64| {
        let composite = |bg: u32| {
            let a = u32::from(opacity);
            fill.map(|v| ((u32::from(v) * a + bg * (255 - a) + 127) / 255) as u8)
        };
        let low = luminance(composite(0));
        let high = luminance(composite(255));
        [fg, [0; 3], [255; 3]].into_iter().find(|&color| {
            let foreground = luminance(color);
            (low + 0.05) / (foreground + 0.05) >= min || (foreground + 0.05) / (high + 0.05) >= min
        })
    };
    let initial = (opacity, text, icon, outline);
    let pick = |a| {
        Some((
            choose(a, text, 4.5)?,
            choose(a, icon, 3.)?,
            choose(a, outline, 3.)?,
        ))
    };
    let (a, (t, i, o)) = match pick(opacity) {
        Some(colors) => (opacity, colors),
        None => (
            255,
            pick(255).expect("black or white meets 4.5 on an opaque fill"),
        ),
    };
    ContrastColors {
        fill,
        opacity: a,
        text: t,
        icon: i,
        outline: o,
        corrected: initial != (a, t, i, o),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bundle,
        settings::{Settings, ACCENTS},
    };

    const STYLES: [Style; 5] = [
        Style::Glass,
        Style::FrostedPastel,
        Style::AcrylicThick,
        Style::Glow,
        Style::Pixel,
    ];

    #[test]
    fn grain_is_bounded_repeatable_and_premultiplied() {
        let bytes = acrylic_grain();
        assert_eq!(bytes, acrylic_grain());
        assert_eq!(bytes.len(), 64 * 64 * 4);
        assert!(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| *px == [px[3]; 4] && px[3] < 32));
        assert!(bytes.contains(&31) && bytes.contains(&0));
    }
    #[test]
    fn pastel_keeps_foreground_readable_across_backdrops() {
        for accent in ACCENTS {
            for dark in [true, false] {
                let fg = if dark { [255; 3] } else { [24; 3] };
                let fill = pastel(accent, dark);
                let colors = enforce_contrast(fill, 205, fg, fg, fg);
                assert_eq!(colors.text, fg);
                assert_eq!(colors.opacity, 205);
            }
        }
    }

    #[test]
    fn glow_budget_degrades_at_boundary() {
        assert_eq!(glow_budget(12, false, false), 2);
        assert_eq!(glow_budget(13, false, false), 1);
        assert_eq!(glow_budget(usize::MAX, true, false), 0);
        assert_eq!(glow_budget(0, false, true), 0);
    }

    #[test]
    fn presets_and_palettes() {
        for style in STYLES {
            let p = style.preset();
            assert!(p.validate());
            assert_eq!(MaterialParams::decode(&p.encode()), Ok(p));
            for accent in ACCENTS {
                let fill = p.fill.rgb(accent);
                let c = enforce_contrast(fill, p.opacity, fill, accent, accent);
                for bg in [0u32, 64, 128, 192, 255] {
                    let a = u32::from(c.opacity);
                    let composite = c
                        .fill
                        .map(|v| ((u32::from(v) * a + bg * (255 - a) + 127) / 255) as u8);
                    assert!(contrast_ratio(composite, c.text) >= 4.5);
                    assert!(contrast_ratio(composite, c.icon) >= 3.0);
                    assert!(contrast_ratio(composite, c.outline) >= 3.0);
                }
            }
        }
        assert_eq!(contrast_ratio([0; 3], [255; 3]), 21.);
        assert!(!enforce_contrast([0; 3], 255, [255; 3], [255; 3], [255; 3]).corrected);
        assert!(enforce_contrast([0; 3], 0, [0; 3], [0; 3], [0; 3]).corrected);
    }

    #[test]
    fn strict_bounded_parameters() {
        let parse =
            |extra: &str| MaterialParams::decode(&format!("version=1\nstyle=pixel\n{extra}"));
        for bad in [
            "blur=NaN",
            "radius=-inf",
            "opacity=inf",
            "noise=2",
            "radius=3\nradius=4",
            "font=https://example.test/font",
            "corner=curved",
            "layer4=none",
            "layer0=shadow,0,0,NaN,dark,1",
            "layer1=shadow,1,2,3,dark,4,5",
            "texture=file.png",
            "version=2",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        let p =
            parse("radius=1e99\nblur=-99\nstroke=999\nlayer3=glow,-90,90,80,accent,256").unwrap();
        assert_eq!((p.radius, p.blur, p.stroke), (32, 0, 8));
        assert_eq!(
            p.layers[3],
            Some(Layer {
                kind: LayerKind::Glow,
                x: -32,
                y: 32,
                blur: 64,
                color: Tone::Accent,
                opacity: 255
            })
        );
        assert_eq!(MaterialParams::decode(&p.encode()), Ok(p));
    }

    #[test]
    fn bundles_and_local_settings_keep_parameters_and_reset_legacy_to_glass() {
        let material =
            MaterialParams::decode("version=1\nstyle=glow\nradius=9\nlayer0=none").unwrap();
        let configured = Settings {
            material,
            ..Settings::default()
        };
        let theme = |s| bundle::parse_bundle(&bundle::encode_theme_bundle(s).unwrap()).unwrap();
        let styled = theme(&configured);
        let plan = bundle::plan_theme_import(&styled, &Settings::default()).unwrap();
        let disk = bundle::overlay_theme_settings("private=keep\n", &plan.settings).unwrap();
        assert!(disk.contains("private=keep"));
        assert_eq!(Settings::parse(&disk).material, material);
        let legacy = theme(&Settings::default());
        assert_eq!(legacy.sections.len(), 1);
        assert_eq!(
            bundle::plan_theme_import(&legacy, &configured)
                .unwrap()
                .settings
                .material,
            Style::Glass.preset()
        );
        assert_eq!(
            bundle::reset_theme(&configured).settings.material,
            Style::Glass.preset()
        );
        let mut bad = styled;
        bad.sections[1].body.push_str("\npath=evil");
        assert!(bundle::plan_theme_import(&bad, &configured).is_err());
    }
}
