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
    static APPEARANCE: std::cell::Cell<Option<Appearance>> = const { std::cell::Cell::new(None) };
}

pub fn configure(appearance: Option<Appearance>) {
    if APPEARANCE.replace(appearance) != appearance {
        GlassPanel::refresh_all();
        if !appearance.is_some_and(|a| {
            a.material.style == Style::AcrylicThick && a.material.noise && !a.solid
        }) {
            crate::glass::clear_grain();
        }
    }
}

pub fn appearance() -> Option<Appearance> {
    APPEARANCE.get()
}

impl Appearance {
    pub fn colors(self, dark: bool) -> nacre_core::material::ContrastColors {
        let tone = self.material.fill.rgb(self.accent);
        let fill = if self.material.style == Style::AcrylicThick {
            let base = if dark { 18 } else { 240 };
            tone.map(|v| ((u16::from(v) + 4 * base) / 5) as u8)
        } else {
            nacre_core::material::pastel(tone, dark)
        };
        let fg = if dark { [255; 3] } else { [24; 3] };
        nacre_core::material::enforce_contrast(
            fill,
            if self.solid {
                255
            } else {
                self.material.opacity
            },
            fg,
            fg,
            [255; 3],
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
        p.highlight = 0.;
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
