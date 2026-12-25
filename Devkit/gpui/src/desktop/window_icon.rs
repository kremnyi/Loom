use gpui::Window;
use image::{RgbaImage, imageops};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use safer_ffi::prelude::*;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

#[cfg(target_os = "windows")]
mod win32;
#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "windows")]
use win32 as native;
#[cfg(target_os = "linux")]
use x11 as native;

const BASE_DPI: f32 = 96.;

#[derive(Clone, Copy, PartialEq)]
struct Look {
    change: u64,
    dpi: u32,
}

struct Shown {
    look: Look,
    _icons: native::Icons,
}

thread_local! {
    static CHANGE: Cell<u64> = const { Cell::new(0) };
    static ICON: RefCell<Option<RgbaImage>> = const { RefCell::new(None) };
    static SHOWN: RefCell<HashMap<u32, Shown>> = RefCell::default();
}

pub(super) fn fit(width: u32, height: u32, side: u32) -> Option<(u32, u32, u32, u32)> {
    if width == 0 || height == 0 || side == 0 {
        return None;
    }
    let long = width.max(height) as u64;
    let scaled = |value: u32| ((value as u64 * side as u64 + long / 2) / long).clamp(1, side as u64) as u32;
    let (w, h) = (scaled(width), scaled(height));
    Some((w, h, (side - w) / 2, (side - h) / 2))
}

fn straight([red, green, blue, alpha]: [u8; 4]) -> u32 {
    let full = alpha.max(1) as u32;
    let channel = |value: u8| ((value as u32 * 255 + full / 2) / full).min(255);
    (alpha as u32) << 24 | channel(red) << 16 | channel(green) << 8 | channel(blue)
}

fn square(icon: &RgbaImage, side: u32) -> Option<Vec<u32>> {
    let (width, height, left, top) = fit(icon.width(), icon.height(), side)?;
    let mut pixels = vec![0; side as usize * side as usize];
    for (x, y, pixel) in imageops::resize(icon, width, height, imageops::FilterType::Lanczos3).enumerate_pixels() {
        pixels[(top + y) as usize * side as usize + (left + x) as usize] = straight(pixel.0);
    }
    Some(pixels)
}

pub fn show(pane: u32, window: &Window) {
    let look = Look { change: CHANGE.get(), dpi: (window.scale_factor() * BASE_DPI).round() as u32 };
    if SHOWN.with_borrow(|shown| shown.get(&pane).map_or_else(|| ICON.with_borrow(Option::is_none), |shown| shown.look == look)) {
        return;
    }
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let icons = ICON.with_borrow(|icon| match handle.as_raw() {
        #[cfg(target_os = "windows")]
        RawWindowHandle::Win32(handle) => native::set(handle.hwnd.get() as u64, icon.as_ref(), look.dpi),
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xcb(handle) => native::set(handle.window.get(), icon.as_ref()),
        _ => Default::default(),
    });
    SHOWN.with_borrow_mut(|shown| shown.insert(pane, Shown { look, _icons: icons }));
}

pub fn closed(pane: u32) {
    SHOWN.with_borrow_mut(|shown| shown.remove(&pane));
}

#[ffi_export]
pub fn loom_window_icon_push(width: u32, height: u32, rgba: c_slice::Ref<'_, u8>) {
    let icon = RgbaImage::from_raw(width, height, rgba.to_vec()).filter(|icon| !icon.is_empty());
    ICON.set(icon);
    CHANGE.update(|change| change + 1);
    super::window::loom_host_signal();
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn an_icon_keeps_its_shape_in_the_middle_of_a_square() {
        let icon = RgbaImage::from_pixel(4, 2, Rgba([64, 32, 0, 128]));
        let pixels = square(&icon, 4).unwrap();
        assert_eq!(pixels.iter().map(|pixel| *pixel != 0).collect::<Vec<_>>(), [[false; 4], [true; 4], [true; 4], [false; 4]].concat());
        assert_eq!(pixels[4], 0x8080_4000);
        assert_eq!(square(&icon, 8).unwrap().len(), 64);
        assert!(square(&RgbaImage::new(0, 4), 16).is_none());
    }

    #[test]
    fn colors_are_read_without_their_alpha() {
        assert_eq!(straight([255, 10, 0, 255]), 0xffff_0a00);
        assert_eq!(straight([10, 20, 40, 40]), 0x2840_80ff);
        assert_eq!(straight([200, 0, 0, 100]), 0x64ff_0000);
        assert_eq!(straight([0; 4]), 0);
    }
}
