//! `pack-theme [--art <dir>] [--out <file>]`
//!
//! Writes the Floating Garden pack and the preview picture shown in settings. By default it lands in `themes/` beside this tool's own
//! executable, which is the same folder `cargo run` starts puwdesk.exe from.

use std::path::PathBuf;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pack-theme: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut art = puwdesk_pack::art_dir();
    let mut out = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--art" => art = PathBuf::from(args.next().ok_or("--art needs a folder")?),
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a file")?)),
            other => return Err(format!("Unknown argument {other}")),
        }
    }
    let out = match out {
        Some(out) => out,
        None => std::env::current_exe()
            .map_err(|e| e.to_string())?
            .parent()
            .ok_or("Cannot locate the tool folder")?
            .join("themes")
            .join(format!(
                "{}.{}",
                puwdesk::themes::floating_garden::PACK,
                puwdesk::theme_pack::EXTENSION
            )),
    };
    let built = puwdesk_pack::build(&art)?;
    let bytes = built.pack.encode()?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("Pack: {} ({} KB)", out.display(), bytes.len() / 1024);
    let picture = out.with_extension("png");
    puwdesk_pack::preview(&art)?
        .save(&picture)
        .map_err(|e| format!("{}: {e}", picture.display()))?;

    // The app embeds the hit masks from its source tree; keep them in step with the art.
    let masks = puwdesk_pack::workspace().join("src/themes/floating_garden");
    for (file, data) in [
        ("loot-mask.bin", &built.loot.masks),
        ("tree-mask.bin", &built.loot.tree_mask),
    ] {
        let path = masks.join(file);
        if std::fs::read(&path).ok().as_ref() != Some(data) {
            std::fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("Updated {} (rebuild puwdesk and commit it)", path.display());
        }
    }
    Ok(())
}
