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

pub fn create_panel(
    comp: &Compositor,
    parent: &ContainerVisual,
    material: &MaterialParams,
    legacy: GlassParams,
) -> Result<GlassPanel> {
    let inputs = glass_inputs(material, legacy)?;
    GlassPanel::new(comp, parent, inputs)
}

pub fn glass_panel(
    comp: &Compositor,
    parent: &ContainerVisual,
    legacy: GlassParams,
) -> Result<GlassPanel> {
    create_panel(comp, parent, &Style::Glass.preset(), legacy)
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
