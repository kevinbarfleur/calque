//! `ui.screenshot`: the window's own pixels, read while other windows cover it.
//!
//! On Windows the capture asks the compositor for the window's content
//! (`PrintWindow` with `PW_RENDERFULLCONTENT`), which includes what the
//! framework draws through DirectComposition and does not read the screen:
//! a covered window captures as itself, and no other application's pixels
//! can leak into it. The window must not be minimized.
//!
//! The translucent backdrop is the one thing a capture does not show as a
//! person sees it. The compositor blurs what lies behind the window only on
//! screen; in a capture, the areas the application leaves translucent (the
//! sidebar) hold the application's own tint over a near-black ground, so
//! they look darker than on screen: in the dark scheme the sidebar reads
//! about `#0E0E10` (measured by the live test). Everything the application
//! paints opaque is exact: the dark surface reads `#131316`.

use super::native::Hwnd;
use std::io;

/// An image in 8-bit RGBA, rows top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    /// The part of the image inside a rectangle in device pixels, clamped
    /// to the image; `None` when nothing of it is inside.
    pub fn crop(&self, x: i64, y: i64, width: i64, height: i64) -> Option<Image> {
        let left = x.clamp(0, self.width as i64) as u32;
        let top = y.clamp(0, self.height as i64) as u32;
        let right = (x + width).clamp(0, self.width as i64) as u32;
        let bottom = (y + height).clamp(0, self.height as i64) as u32;
        if right <= left || bottom <= top {
            return None;
        }
        let row = |line: u32| {
            let start = ((line * self.width + left) * 4) as usize;
            &self.rgba[start..start + ((right - left) * 4) as usize]
        };
        Some(Image {
            width: right - left,
            height: bottom - top,
            rgba: (top..bottom).flat_map(row).copied().collect(),
        })
    }

    pub fn png(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(io::Error::other)?;
        writer
            .write_image_data(&self.rgba)
            .map_err(io::Error::other)?;
        writer.finish().map_err(io::Error::other)?;
        Ok(bytes)
    }
}

/// The window's content area, as the compositor has it.
#[cfg(windows)]
pub fn window(window: Hwnd) -> io::Result<Image> {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::Storage::Xps::{PW_CLIENTONLY, PrintWindow};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, PW_RENDERFULLCONTENT};

    let handle = window.0 as HWND;
    let mut client = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: a plain query; a destroyed window makes it fail.
    if unsafe { GetClientRect(handle, &mut client) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let (width, height) = (client.right - client.left, client.bottom - client.top);
    if width <= 0 || height <= 0 {
        return Err(io::Error::other(
            "the window has no content area (is it minimized?)",
        ));
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // Negative: rows top to bottom.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            // SAFETY: the remaining fields are plain numbers, zero is valid.
            ..unsafe { std::mem::zeroed() }
        },
        // SAFETY: a plain colour table entry, unused for 32-bit images.
        bmiColors: unsafe { std::mem::zeroed() },
    };
    // SAFETY: every object created here is released before returning; the
    // pixel pointer is valid while the bitmap lives and covers
    // `width * height` 32-bit pixels, as the header above describes.
    unsafe {
        let window_dc = GetDC(handle);
        if window_dc.is_null() {
            return Err(io::Error::last_os_error());
        }
        let memory_dc = CreateCompatibleDC(window_dc);
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            window_dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        let result = if memory_dc.is_null() || bitmap.is_null() || bits.is_null() {
            Err(io::Error::last_os_error())
        } else {
            let previous = SelectObject(memory_dc, bitmap);
            let printed = PrintWindow(handle, memory_dc, PW_CLIENTONLY | PW_RENDERFULLCONTENT);
            SelectObject(memory_dc, previous);
            if printed == 0 {
                Err(io::Error::other("the compositor did not render the window"))
            } else {
                let length = (width * height * 4) as usize;
                let bgra = std::slice::from_raw_parts(bits as *const u8, length);
                Ok(from_bgra(width as u32, height as u32, bgra))
            }
        };
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !memory_dc.is_null() {
            DeleteDC(memory_dc);
        }
        ReleaseDC(handle, window_dc);
        result
    }
}

#[cfg(not(windows))]
pub fn window(_: Hwnd) -> io::Result<Image> {
    Err(io::ErrorKind::Unsupported.into())
}

