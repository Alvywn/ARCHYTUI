mod effect_graph;
mod panel;

pub use effect_graph::backdrop_blur_brush;
pub use panel::{add_panel, GlassPanel, GlassParams, Tier};

thread_local! {
    static GRAIN: std::cell::RefCell<Vec<(windows::UI::Composition::Compositor, windows::UI::Composition::CompositionEffectBrush)>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn grain(comp: &windows::UI::Composition::Compositor) -> windows_core::Result<windows::UI::Composition::CompositionEffectBrush> {
    GRAIN.with_borrow_mut(|cache| {
        if let Some((_,brush))=cache.iter().find(|(owner,_)|owner==comp) {return Ok(brush.clone())}
        let brush=effect_graph::tiled_grain(comp)?;
        cache.push((comp.clone(),brush.clone()));
        Ok(brush)
    })
}
pub(crate) fn clear_grain() { GRAIN.with_borrow_mut(Vec::clear); }

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires a Windows Composition dispatcher and a graphics device"]
    fn acrylic_shares_one_effect_brush_and_releases_cache() {
        let host=crate::host::Host::new().unwrap();
        let brush=super::grain(&host.compositor).unwrap();
        assert_eq!(brush,super::grain(&host.compositor).unwrap());
        super::clear_grain();
        assert_ne!(brush,super::grain(&host.compositor).unwrap());
        super::clear_grain();
    }
}
