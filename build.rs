fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-changed=private/theme.key");
    // The key of the theme packs: 64 hex digits that never leave the author's machine. Without it
    // the app builds and runs, but cannot read the released packs.
    let key = match std::fs::read_to_string(root.join("private/theme.key")) {
        Ok(text) => {
            let text = text.trim();
            assert!(
                text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit()),
                "private/theme.key must hold 64 hex digits"
            );
            (0..32)
                .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap())
                .collect()
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![0; 32],
        Err(e) => panic!("Read private/theme.key: {e}"),
    };
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("theme.key"), key).expect("Write the theme key");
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
