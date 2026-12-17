use image::{ExtendedColorType, codecs::ico::{IcoEncoder, IcoFrame}};
use resvg::{tiny_skia::{Color, Pixmap, Transform}, usvg};
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=assets/fontawesome/screens.svg");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let tree = usvg::Tree::from_data(include_bytes!("assets/fontawesome/screens.svg"), &usvg::Options::default()).unwrap();
    let mut icons = Vec::new();
    for side in [16, 24, 32, 48, 64, 128, 256] {
        let mut pixmap = Pixmap::new(side, side).unwrap();
        pixmap.fill(Color::BLACK);
        let padding = side as f32 / 8.;
        let scale = (side as f32 - padding * 2.) / tree.size().width();
        resvg::render(&tree, Transform::from_scale(scale, scale).post_translate(padding, padding), &mut pixmap.as_mut());
        icons.push(IcoFrame::as_png(pixmap.data(), side, side, ExtendedColorType::Rgba8).unwrap());
    }
    let icon = out.join("WinPlay.ico");
    IcoEncoder::new(fs::File::create(&icon).unwrap()).encode_images(&icons).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let version_parts = format!("{},{},{},0", env!("CARGO_PKG_VERSION_MAJOR"), env!("CARGO_PKG_VERSION_MINOR"), env!("CARGO_PKG_VERSION_PATCH"));
    let icon_path = icon.to_string_lossy().replace('\\', "/");
    let rc = out.join("WinPlay.rc");
    fs::write(&rc, format!(r#"
1 ICON "{icon_path}"
1 VERSIONINFO
FILEVERSION {version_parts}
PRODUCTVERSION {version_parts}
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "WinPlay\0"
            VALUE "FileVersion", "{version}\0"
            VALUE "ProductName", "WinPlay\0"
            VALUE "ProductVersion", "{version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#)).unwrap();
    embed_resource::compile(rc, embed_resource::NONE).manifest_required().unwrap();
}
