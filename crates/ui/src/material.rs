//! Material selection happens before creating Composition resources. Glass keeps
//! the role-specific inputs, including geometry already scaled by the caller.
use crate::glass::{GlassPanel, GlassParams};
use nacre_core::material::{MaterialParams, Style};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL};
use windows::UI::Composition::{Compositor, ContainerVisual};
use windows_core::{Error, Result};

fn glass_inputs(material: &MaterialParams, legacy: GlassParams) -> Result<GlassParams> {
    if !material.validate() {
        return Err(Error::from_hresult(E_INVALIDARG));
    }
    match material.style {
        Style::Glass => Ok(legacy),
        // Each opt-in renderer is introduced with its own style milestone.
        _ => Err(Error::from_hresult(E_NOTIMPL)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Appearance {
    pub material: MaterialParams,
    pub accent: [u8; 3],
    pub solid: bool,
}

thread_local! {
    static SOLID_ONLY: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};
    static APPEARANCE: std::cell::Cell<Option<Appearance>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn solid_only() -> bool {
    SOLID_ONLY.get()
}

pub fn configure(appearance: Option<Appearance>, solid_only: bool) {
    let tier_changed = SOLID_ONLY.replace(solid_only) != solid_only;
    if APPEARANCE.replace(appearance) != appearance || tier_changed {
        GlassPanel::refresh_all();
        if !appearance.is_some_and(|a| a.material.style == Style::Pixel && !a.solid) {
            crate::pixel::clear();
        }
        if !appearance.is_some_and(|a| {
            a.material.style == Style::AcrylicThick && a.material.noise && !a.solid
        }) {
            crate::glass::clear_grain();
        }
    }
}

pub fn pixel_active() -> bool {
    appearance().is_some_and(|a| a.material.style == Style::Pixel)
}

pub fn appearance() -> Option<Appearance> {
    APPEARANCE.get()
}

pub(crate) fn resolve(explicit: Option<Appearance>) -> Option<Appearance> {
    match explicit {
        None => appearance(),
        Some(a) if a.material.style == Style::Glass => None,
        Some(a) => Some(Appearance {
            solid: a.solid || solid_only(),
            ..a
        }),
    }
}

pub fn create_panel(
    comp: &Compositor,
    parent: &ContainerVisual,
    material: &MaterialParams,
    legacy: GlassParams,
) -> Result<GlassPanel> {
    let accent = appearance().map_or(nacre_core::settings::ACCENTS[0], |a| a.accent);
    preview_panel(
        comp,
        parent,
        Appearance {
            material: *material,
            accent,
            solid: solid_only(),
        },
        legacy,
    )
}

pub fn preview_panel(
    comp: &Compositor,
    parent: &ContainerVisual,
    sample: Appearance,
    legacy: GlassParams,
) -> Result<GlassPanel> {
    if !sample.material.validate() {
        return Err(Error::from_hresult(E_INVALIDARG));
    }
    GlassPanel::build(comp, parent, legacy, false, Some(sample))
}

impl Appearance {
    pub fn colors(self, dark: bool) -> nacre_core::material::ContrastColors {
        let tone = self.material.fill.rgb(self.accent);
        use nacre_core::material::{mix, pastel};
        let fill = match self.material.style {
            Style::Pixel => {
                let base = if dark { [22, 30, 54] } else { [248, 236, 202] };
                mix(base, tone, 38)
            }
            Style::Glow => mix(mix([12, 13, 27], tone, 18), self.accent, 17),
            Style::AcrylicThick => {
                let base = if dark { [31, 39, 48] } else { [228, 237, 241] };
                mix(base, tone, 26)
            }
            _ => pastel(tone, dark),
        };
        let fg = if dark || self.material.style == Style::Glow { [248, 246, 255] } else { [29, 30, 44] };
        let outline = match self.material.style {
            Style::Glow => mix(self.accent, [238, 232, 255], 85),
            Style::Pixel => mix(if dark { [183, 239, 202] } else { [53, 44, 77] }, self.accent, 36),
            _ => mix(if dark { [190, 197, 221] } else { [83, 81, 100] }, tone, 28),
        };
        nacre_core::material::enforce_contrast(
            fill,
            if self.solid || self.material.style == Style::Pixel {
                255
            } else {
                self.material.opacity
            },
            fg,
            fg,
            outline,
        )
    }

    pub(crate) fn inputs(self, mut p: GlassParams) -> GlassParams {
        let dark = u16::from(p.solid.R) + u16::from(p.solid.G) + u16::from(p.solid.B) < 384;
        let colors = self.colors(dark);
        let color = |[r, g, b]: [u8; 3], a| windows::UI::Color {
            A: a,
            R: r,
            G: g,
            B: b,
        };
        p.tint = color(colors.fill, colors.opacity);
        p.solid = color(colors.fill, 255);
        p.rim = color(colors.outline, 255);
        p.blur_sigma = f32::from(self.material.blur);
        p.saturation = 1.0;
        p.highlight = match self.material.style {
            Style::FrostedPastel => 0.44,
            Style::AcrylicThick => 0.22,
            _ => 0.0,
        };
        p.liquify = false;
        p
    }
}

pub fn glass_panel(
    comp: &Compositor,
    parent: &ContainerVisual,
    legacy: GlassParams,
) -> Result<GlassPanel> {
    let inputs = glass_inputs(&Style::Glass.preset(), legacy)?;
    GlassPanel::new(comp, parent, inputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_core::Interface;

    #[test]
    fn preview_uses_draft_accent_without_changing_session() {
        let current = Appearance {
            material: Style::Glow.preset(),
            accent: [255, 0, 0],
            solid: false,
        };
        let pending = Appearance {
            material: Style::FrostedPastel.preset(),
            accent: [0, 0, 255],
            solid: false,
        };
        configure(Some(current), false);
        assert_eq!(resolve(Some(pending)).unwrap().accent, pending.accent);
        assert_eq!(appearance().unwrap().material, current.material);
        configure(None, true);
        assert!(resolve(Some(pending)).unwrap().solid);
        configure(None, false);
    }
    #[test]
    fn rendered_presets_meet_contrast_for_all_accents() {
        for style in [
            Style::FrostedPastel,
            Style::AcrylicThick,
            Style::Glow,
            Style::Pixel,
        ] {
            for accent in nacre_core::settings::ACCENTS {
                for dark in [true, false] {
                    for solid in [true, false] {
                        let a = Appearance {
                            material: style.preset(),
                            accent,
                            solid,
                        };
                        let colors = a.colors(dark);
                        for bg in [0u32, 255] {
                            let alpha = u32::from(colors.opacity);
                            let fill = colors.fill.map(|v| {
                                ((u32::from(v) * alpha + bg * (255 - alpha) + 127) / 255) as u8
                            });
                            assert!(nacre_core::material::contrast_ratio(fill, colors.text) >= 4.5);
                            assert!(
                                nacre_core::material::contrast_ratio(fill, colors.outline) >= 3.
                            );
                            assert!(nacre_core::material::contrast_ratio(fill, colors.icon) >= 3.);
                        }
                    }
                }
            }
        }
    }
    #[test]
    #[ignore = "requires a Windows Composition dispatcher and a graphics device"]
    fn live_switches_restore_hidden_and_requested_tiers() {
        use crate::glass::Tier;
        let host = crate::host::Host::new().unwrap();
        let root = host.compositor.CreateContainerVisual().unwrap();
        let p = glass_panel(
            &host.compositor,
            &root,
            GlassParams::dark((400., 200.), 12.),
        )
        .unwrap();
        for i in 0..50 {
            let style = [
                Style::FrostedPastel,
                Style::AcrylicThick,
                Style::Glow,
                Style::Pixel,
            ][i % 4];
            let visible_tier = if style == Style::Pixel {
                Tier::Solid
            } else {
                Tier::Light
            };
            let a = Appearance {
                material: style.preset(),
                accent: [40, 160, 200],
                solid: false,
            };
            configure(Some(a), false);
            if style == Style::Pixel {
                for scale in [1.25, 1.5] {
                    p.set_scale(scale).unwrap();
                    p.set_rect(0.25, 1.75, 99.5, 50.25).unwrap();
                    let visual: windows::UI::Composition::SpriteVisual = root
                        .Children()
                        .unwrap()
                        .First()
                        .unwrap()
                        .Current()
                        .unwrap()
                        .cast()
                        .unwrap();
                    let brush: windows::UI::Composition::CompositionNineGridBrush =
                        visual.Brush().unwrap().cast().unwrap();
                    let source: windows::UI::Composition::CompositionSurfaceBrush =
                        brush.Source().unwrap().cast().unwrap();
                    assert_eq!(source.Stretch().unwrap(), windows::UI::Composition::CompositionStretch::Fill);
                    let expected = nacre_core::material::pixel::Frame::new(
                        scale, 3, true, [0; 3], [0; 3], [0; 3],
                    );
                    assert_eq!(brush.LeftInset().unwrap(), expected.inset() as f32);
                    assert!(visual.IsPixelSnappingEnabled().unwrap());
                    assert_eq!(visual.Offset().unwrap().Y, 2.);
                }
            }
            p.set_tier(Tier::Light).unwrap();
            assert_eq!(p.tier(), visible_tier);
            GlassPanel::window_visible(&root, false);
            assert_eq!(p.tier(), Tier::Solid);
            GlassPanel::window_visible(&root, true);
            assert_eq!(p.tier(), visible_tier);
            configure(Some(Appearance { solid: true, ..a }), true);
            assert_eq!(p.tier(), Tier::Solid);
            configure(None, true);
            assert_eq!(p.tier(), Tier::Solid);
            configure(None, false);
            assert_eq!(p.tier(), Tier::Light);
        }
    }
    #[test]
    fn glass_preserves_every_composition_input() {
        for mut input in [
            GlassParams::dark((25.5, 31.0), 8.25),
            GlassParams::light((3.0, 19.75), 45.0),
        ] {
            input.highlight = 0.123;
            input.liquify = true;
            input.blur_sigma = 77.0;
            let GlassParams {
                size,
                radius,
                blur_sigma,
                saturation,
                tint,
                rim,
                solid,
                highlight,
                liquify,
            } = glass_inputs(&Style::Glass.preset(), input).unwrap();
            assert_eq!(
                (size, radius, blur_sigma, saturation, highlight, liquify),
                (
                    input.size,
                    input.radius,
                    input.blur_sigma,
                    input.saturation,
                    input.highlight,
                    input.liquify
                )
            );
            assert_eq!((tint, rim, solid), (input.tint, input.rim, input.solid));
        }
    }
}
