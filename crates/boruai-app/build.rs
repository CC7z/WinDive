use std::path::PathBuf;

fn main() {
    let source = "../../assets/logo.png";
    println!("cargo:rerun-if-changed={source}");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let logo = image::open(source).unwrap().thumbnail(256, 256).into_rgba8();
    std::fs::write(out.join("logo.rgba"), logo.as_raw()).unwrap();
    // Downsample once, outside the panel's animation loop.
    let wolf_path = "../../assets/boru-kurt.png";
    println!("cargo:rerun-if-changed={wolf_path}");
    let wolf = image::open(wolf_path).expect("BörüAI wolf icon");
    for side in [32, 64, 128] {
        wolf.thumbnail(side, side).save(out.join(format!("wolf-{side}.png"))).unwrap();
    }
    // Build scripts run on the host, even when targeting Windows from Linux.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        windows_resources(&wolf.thumbnail(256, 256).into_rgba8(), &out);
    }
}

fn windows_resources(logo: &image::RgbaImage, out: &std::path::Path) {
    let ico = out.join("boruai.ico");
    logo.save(&ico).unwrap();
    winresource::WindowsResource::new()
        .set_icon(ico.to_str().unwrap())
        .set("ProductName", "BörüAI")
        .set("FileDescription", "BörüAI")
        .compile().unwrap();
}
