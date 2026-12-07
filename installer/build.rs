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

    // The packaging script points PUWDESK_PAYLOAD at the verified release puwdesk.exe.
    println!("cargo:rerun-if-env-changed=PUWDESK_PAYLOAD");
    let payload = env::var_os("PUWDESK_PAYLOAD").map(PathBuf::from);
    let mut encoder = GzEncoder::new(
        File::create(out_dir.join("puwdesk_payload.gz")).expect("create payload file"),
        Compression::best(),
    );
    if let Some(exe) = payload {
        println!("cargo:rerun-if-changed={}", exe.display());
        let bytes = fs::read(&exe).expect("read PUWDESK_PAYLOAD");
        encoder.write_all(&bytes).expect("compress payload");
    }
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
