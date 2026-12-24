use flate2::Compression;
use flate2::write::GzEncoder;
use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest_dir.parent().unwrap();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // The packaging script points PUWDESK_PAYLOAD at the verified release puwdesk.exe, PUWDESK_THEMES at the
    // folder of .pdtheme packs and their .png previews, and PUWDESK_PICTURE at the picture new users find in
    // their list. The payload is a gzip of entries: u32 count, then per file u16 name length, UTF-8 name,
    // u32 size, bytes.
    println!("cargo:rerun-if-env-changed=PUWDESK_PAYLOAD");
    println!("cargo:rerun-if-env-changed=PUWDESK_THEMES");
    println!("cargo:rerun-if-env-changed=PUWDESK_PICTURE");
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    if let Some(exe) = env::var_os("PUWDESK_PAYLOAD").map(PathBuf::from) {
        println!("cargo:rerun-if-changed={}", exe.display());
        files.push((
            "puwdesk.exe".into(),
            fs::read(&exe).expect("read PUWDESK_PAYLOAD"),
        ));
    }
    if let Some(dir) = env::var_os("PUWDESK_THEMES").map(PathBuf::from) {
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut packs: Vec<_> = fs::read_dir(&dir)
            .expect("read PUWDESK_THEMES")
            .map(|entry| entry.expect("theme entry").path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|e| e == "pdtheme" || e == "png")
            })
            .collect();
        packs.sort();
        for pack in packs {
            println!("cargo:rerun-if-changed={}", pack.display());
            let name = pack
                .file_name()
                .unwrap()
                .to_str()
                .expect("theme file name")
                .to_owned();
            files.push((
                format!("themes/{name}"),
                fs::read(&pack).expect("read theme pack"),
            ));
        }
    }
    if let Some(picture) = env::var_os("PUWDESK_PICTURE").map(PathBuf::from) {
        println!("cargo:rerun-if-changed={}", picture.display());
        let name = picture.file_name().unwrap().to_str();
        files.push((
            format!("pictures/{}", name.expect("picture file name")),
            fs::read(&picture).expect("read PUWDESK_PICTURE"),
        ));
    }
    let mut archive = (files.len() as u32).to_le_bytes().to_vec();
    for (name, data) in &files {
        archive.extend((name.len() as u16).to_le_bytes());
        archive.extend(name.as_bytes());
        archive.extend((data.len() as u32).to_le_bytes());
        archive.extend(data);
    }
    let mut encoder = GzEncoder::new(
        File::create(out_dir.join("puwdesk_payload.gz")).expect("create payload file"),
        Compression::best(),
    );
    encoder.write_all(&archive).expect("compress payload");
    encoder.finish().expect("finalize payload");

    println!("cargo:rerun-if-changed=../assets/icon.png");
    println!("cargo:rerun-if-changed=../app.manifest");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let source = image::open(root.join("assets/icon.png"))
        .expect("decode application icon")
        .into_rgba8();
    let mut directory = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16, 24, 32, 48, 64, 128, 256] {
        let pixels =
            image::imageops::resize(&source, size, size, image::imageops::FilterType::Lanczos3);
        let entry = ico::IconImage::from_rgba_data(size, size, pixels.into_raw());
        directory.add_entry(ico::IconDirEntry::encode(&entry).expect("encode icon size"));
    }
    let icon = out_dir.join("puwdesk_setup.ico");
    directory
        .write(File::create(&icon).expect("create icon"))
        .expect("write icon");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon_with_id(icon.to_str().unwrap(), "101");
    resource.set_manifest_file(root.join("app.manifest").to_str().unwrap());
    resource
        .set("CompanyName", "erikpuw")
        .set("ProductName", "puwdesk")
        .set("FileDescription", "puwdesk Setup")
        .set("InternalName", "puwdesk_setup")
        .set("OriginalFilename", "puwdesk_setup.exe");
    resource.compile().expect("embed icon and manifest");
}
