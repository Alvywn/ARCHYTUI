use super::effect_graph::backdrop_blur_brush;
use std::cell::Cell;
use windows::UI::Color;
use windows::UI::Composition::{
    CompositionBrush, CompositionClip, CompositionColorBrush, CompositionLinearGradientBrush, CompositionRoundedRectangleGeometry, CompositionSpriteShape,
    ContainerVisual, Compositor, ShapeVisual, SpriteVisual,
};
use windows_core::{Interface, Result};
use windows_numerics::{Vector2, Vector3};

const RIM_BOTTOM: f32 = 0.8;
const RIM_MID: f32 = 0.42;

const LQ_RING: f32 = 0.3;
const LQ_BOTTOM: f32 = 0.45;
const FRINGE_A: u8 = 70;
const FRINGE_PX: f32 = 26.0;
const FRINGE_INSET: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Full,
    Light,
    Solid,
}

#[derive(Clone, Copy)]
pub struct GlassParams {
    pub size: (f32, f32),
    pub radius: f32,
    pub blur_sigma: f32,
    pub saturation: f32,
    pub tint: Color,
    pub rim: Color,
    pub solid: Color,
    pub highlight: f32,
    pub liquify: bool,
}

impl GlassParams {
    pub fn light(size: (f32, f32), radius: f32) -> Self {
        GlassParams {
            size,
            radius,
            blur_sigma: 24.0,
            saturation: 1.6,
            tint: Color { A: 46, R: 255, G: 255, B: 255 },
            rim: Color { A: 140, R: 255, G: 255, B: 255 },
            solid: Color { A: 215, R: 226, G: 228, B: 236 },
            highlight: 1.0,
            liquify: false,
        }
    }

    pub fn dark(size: (f32, f32), radius: f32) -> Self {
        GlassParams {
            tint: Color { A: 150, R: 20, G: 20, B: 24 },
            rim: Color { A: 70, R: 255, G: 255, B: 255 },
            solid: Color { A: 235, R: 28, G: 28, B: 32 },
            ..Self::light(size, radius)
        }
    }
}

pub struct GlassPanel(std::rc::Rc<PanelState>);
impl std::ops::Deref for GlassPanel {
    type Target = PanelState;
    fn deref(&self) -> &PanelState { &self.0 }
}

