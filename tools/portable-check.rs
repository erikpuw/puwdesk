fn main() -> std::process::ExitCode {
    match check() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Portable check failed: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn check() -> Result<(), String> {
    let file = std::env::args_os()
        .nth(1)
        .ok_or("Usage: portable-check <executable>")?;
    let b = std::fs::read(&file).map_err(|e| e.to_string())?;
    let names = puwdesk::portable::imports(&b)?;
    let system_directory = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").ok_or("SystemRoot is unavailable")?,
    )
    .join("System32");
    for dll in &names {
        if puwdesk::portable::is_vc_runtime(dll) {
            return Err(format!("VC runtime import: {dll}"));
        }
        if !system_directory.join(dll).is_file()
            && !dll.to_ascii_lowercase().starts_with("api-ms-win-")
            && !dll.to_ascii_lowercase().starts_with("ext-ms-win-")
        {
            return Err(format!("Non-system DLL dependency: {dll}"));
        }
    }
    println!(
        "PASS: {} normal/delay DLL imports; no VC runtime imports. Clean-Windows runtime smoke test still required.",
        names.len()
    );
    for dll in names {
        println!("  {dll}");
    }
    Ok(())
}
