//! Renders the app icon: `assets/icon/icon.svg` (and `icon-small.svg` for 16 and 32 px)
//! into `assets/icon/AppIcon.icns` through `iconutil`, plus `icon-256.png` for the
//! window icon. Run with `cargo icon`; the outputs are committed.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use resvg::{tiny_skia, usvg};

/// `(file name in the iconset, pixel size)`.
const SIZES: [(&str, u32); 10] = [
    ("icon_16x16", 16),
    ("icon_16x16@2x", 32),
    ("icon_32x32", 32),
    ("icon_32x32@2x", 64),
    ("icon_128x128", 128),
    ("icon_128x128@2x", 256),
    ("icon_256x256", 256),
    ("icon_256x256@2x", 512),
    ("icon_512x512", 512),
    ("icon_512x512@2x", 1024),
];

/// Sizes at or below this use the simplified drawing.
const SMALL: u32 = 32;

fn load(path: &Path) -> Result<usvg::Tree> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    usvg::Tree::from_data(&data, &usvg::Options::default())
        .with_context(|| format!("parsing {}", path.display()))
}

fn render(tree: &usvg::Tree, size: u32) -> Result<Vec<u8>> {
    let mut pixmap = tiny_skia::Pixmap::new(size, size).context("empty pixmap")?;
    let scale = size as f32 / tree.size().width();
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().context("encoding png")
}

fn main() -> Result<()> {
    let dir =
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/icon")).canonicalize()?;
    let big = load(&dir.join("icon.svg"))?;
    let small = load(&dir.join("icon-small.svg"))?;

    let iconset = std::env::temp_dir().join(format!("bass-gym-{}.iconset", std::process::id()));
    std::fs::create_dir_all(&iconset)?;
    for (name, size) in SIZES {
        let tree = if size <= SMALL { &small } else { &big };
        std::fs::write(iconset.join(format!("{name}.png")), render(tree, size)?)?;
    }
    std::fs::write(dir.join("icon-256.png"), render(&big, 256)?)?;

    let icns = dir.join("AppIcon.icns");
    let status = Command::new("iconutil")
        .args(["-c", "icns", "-o"])
        .arg(&icns)
        .arg(&iconset)
        .status()
        .context("running iconutil (macOS only)")?;
    let _ = std::fs::remove_dir_all(&iconset);
    if !status.success() {
        bail!("iconutil failed: {status}");
    }
    println!("wrote {} and icon-256.png", icns.display());
    Ok(())
}
