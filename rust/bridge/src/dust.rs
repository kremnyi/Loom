use crate::scroll::ControlRect;
use loom_render::word_dust::native;

#[derive(Default)]
#[repr(C)]
pub struct Emitter {
    rect: ControlRect,
    radius: f64,
    falloff: f64,
    rate: f32,
}

pub fn emitter(width: f64, height: f64) -> Emitter {
    let ([x, y, width_inset, height_inset], rate) = native::word(width, height);
    let (radius, falloff) = native::attractor(width, height);
    Emitter {
        rect: ControlRect { x, y, width: width_inset, height: height_inset },
        radius,
        falloff,
        rate,
    }
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Strip {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    alpha: f64,
}

pub fn strips(band: loom_runtime::display::MaskBand, bounds: Strip, scale: f64, by: f64, from: f64, out: &mut [Strip]) -> usize {
    use loom_render::geometry::Edges;
    let Strip { left, top, right, bottom, .. } = bounds;
    let area = Edges { left, top, right, bottom };
    let mut used = 0;
    loom_render::mask_strips::visit(band, area, scale, [by, from], |Edges { left, top, right, bottom }, alpha| {
        if let Some(slot) = out.get_mut(used) {
            *slot = Strip { left, top, right, bottom, alpha };
            used += 1;
        }
    });
    used
}
