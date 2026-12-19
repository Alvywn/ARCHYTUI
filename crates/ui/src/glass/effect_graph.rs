use std::cell::RefCell;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL};
use windows::Win32::Graphics::Direct2D::{CLSID_D2D1GaussianBlur, CLSID_D2D1Saturation};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
};
use windows::UI::Composition::{
    CompositionEffectBrush, CompositionEffectFactory, CompositionEffectSourceParameter, Compositor,
};
use windows_core::{implement, Interface, Result, GUID, HSTRING, PCWSTR};

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct D2dEffect {
    name: RefCell<HSTRING>,
    id: GUID,
    props: Vec<IPropertyValue>,
    sources: Vec<IGraphicsEffectSource>,
}

impl D2dEffect {
    fn make(id: GUID, props: Vec<IPropertyValue>, sources: Vec<IGraphicsEffectSource>) -> IGraphicsEffect {
        D2dEffect { name: RefCell::new(HSTRING::new()), id, props, sources }.into()
    }
}

impl IGraphicsEffectSource_Impl for D2dEffect_Impl {}

impl IGraphicsEffect_Impl for D2dEffect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.borrow().clone())
    }
    fn SetName(&self, name: &HSTRING) -> Result<()> {
        *self.name.borrow_mut() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for D2dEffect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.props.len() as u32)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        self.props.get(i as usize).cloned().ok_or(E_INVALIDARG.into())
    }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> {
        self.sources.get(i as usize).cloned().ok_or(E_INVALIDARG.into())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(self.sources.len() as u32)
    }
}

fn prop_f32(v: f32) -> Result<IPropertyValue> {
    PropertyValue::CreateSingle(v)?.cast()
}
fn prop_u32(v: u32) -> Result<IPropertyValue> {
    PropertyValue::CreateUInt32(v)?.cast()
}
const BACKDROP: &str = "backdrop";

struct BlurFactory {
    owner: Compositor,
    sigma: f32,
    saturation: f32,
    factory: CompositionEffectFactory,
}

thread_local! {
    static BLUR_FACTORIES: RefCell<std::collections::VecDeque<BlurFactory>> =
        const { RefCell::new(std::collections::VecDeque::new()) };
}

fn blur_factory(comp: &Compositor, sigma: f32, saturation: f32) -> Result<CompositionEffectFactory> {
    if let Some(factory) = BLUR_FACTORIES.with_borrow(|cache| {
        cache.iter().find(|entry| entry.owner == *comp && entry.sigma == sigma && entry.saturation == saturation)
            .map(|entry| entry.factory.clone())
    }) {
        return Ok(factory);
    }
    let source: IGraphicsEffectSource = CompositionEffectSourceParameter::Create(&HSTRING::from(BACKDROP))?.cast()?;
    let blur = D2dEffect::make(CLSID_D2D1GaussianBlur, vec![prop_f32(sigma)?, prop_u32(0)?, prop_u32(1)?], vec![source]);
    let sat = D2dEffect::make(CLSID_D2D1Saturation, vec![prop_f32(saturation)?], vec![blur.cast()?]);
    let factory = comp.CreateEffectFactory(&sat)?;
    BLUR_FACTORIES.with_borrow_mut(|cache| {
        if cache.len() == 8 {
            cache.pop_front();
        }
        cache.push_back(BlurFactory { owner: comp.clone(), sigma, saturation, factory: factory.clone() });
    });
    Ok(factory)
}

pub fn backdrop_blur_brush(comp: &Compositor, blur_sigma: f32, saturation: f32) -> Result<CompositionEffectBrush> {
    let factory = blur_factory(comp, blur_sigma.clamp(0.5, 100.0), saturation.clamp(0.0, 2.0))?;
    let brush = factory.CreateBrush()?;
    brush.SetSourceParameter(&HSTRING::from(BACKDROP), &comp.CreateBackdropBrush()?)?;
    Ok(brush)
}

/// The graphics effect repeats a single native-size tile at both edges.
pub(super) fn tiled_grain(comp: &Compositor) -> Result<CompositionEffectBrush> {
    use nacre_core::material::{acrylic_grain, NOISE_SIDE};
    use windows::Win32::Graphics::Direct2D::{CLSID_D2D1Border,D2D1_BORDER_EDGE_MODE_WRAP};
    use windows::UI::Composition::CompositionStretch;
    let gfx=crate::gfx::Gfx::shared(comp)?;
    let surface=gfx.surface_from_bgra(NOISE_SIDE as u32,NOISE_SIDE as u32,&acrylic_grain())?;
    let tile=comp.CreateSurfaceBrushWithSurface(&surface)?;
    tile.SetStretch(CompositionStretch::None)?;
    tile.SetHorizontalAlignmentRatio(0.)?;
    tile.SetVerticalAlignmentRatio(0.)?;
    let name=HSTRING::from("grain");
    let source=CompositionEffectSourceParameter::Create(&name)?.cast()?;
    let wrap=prop_u32(D2D1_BORDER_EDGE_MODE_WRAP.0 as u32)?;
    let border=D2dEffect::make(CLSID_D2D1Border,vec![wrap.clone(),wrap],vec![source]);
    let brush=comp.CreateEffectFactory(&border)?.CreateBrush()?;
    brush.SetSourceParameter(&name,&tile)?;
    Ok(brush)
}
