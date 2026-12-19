use nacre_core::material::pixel::Frame;
use windows::UI::Composition::{
    CompositionBitmapInterpolationMode, CompositionNineGridBrush, Compositor,
};
use windows_core::Result;

// Cache only the most recent palette per compositor thread. Existing visuals
// own their brush independently, and switching away releases the cache.
thread_local! {
    static LAST:std::cell::RefCell<Option<(Compositor,Frame,CompositionNineGridBrush)>>=const { std::cell::RefCell::new(None) };
}
pub(crate) fn clear() {
    LAST.with_borrow_mut(|entry| *entry = None);
}
pub fn brush(comp: &Compositor, frame: Frame) -> Result<CompositionNineGridBrush> {
    LAST.with_borrow_mut(|entry| {
        if let Some((owner, key, brush)) = entry.as_ref() {
            if owner == comp && key == &frame {
                return Ok(brush.clone());
            }
        }
        let side = frame.side();
        let surface =
            crate::gfx::Gfx::shared(comp)?.surface_from_bgra(side, side, &frame.bgra())?;
        let source = comp.CreateSurfaceBrushWithSurface(&surface)?;
        source.SetStretch(windows::UI::Composition::CompositionStretch::Fill)?;
        source.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::NearestNeighbor)?;
        let brush = comp.CreateNineGridBrush()?;
        brush.SetSource(&source)?;
        brush.SetInsets(frame.inset() as f32)?;
        *entry = Some((comp.clone(), frame, brush.clone()));
        Ok(brush)
    })
}
