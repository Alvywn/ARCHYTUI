//! Small, pixel-aligned nine-grid source. Its corners are copied at native
//! resolution; only uniform edge strips and the opaque centre stretch.
use super::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    stroke: u32,
    step: u32,
    shadow: u32,
    pub fill: Rgb,
    pub edge: Rgb,
    pub shade: Rgb,
}

impl Frame {
    pub fn new(scale: f32, stroke: u8, shadow: bool, fill: Rgb, edge: Rgb, shade: Rgb) -> Self {
        let scale = if scale.is_finite() {
            scale.clamp(0.5, 8.)
        } else {
            1.
        };
        let px = |dip: u8| (f32::from(dip) * scale).round().max(1.) as u32;
        let stroke = px(stroke.clamp(2, 4));
        Self {
            stroke,
            step: px(2),
            shadow: if shadow { px(3) } else { 0 },
            fill,
            edge,
            shade,
        }
    }
    pub fn inset(self) -> u32 {
        2 * self.step + self.stroke + self.shadow
    }
    pub fn side(self) -> u32 {
        2 * self.inset() + 1
    }

    fn inside(self, x: i32, y: i32, inset: i32) -> bool {
        let end = (self.side() - self.shadow) as i32 - inset;
        let dx = (x - inset).min(end - 1 - x);
        let dy = (y - inset).min(end - 1 - y);
        let step = self.step as i32;
        dx >= 0 && dy >= 0 && ((dx >= step && dy >= step) || dx >= 2 * step || dy >= 2 * step)
    }
    pub fn bgra(self) -> Vec<u8> {
        let side = self.side() as i32;
        let mut bytes = Vec::with_capacity((side * side * 4) as usize);
        let bevel = super::mix(self.fill, self.edge, 76);
        let bevel_px = (self.step / 2).max(1) as i32;
        for y in 0..side {
            for x in 0..side {
                let rgb = if self.inside(x, y, self.stroke as i32) {
                    // A one-step top/left bevel follows the stepped corner at every DPI.
                    let lit = !self.inside(x - bevel_px, y - bevel_px, self.stroke as i32);
                    Some(if lit { bevel } else { self.fill })
                } else if self.inside(x, y, 0) {
                    Some(self.edge)
                } else if self.inside(x - self.shadow as i32, y - self.shadow as i32, 0) {
                    Some(self.shade)
                } else {
                    None
                };
                bytes.extend_from_slice(&rgb.map_or([0; 4], |[r, g, b]| [b, g, r, 255]));
            }
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dpi_scales_keep_hard_edges_and_two_corner_steps() {
        for (scale, stroke, step) in [(1., 3, 2), (1.25, 4, 3), (1.5, 5, 3)] {
            let f = Frame::new(scale, 3, true, [1; 3], [201; 3], [3; 3]);
            assert_eq!((f.stroke, f.step), (stroke, step));
            let image = f.bgra();
            let pixel = |x: u32, y: u32| image[((y * f.side() + x) * 4) as usize..][..4].to_vec();
            assert_eq!(pixel(0, 0), [0; 4]);
            assert_eq!(pixel(step, step), [201, 201, 201, 255]);
            assert_eq!(pixel(2 * step, 0), [201, 201, 201, 255]);
            assert_eq!(pixel(f.inset(), stroke - 1), [201, 201, 201, 255]);
            assert_eq!(pixel(f.inset(), stroke), [61, 61, 61, 255]);
            assert_eq!(pixel(f.inset(), f.inset()), [1, 1, 1, 255]);
            assert_eq!(pixel(f.inset(), f.side() - 1), [3, 3, 3, 255]);
        }
    }
    #[test]
    fn invalid_sizes_have_bounded_storage() {
        for scale in [f32::NAN, f32::INFINITY, -10., f32::MAX] {
            let f = Frame::new(scale, 255, false, [0; 3], [1; 3], [2; 3]);
            assert!(f.side() <= 129);
            assert_eq!(f.bgra().len(), (f.side() * f.side() * 4) as usize);
        }
    }
}
