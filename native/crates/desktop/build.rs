//! Gives the executable its icons and its name.
//!
//! `branding/icon.svg` (light theme) and `branding/icon-dark-theme.svg` are the sources: each is rendered here at
//! every size Windows asks for, packed into an icon file with one PNG per size, and compiled with the version
//! information into the executable's resources. The light theme's icon has resource id 1, the one the window toolkit
//! and Explorer load by default; the dark theme's has id 2, which `theme_icon.rs` gives the window and the shortcuts
//! when Windows is dark. The rendered sizes are also left in `OUT_DIR` as `icon-<theme>-<size>.png`, to look at.

use std::path::{Path, PathBuf};

/// The sizes Windows draws an application's icon at, from the shell's lists to the large tiles.
const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let branding = manifest.join("../../../branding");
    let app = branding.join("app.json");
    println!("cargo:rerun-if-changed={}", app.display());
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    // (theme, source, resource id): the order of the ids is the order Windows indexes them in (`<name>.exe,0` and `,1`)
    let icons = [("light", "icon.svg", "1"), ("dark", "icon-dark-theme.svg", "2")];
    let mut built = Vec::new();
    for (theme, source, id) in icons {
        let svg = branding.join(source);
        println!("cargo:rerun-if-changed={}", svg.display());
        let ico = out.join(format!("calque-{theme}.ico"));
        std::fs::write(&ico, pack(&render(&svg, &out, theme))).expect("the icon file is written");
        built.push((ico, id));
    }

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // the product's name, from branding/app.json as everywhere in the crate (branding.rs)
        let identity: serde_json::Value = serde_json::from_slice(&std::fs::read(&app).expect("branding/app.json reads"))
            .expect("branding/app.json is JSON");
        let name = identity["displayName"].as_str().expect("branding/app.json has a displayName");
        let command = identity["commandName"].as_str().expect("branding/app.json has a commandName");
        let mut resource = winresource::WindowsResource::new();
        for (ico, id) in &built {
            resource.set_icon_with_id(ico.to_str().expect("OUT_DIR is valid UTF-8"), id);
        }
        resource
            .set("FileDescription", name)
            .set("ProductName", name)
            .set("InternalName", command)
            .set("OriginalFilename", &format!("{command}.exe"));
        resource.compile().expect("the executable's resources compile (rc.exe of the Windows SDK)");
    }
}

/// The icon at each size, as PNG files' bytes.
fn render(svg: &Path, out: &Path, theme: &str) -> Vec<(u32, Vec<u8>)> {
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
            std::fs::write(out.join(format!("icon-{theme}-{size}.png")), &png).expect("the preview is written");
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
