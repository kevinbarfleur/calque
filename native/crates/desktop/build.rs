//! Gives the executable its icon and its name.
//!
//! `branding/icon.svg` is the source: it is rendered here at every size Windows asks for, packed into an icon file
//! with one PNG per size, and compiled with the version information into the executable's resources. The icon has
//! resource id 1, the one the window toolkit loads for the window and the taskbar. The rendered sizes are also left
//! in `OUT_DIR` as `icon-<size>.png`, to look at.

use std::path::{Path, PathBuf};

/// The sizes Windows draws an application's icon at, from the shell's lists to the large tiles.
const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let svg = manifest.join("../../../branding/icon.svg");
    let app = manifest.join("../../../branding/app.json");
    println!("cargo:rerun-if-changed={}", svg.display());
    println!("cargo:rerun-if-changed={}", app.display());
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let ico = out.join("calque.ico");
    let pngs = render(&svg, &out);
    std::fs::write(&ico, pack(&pngs)).expect("the icon file is written");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // the product's name, from branding/app.json as everywhere in the crate (branding.rs)
        let identity: serde_json::Value = serde_json::from_slice(&std::fs::read(&app).expect("branding/app.json reads"))
            .expect("branding/app.json is JSON");
        let name = identity["displayName"].as_str().expect("branding/app.json has a displayName");
        let command = identity["commandName"].as_str().expect("branding/app.json has a commandName");
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon(ico.to_str().expect("OUT_DIR is valid UTF-8"))
            .set("FileDescription", name)
            .set("ProductName", name)
            .set("InternalName", command)
            .set("OriginalFilename", &format!("{command}.exe"));
        resource.compile().expect("the executable's resources compile (rc.exe of the Windows SDK)");
    }
}

/// The icon at each size, as PNG files' bytes.
fn render(svg: &Path, out: &Path) -> Vec<(u32, Vec<u8>)> {
    let data = std::fs::read(svg).unwrap_or_else(|error| panic!("{} cannot be read: {error}", svg.display()));
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default())
        .unwrap_or_else(|error| panic!("{} is not a valid SVG: {error}", svg.display()));
    SIZES
        .iter()
        .map(|&size| {
            let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).expect("a non-empty pixmap");
            let scale = size as f32 / tree.size().width().max(tree.size().height());
            resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
            let png = pixmap.encode_png().expect("the pixmap encodes as PNG");
            std::fs::write(out.join(format!("icon-{size}.png")), &png).expect("the preview is written");
            (size, png)
        })
        .collect()
}

/// An `.ico` file holding each PNG as is (Windows reads PNG entries since Vista).
fn pack(pngs: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let count = u16::try_from(pngs.len()).expect("a few sizes");
    let mut file = Vec::new();
    file.extend_from_slice(&0u16.to_le_bytes()); // reserved
    file.extend_from_slice(&1u16.to_le_bytes()); // an icon, not a cursor
    file.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * u32::from(count);
    for (size, png) in pngs {
        let side = if *size >= 256 { 0 } else { *size as u8 }; // 0 means 256
        file.extend_from_slice(&[side, side, 0, 0]); // width, height, no palette, reserved
        file.extend_from_slice(&1u16.to_le_bytes()); // planes
        file.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        let length = u32::try_from(png.len()).expect("a small image");
        file.extend_from_slice(&length.to_le_bytes());
        file.extend_from_slice(&offset.to_le_bytes());
        offset += length;
    }
    for (_, png) in pngs {
        file.extend_from_slice(png);
    }
    file
}
