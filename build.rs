#[path = "src/themes/floating_garden/build_assets.rs"]
mod floating_garden_assets;

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    floating_garden_assets::build(&root, &output);
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/icon.png");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let source = image::open(root.join("assets/icon.png"))
            .expect("Decode application icon")
            .into_rgba8();
        assert_eq!(
            source.width(),
            source.height(),
            "Application icon must be square"
        );
        let mut directory = ico::IconDir::new(ico::ResourceType::Icon);
        for size in [16, 24, 32, 48, 64, 128, 256] {
            let pixels =
                image::imageops::resize(&source, size, size, image::imageops::FilterType::Lanczos3);
            let entry = ico::IconImage::from_rgba_data(size, size, pixels.into_raw());
            directory.add_entry(ico::IconDirEntry::encode(&entry).expect("Encode icon size"));
        }
        let icon =
            std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("puwdesk.ico");
        directory
            .write(std::fs::File::create(&icon).expect("Create build icon"))
            .expect("Write icon");
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon_with_id(icon.to_str().unwrap(), "101");
        resource.set_manifest_file("app.manifest");
        resource
            .set("ProductName", "puwdesk")
            .set("FileDescription", "puwdesk")
            .set("OriginalFilename", "puwdesk.exe");
        resource.compile().expect("Embed icon and Windows manifest");
    }
}