thread_local! {
    static PANELS: std::cell::RefCell<Vec<std::rc::Weak<PanelState>>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub struct PanelState {
    legacy: Cell<GlassParams>,
    detail: bool,
    hidden: Cell<bool>,
    material_override: Option<crate::material::Appearance>,
    heading: std::cell::RefCell<Option<windows::UI::Composition::LayerVisual>>,
    requested: Cell<Tier>,
    scale: Cell<f32>,
    appearance: Cell<Option<crate::material::Appearance>>,
    comp: Compositor,
    p: Cell<GlassParams>,
    tier: Cell<Tier>,
    glass: SpriteVisual,
    tint: SpriteVisual,
    tint_brush: CompositionColorBrush,
    rim_brush: CompositionLinearGradientBrush,
    rim_shape: CompositionSpriteShape,
    rim_wh: Cell<(f32, f32)>,
    fringe_brush: CompositionLinearGradientBrush,
    fringe_geo: CompositionRoundedRectangleGeometry,
    fringe_off: Cell<bool>,
    spec: SpriteVisual,
    highlight_brush: CompositionLinearGradientBrush,
    has_grain: Cell<bool>,
    has_pixel: Cell<bool>,
    rim: ShapeVisual,
    clip_geo: CompositionRoundedRectangleGeometry,
    rim_geo: CompositionRoundedRectangleGeometry,
}

impl GlassPanel {
    pub fn new(comp: &Compositor, parent: &ContainerVisual, p: GlassParams) -> Result<GlassPanel> {
        Self::build(comp,parent,p,false,None)
    }

    pub fn detail(comp: &Compositor,parent: &ContainerVisual,p: GlassParams) -> Result<GlassPanel> {
        Self::build(comp,parent,p,true,None)
    }

    pub(crate) fn build(
        comp: &Compositor,
        parent: &ContainerVisual,
        p: GlassParams,
        detail: bool,
        material_override: Option<crate::material::Appearance>,
    ) -> Result<GlassPanel> {
        let legacy = p;
        let appearance = crate::material::resolve(material_override);
        let p = appearance.map_or(p, |a| a.inputs(p));
        let clip_geo = comp.CreateRoundedRectangleGeometry()?;
        clip_geo.SetCornerRadius(Vector2 { X: p.radius, Y: p.radius })?;
        let clip = comp.CreateGeometricClip()?;
        clip.SetGeometry(&clip_geo)?;
        let clip: CompositionClip = clip.cast()?;

        let glass = comp.CreateSpriteVisual()?;
        glass.SetClip(&clip)?;

        let tint = comp.CreateSpriteVisual()?;
        let tint_brush = comp.CreateColorBrushWithColor(p.tint)?;
        tint.SetBrush(&tint_brush)?;
        tint.SetClip(&clip)?;

        let spec = comp.CreateSpriteVisual()?;
        let sg = comp.CreateLinearGradientBrush()?;
        sg.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        sg.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        let stops = sg.ColorStops()?;
        stops.Append(&comp.CreateColorGradientStopWithOffsetAndColor(0.0, Color { A: 70, R: 255, G: 255, B: 255 })?)?;
        stops.Append(&comp.CreateColorGradientStopWithOffsetAndColor(0.34, Color { A: 0, R: 255, G: 255, B: 255 })?)?;
        spec.SetBrush(&sg)?;
        spec.SetClip(&clip)?;

        let rim_geo = comp.CreateRoundedRectangleGeometry()?;
        rim_geo.SetOffset(Vector2 { X: 0.5, Y: 0.5 })?;
        rim_geo.SetCornerRadius(Vector2 { X: (p.radius - 0.5).max(0.0), Y: (p.radius - 0.5).max(0.0) })?;
        let rim_shape = comp.CreateSpriteShapeWithGeometry(&rim_geo)?;
        let rim_brush = comp.CreateLinearGradientBrush()?;
        rim_shape.SetStrokeBrush(&rim_brush)?;
        rim_shape.SetStrokeThickness(1.5)?;
        let fringe_geo = comp.CreateRoundedRectangleGeometry()?;
        fringe_geo.SetOffset(Vector2 { X: FRINGE_INSET, Y: FRINGE_INSET })?;
        fringe_geo.SetCornerRadius(Vector2 { X: (p.radius - FRINGE_INSET).max(0.0), Y: (p.radius - FRINGE_INSET).max(0.0) })?;
        let fringe_shape = comp.CreateSpriteShapeWithGeometry(&fringe_geo)?;
        let fringe_brush = comp.CreateLinearGradientBrush()?;
        fringe_brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        fringe_brush.SetEndPoint(Vector2 { X: 1.0, Y: 0.0 })?;
        fringe_shape.SetStrokeBrush(&fringe_brush)?;
        fringe_shape.SetStrokeThickness(2.0)?;
        let rim = comp.CreateShapeVisual()?;
        rim.Shapes()?.Append(&fringe_shape)?;
        rim.Shapes()?.Append(&rim_shape)?;

        let panel = GlassPanel(std::rc::Rc::new(PanelState {
            detail,
            hidden: Cell::new(false),
            material_override,
            heading: Default::default(),
            legacy: Cell::new(legacy),
            requested: Cell::new(Tier::Full),
            scale: Cell::new(1.),
            appearance: Cell::new(appearance),
            comp: comp.clone(),
            p: Cell::new(p),
            tier: Cell::new(Tier::Solid),
            glass,
            tint,
            tint_brush,
            rim_brush,
            rim_shape,
            rim_wh: Cell::new(p.size),
            fringe_brush,
            fringe_geo,
            fringe_off: Cell::new(false),
            spec,
            highlight_brush: sg,
            has_grain: Cell::new(false),
            has_pixel: Cell::new(false),
            rim,
            clip_geo,
            rim_geo,
        }));
        panel.paint_rim(p.size.0, p.size.1)?;
        panel.set_tier(Tier::Full)?;
        panel.set_rect(0.0, 0.0, p.size.0, p.size.1)?;
        if appearance.is_some() {
            panel.set_radius(legacy.radius)?;
        }
        let kids = parent.Children()?;
        let visuals: [windows::UI::Composition::Visual; 4] =
            [panel.glass.cast()?, panel.tint.cast()?, panel.spec.cast()?, panel.rim.cast()?];
        for (index, visual) in visuals.iter().enumerate() {
            if let Err(error) = kids.InsertAtTop(visual) {
                for prior in &visuals[..index] {
                    let _ = kids.Remove(prior);
                }
                return Err(error);
            }
        }
        PANELS.with_borrow_mut(|list| {
            list.retain(|entry| entry.strong_count() > 0);
            list.push(std::rc::Rc::downgrade(&panel.0));
        });
        Ok(panel)
    }
    pub fn window_visible(root: &ContainerVisual, visible: bool) {
        PANELS.with_borrow(|list| {
            for panel in list.iter().filter_map(std::rc::Weak::upgrade) {
                if panel.hidden.get() != visible {
                    continue;
                }
                let mut ancestor = panel.glass.Parent();
                while let Ok(parent) = ancestor {
                    if parent == *root {
                        if panel.hidden.replace(!visible) == visible && panel.appearance.get().is_some() {
                            let _ = panel.set_tier(panel.requested.get());
                        }
                        break;
                    }
                    ancestor = parent.Parent();
                }
            }
        });
    }

    pub(crate) fn refresh_all() {
        PANELS.with_borrow_mut(|list| {
            list.retain(|entry| {
                let Some(p) = entry.upgrade() else { return false };
                p.appearance.set(crate::material::resolve(p.material_override));
                let legacy = p.legacy.get();
                let _ = p.set_params(legacy).and_then(|_| p.set_radius(legacy.radius));
                true
            })
        });
    }
}
impl PanelState {
    /// One heading per panel. Layouts with many visible items spend their
    /// entire shadow budget on the surface edge.
    pub fn heading_parent(&self, parent: &ContainerVisual, elements: usize) -> ContainerVisual {
        self.heading.borrow_mut().take();
        let Some(a) = self.appearance.get().filter(|a| a.material.style == nacre_core::material::Style::Glow) else {
            return parent.clone();
        };
        if nacre_core::material::glow_budget(elements, self.detail, self.tier.get() == Tier::Solid) < 2 {
            return parent.clone();
        }
        let create = || -> Result<ContainerVisual> {
            let layer = self.comp.CreateLayerVisual()?;
            layer.SetRelativeSizeAdjustment(Vector2 { X: 1., Y: 1. })?;
            let Some(effect) = a.material.layers.iter().flatten().find(|l| l.kind == nacre_core::material::LayerKind::Glow) else {
                return Ok(parent.clone());
            };
            let shadow = self.shadow(effect, a.accent)?;
            layer.SetShadow(&shadow)?;
            let group = layer.cast()?;
            parent.Children()?.InsertAtTop(&layer)?;
            *self.heading.borrow_mut() = Some(layer);
            Ok(group)
        };
        create().unwrap_or_else(|_| parent.clone())
    }

    fn shadow(&self, layer: &nacre_core::material::Layer, accent: [u8; 3]) -> Result<windows::UI::Composition::DropShadow> {
        let shadow = self.comp.CreateDropShadow()?;
        let [r, g, b] = layer.color.rgb(accent);
        shadow.SetColor(Color { A: 255, R: r, G: g, B: b })?;
        shadow.SetOpacity(f32::from(layer.opacity) / 255.)?;
        shadow.SetBlurRadius(f32::from(layer.blur) * self.scale.get())?;
        shadow.SetOffset(Vector3 { X: f32::from(layer.x) * self.scale.get(), Y: f32::from(layer.y) * self.scale.get(), Z: 0. })?;
        shadow.SetSourcePolicy(windows::UI::Composition::CompositionDropShadowSourcePolicy::InheritFromVisualContent)?;
        Ok(shadow)
    }
    pub fn set_scale(&self, scale: f32) -> Result<()> {
        if self.scale.replace(scale) == scale {
            return Ok(());
        }
        if self.appearance.get().is_some() {
            self.set_params(self.legacy.get())?;
            self.set_radius(self.legacy.get().radius)?;
        }
        Ok(())
    }
    fn radius(&self, requested: f32) -> f32 {
        if self.pixel().is_some() {return 0.}
        if requested <= 0. {
            return requested;
        }
        self.appearance.get().map_or(requested, |a| f32::from(a.material.radius) * self.scale.get())
    }

    pub fn tier(&self) -> Tier {
        self.tier.get()
    }

    pub fn set_tier(&self, tier: Tier) -> Result<()> {
        self.requested.set(tier);
        let tier = self.effective_tier(tier);
        let pixel_visible=self.pixel().is_some_and(|a|!a.solid && !crate::material::solid_only() && !self.hidden.get());
        if self.has_pixel.get()==pixel_visible && tier == self.tier.get() && self.glass.Brush().is_ok() {
            return Ok(());
        }
        self.apply_tier(tier)
    }

    pub fn set_params(&self, p: GlassParams) -> Result<()> {
        let mut legacy = p;
        legacy.radius = self.legacy.get().radius;
        self.legacy.set(legacy);
        let p = self.appearance.get().map_or(p, |a| a.inputs(p));
        let mut cur = self.p.get();
        cur.blur_sigma = p.blur_sigma;
        cur.saturation = p.saturation;
        cur.tint = p.tint;
        cur.rim = p.rim;
        cur.solid = p.solid;
        cur.highlight = p.highlight;
        cur.liquify = p.liquify;
        self.p.set(cur);
        self.tint_brush.SetColor(p.tint)?;
        let (w, h) = self.rim_wh.get();
        self.paint_rim(w, h)?;
        self.apply_tier(self.effective_tier(self.requested.get()))
    }

    fn paint_rim(&self, w: f32, h: f32) -> Result<()> {
        let p = self.p.get();
        self.rim_wh.set((w, h));
        self.paint_fringe(w)?;
        let stops = self.rim_brush.ColorStops()?;
        stops.Clear()?;
        let with = |k: f32| Color { A: (p.rim.A as f32 * k).round().clamp(0.0, 255.0) as u8, ..p.rim };
        if p.liquify {
            let h = h.max(4.0);
            let t = ((p.radius * 0.45 + 2.0) / h).clamp(0.02, 0.45);
            let b = (2.5 / h).clamp(0.01, 0.3);
            self.rim_brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            self.rim_brush.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(0.0, p.rim)?)?;
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(t, with(LQ_RING))?)?;
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor((1.0 - b).max(t), with(LQ_RING))?)?;
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(1.0, with(LQ_BOTTOM))?)?;
            self.rim_shape.SetStrokeThickness(1.0)?;
        } else {
            self.rim_brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            self.rim_brush.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 })?;
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(0.0, p.rim)?)?;
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(0.5, with(RIM_MID))?)?;
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(1.0, with(RIM_BOTTOM))?)?;
            self.rim_shape.SetStrokeThickness(1.5)?;
        }
        if let Some(a)=self.appearance.get() {
            stops.Clear()?;
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(0.,p.rim)?)?;
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(1.,p.rim)?)?;
            self.rim_shape.SetStrokeThickness(f32::from(a.material.stroke)*self.scale.get())?;
        }
        Ok(())
    }

    fn paint_fringe(&self, w: f32) -> Result<()> {
        let stops = self.fringe_brush.ColorStops()?;
        stops.Clear()?;
        if !self.p.get().liquify || self.fringe_off.get() {
            return Ok(());
        }
        let f = (FRINGE_PX / w.max(1.0)).clamp(0.02, 0.45);
        let red = Color { A: FRINGE_A, R: 255, G: 64, B: 96 };
        let blue = Color { A: FRINGE_A, R: 64, G: 150, B: 255 };
        for (o, c) in [(0.0, red), (f, Color { A: 0, ..red }), (1.0 - f, Color { A: 0, ..blue }), (1.0, blue)] {
            stops.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(o, c)?)?;
        }
        Ok(())
    }

    fn pixel(&self)->Option<crate::material::Appearance>{
        self.appearance.get().filter(|a|a.material.style==nacre_core::material::Style::Pixel)
    }
    fn effective_tier(&self, requested: Tier) -> Tier {
        if self.pixel().is_some() || crate::material::solid_only() || self.appearance.get().is_some_and(|a| a.solid || self.hidden.get()) {
            Tier::Solid
        } else {
            requested
        }
    }
    fn apply_tier(&self, tier: Tier) -> Result<()> {
        let p = self.p.get();
        if let Some(a)=self.pixel().filter(|a| !a.solid && !crate::material::solid_only() && !self.hidden.get()) {
            let rgb=|c:Color| [c.R,c.G,c.B];
            let frame=nacre_core::material::pixel::Frame::new(self.scale.get(),a.material.stroke,!self.detail && a.material.layers.iter().any(Option::is_some),
                rgb(p.solid),rgb(p.rim),[18,18,24]);
            let brush=crate::pixel::brush(&self.comp,frame)?;
            self.glass.SetBrush(&brush)?;
            self.glass.SetIsPixelSnappingEnabled(true)?;
            self.glass.SetShadow(None)?;
            self.tint.SetOpacity(0.)?;
            self.spec.SetOpacity(0.)?;
            self.rim.SetOpacity(0.)?;
            if self.has_grain.replace(false) {self.spec.SetBrush(&self.highlight_brush)?;}
            if let Some(heading)=self.heading.borrow().as_ref() {heading.SetShadow(None)?;}
            self.has_pixel.set(true);
            self.tier.set(Tier::Solid);
            return Ok(());
        }
        if self.has_pixel.replace(false) {
            self.glass.SetIsPixelSnappingEnabled(false)?;
            self.rim.SetOpacity(1.)?;
        }
        let effect = match tier {
            Tier::Full => Some(backdrop_blur_brush(&self.comp, p.blur_sigma, p.saturation)),
            Tier::Light => Some(backdrop_blur_brush(&self.comp, p.blur_sigma * 0.4, p.saturation * 0.8)),
            Tier::Solid => None,
        };
        let (brush, tier): (CompositionBrush, Tier) = match effect {
            Some(Ok(b)) => (b.cast()?, tier),
            _ => (self.comp.CreateColorBrushWithColor(if crate::material::solid_only() && p.solid.A != 0 {
                Color { A:255, ..p.solid }
            } else {p.solid})?.cast()?, Tier::Solid),
        };
        self.glass.SetBrush(&brush)?;
        self.tint.SetOpacity(if tier == Tier::Solid { 0.0 } else { 1.0 })?;
        self.spec.SetOpacity(p.highlight * if tier == Tier::Solid { 0.5 } else { 1.0 })?;
        if let Some(a) = self.appearance.get() {
            self.rim_shape.SetStrokeThickness(f32::from(a.material.stroke) * self.scale.get())?;
            if let Some(layer) = a.material.layers.iter().flatten().next().filter(|_| tier != Tier::Solid && !self.detail) {
                let shadow = self.shadow(layer, a.accent)?;
                self.glass.SetShadow(&shadow)?;
            } else {
                self.glass.SetShadow(None)?;
            }
        } else if self.glass.Shadow().is_ok() {
            self.glass.SetShadow(None)?;
        }
        if let Some(layer) = self.heading.borrow().as_ref() {
            if let Some((a, effect)) = self
                .appearance
                .get()
                .filter(|a| a.material.style == nacre_core::material::Style::Glow && tier != Tier::Solid)
                .and_then(|a| {
                    a.material.layers.into_iter().flatten().find(|l| l.kind == nacre_core::material::LayerKind::Glow).map(|l| (a, l))
                })
            {
                layer.SetShadow(&self.shadow(&effect, a.accent)?)?;
            } else {
                layer.SetShadow(None)?;
            }
        }
        let textured = tier != Tier::Solid
            && self
                .appearance
                .get()
                .is_some_and(|a| a.material.style == nacre_core::material::Style::AcrylicThick && a.material.noise);
        if textured {
            if let Ok(brush) = super::grain(&self.comp) {
                self.spec.SetBrush(&brush)?;
                self.has_grain.set(true);
                self.spec.SetOpacity(0.24)?;
            }
        } else if self.has_grain.replace(false) {
            self.spec.SetBrush(&self.highlight_brush)?;
        }
        self.tier.set(tier);
        Ok(())
    }

    pub fn animate_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, ratio: f32, period_ms: u32) -> Result<()> {
        use windows::Foundation::{PropertyValue, TimeSpan};
        use windows::UI::Composition::CompositionObject;
        use windows_core::HSTRING;
        self.legacy.set(GlassParams{radius,..self.legacy.get()});
        let radius=self.radius(radius);
        let comp = &self.comp;
        // StartAnimation snapshots the template for each target property.
        let a = comp.CreateSpringScalarAnimation()?;
        a.SetDampingRatio(ratio)?;
        a.SetPeriod(TimeSpan { Duration: period_ms as i64 * 10_000 })?;
        let go = |obj: &CompositionObject, prop: &str, v: f32| -> Result<()> {
            a.SetFinalValue(&PropertyValue::CreateSingle(v)?.cast::<windows::Foundation::IReference<f32>>()?)?;
            obj.StartAnimation(&HSTRING::from(prop), &a)
        };
        for v in [&self.glass, &self.tint, &self.spec] {
            let o: CompositionObject = v.cast()?;
            go(&o, "Size.X", w)?;
            go(&o, "Size.Y", h)?;
            go(&o, "Offset.X", x)?;
            go(&o, "Offset.Y", y)?;
        }
        let o: CompositionObject = self.rim.cast()?;
        go(&o, "Size.X", w)?;
        go(&o, "Size.Y", h)?;
        go(&o, "Offset.X", x)?;
        go(&o, "Offset.Y", y)?;
        let g: CompositionObject = self.clip_geo.cast()?;
        go(&g, "Size.X", w)?;
        go(&g, "Size.Y", h)?;
        go(&g, "CornerRadius.X", radius)?;
        go(&g, "CornerRadius.Y", radius)?;
        let r: CompositionObject = self.rim_geo.cast()?;
        go(&r, "Size.X", w - 1.0)?;
        go(&r, "Size.Y", h - 1.0)?;
        go(&r, "CornerRadius.X", (radius - 0.5).max(0.0))?;
        go(&r, "CornerRadius.Y", (radius - 0.5).max(0.0))?;
        let f: CompositionObject = self.fringe_geo.cast()?;
        go(&f, "Size.X", w - 2.0 * FRINGE_INSET)?;
        go(&f, "Size.Y", h - 2.0 * FRINGE_INSET)?;
        go(&f, "CornerRadius.X", (radius - FRINGE_INSET).max(0.0))?;
        go(&f, "CornerRadius.Y", (radius - FRINGE_INSET).max(0.0))?;
        let mut p = self.p.get();
        p.radius = radius;
        self.p.set(p);
        self.paint_rim(w, h)
    }

    pub fn bind_x_width(
        &self,
        make: &dyn Fn(&str) -> Result<windows::UI::Composition::ExpressionAnimation>,
        x_expr: &str,
        w_expr: &str,
    ) -> Result<()> {
        use windows::UI::Composition::CompositionObject;
        use windows_core::HSTRING;
        let (x, w) = if self.pixel().is_some() {
            (make(&format!("Round({x_expr})"))?, make(&format!("Round({w_expr})"))?)
        } else { (make(x_expr)?, make(w_expr)?) };
        let rim_w = make(&format!("({w_expr}) - 1"))?;
        let fringe_w = make(&format!("({w_expr}) - {}", 2.0 * FRINGE_INSET))?;
        for v in [&self.glass, &self.tint, &self.spec] {
            let o: CompositionObject = v.cast()?;
            o.StartAnimation(&HSTRING::from("Offset.X"), &x)?;
            o.StartAnimation(&HSTRING::from("Size.X"), &w)?;
        }
        let o: CompositionObject = self.rim.cast()?;
        o.StartAnimation(&HSTRING::from("Offset.X"), &x)?;
        o.StartAnimation(&HSTRING::from("Size.X"), &w)?;
        let g: CompositionObject = self.clip_geo.cast()?;
        g.StartAnimation(&HSTRING::from("Size.X"), &w)?;
        let r: CompositionObject = self.rim_geo.cast()?;
        r.StartAnimation(&HSTRING::from("Size.X"), &rim_w)?;
        let f: CompositionObject = self.fringe_geo.cast()?;
        f.StartAnimation(&HSTRING::from("Size.X"), &fringe_w)?;
        Ok(())
    }

    pub fn set_fringe(&self, on: bool) -> Result<()> {
        self.fringe_off.set(!on);
        let (w, _) = self.rim_wh.get();
        self.paint_fringe(w)
    }

    pub fn set_radius(&self, r: f32) -> Result<()> {
        self.legacy.set(GlassParams{radius:r,..self.legacy.get()});
        let r=self.radius(r);
        self.clip_geo.SetCornerRadius(Vector2 { X: r, Y: r })?;
        self.rim_geo.SetCornerRadius(Vector2 { X: (r - 0.5).max(0.0), Y: (r - 0.5).max(0.0) })?;
        self.fringe_geo.SetCornerRadius(Vector2 { X: (r - FRINGE_INSET).max(0.0), Y: (r - FRINGE_INSET).max(0.0) })?;
        let mut p = self.p.get();
        if (p.radius - r).abs() > 0.5 {
            p.radius = r;
            self.p.set(p);
            let (w, h) = self.rim_wh.get();
            self.paint_rim(w, h)?;
        }
        Ok(())
    }

    pub fn set_rect(&self, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
        let (x,y,w,h)=if self.pixel().is_some() {(x.round(),y.round(),((x+w).round()-x.round()).max(0.),((y+h).round()-y.round()).max(0.))} else {(x,y,w,h)};
        let size = Vector2 { X: w, Y: h };
        let at = Vector3 { X: x, Y: y, Z: 0.0 };
        for v in [&self.glass, &self.tint, &self.spec] {
            v.SetSize(size)?;
            v.SetOffset(at)?;
        }
        self.rim.SetSize(size)?;
        self.rim.SetOffset(at)?;
        self.clip_geo.SetSize(size)?;
        self.rim_geo.SetSize(Vector2 { X: (w - 1.0).max(0.0), Y: (h - 1.0).max(0.0) })?;
        self.fringe_geo.SetSize(Vector2 { X: (w - 2.0 * FRINGE_INSET).max(0.0), Y: (h - 2.0 * FRINGE_INSET).max(0.0) })?;
        let (ow, oh) = self.rim_wh.get();
        if self.p.get().liquify && ((h - oh).abs() > 0.5 || (w - ow).abs() > 0.5) {
            self.paint_rim(w, h)?;
        }
        Ok(())
    }
}

pub fn add_panel(comp: &Compositor, parent: &ContainerVisual, p: GlassParams) -> Result<()> {
    crate::material::glass_panel(comp, parent, p)?;
    Ok(())
}