impl Image {
    /// Lays `other` over this image with its top left corner at `x`, `y`,
    /// clipped to this image.
    pub fn paste(&mut self, other: &Image, x: i64, y: i64) {
        for row in 0..other.height as i64 {
            let target_y = y + row;
            if target_y < 0 || target_y >= self.height as i64 {
                continue;
            }
            let from_x = (-x).clamp(0, other.width as i64);
            let to_x = (self.width as i64 - x).clamp(0, other.width as i64);
            if to_x <= from_x {
                continue;
            }
            let source = ((row * other.width as i64 + from_x) * 4) as usize;
            let target = ((target_y * self.width as i64 + x + from_x) * 4) as usize;
            let length = ((to_x - from_x) * 4) as usize;
            self.rgba[target..target + length]
                .copy_from_slice(&other.rgba[source..source + length]);
        }
    }
}

/// The window's content area with the game Live shows over it (`game`,
/// Godot's owned window): the system draws that window apart, so a capture
/// of this one alone would show the empty area under the game.
#[cfg(windows)]
pub fn window_with_game(window: Hwnd, game: Option<Hwnd>) -> io::Result<Image> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    let mut image = self::window(window)?;
    let Some(game) = game else {
        return Ok(image);
    };
    // The game is pasted where it stands over the window; a game that
    // cannot be captured leaves the window's own pixels.
    if let Ok(picture) = self::window(game) {
        let mut host = POINT { x: 0, y: 0 };
        let mut over = POINT { x: 0, y: 0 };
        // SAFETY: plain queries on two windows of this session.
        let placed = unsafe {
            ClientToScreen(window.0 as _, &mut host) != 0
                && ClientToScreen(game.0 as _, &mut over) != 0
        };
        if placed {
            image.paste(&picture, (over.x - host.x) as i64, (over.y - host.y) as i64);
        }
    }
    Ok(image)
}

#[cfg(not(windows))]
pub fn window_with_game(window: Hwnd, _game: Option<Hwnd>) -> io::Result<Image> {
    self::window(window)
}

/// Converts the compositor's BGRA rows to opaque RGBA: the alpha it leaves
/// describes the window's translucency, not what the capture shows.
fn from_bgra(width: u32, height: u32, bgra: &[u8]) -> Image {
    let mut rgba = Vec::with_capacity(bgra.len());
    let (pixels, _) = bgra.as_chunks::<4>();
    for &[blue, green, red, _] in pixels {
        rgba.extend_from_slice(&[red, green, blue, 255]);
    }
    Image {
        width,
        height,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::{Image, from_bgra};

    fn gradient(width: u32, height: u32) -> Image {
        let rgba = (0..height)
            .flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, 0, 255]))
            .collect();
        Image {
            width,
            height,
            rgba,
        }
    }

    #[test]
    fn a_pasted_image_lands_where_it_stands_and_is_clipped() {
        let mut image = gradient(10, 8);
        let white = Image {
            width: 4,
            height: 3,
            rgba: vec![255; 4 * 3 * 4],
        };
        image.paste(&white, 8, -1);
        let at = |image: &Image, x: u32, y: u32| {
            let i = ((y * image.width + x) * 4) as usize;
            [image.rgba[i], image.rgba[i + 1]]
        };
        assert_eq!(at(&image, 8, 0), [255, 255]);
        assert_eq!(at(&image, 9, 1), [255, 255]);
        assert_eq!(at(&image, 9, 2), [9, 2], "below the pasted rows");
        assert_eq!(at(&image, 7, 0), [7, 0], "left of the pasted columns");
        assert_eq!(image.rgba.len(), 10 * 8 * 4);
    }

    #[test]
    fn a_crop_keeps_the_pixels_inside_the_rectangle() {
        let image = gradient(10, 8);
        let part = image.crop(2, 3, 4, 2).unwrap();
        assert_eq!((part.width, part.height), (4, 2));
        assert_eq!(&part.rgba[..4], &[2, 3, 0, 255]);
        assert_eq!(&part.rgba[part.rgba.len() - 4..], &[5, 4, 0, 255]);
        // Clamped to the image, and empty outside it.
        assert_eq!(image.crop(-5, -5, 7, 7).unwrap().width, 2);
        assert_eq!(image.crop(8, 6, 10, 10).unwrap().height, 2);
        assert!(image.crop(20, 0, 5, 5).is_none());
    }

    #[test]
    fn the_png_reads_back_as_the_same_pixels() {
        let image = gradient(5, 3);
        let bytes = image.png().unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (5, 3));
        assert_eq!(pixels, image.rgba);
    }

    #[test]
    fn compositor_pixels_become_opaque_rgba() {
        let image = from_bgra(1, 1, &[10, 20, 30, 0]);
        assert_eq!(image.rgba, [30, 20, 10, 255]);
    }
}
