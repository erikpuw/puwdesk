use crate::shortcut::create_shortcut;
use flate2::read::GzDecoder;
use std::fs;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE,
    REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteTreeW, RegSetValueExW,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

pub const APP_NAME: &str = "puwdesk";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_PUBLISHER: &str = "erikpuw";
pub const APP_URL: &str = "https://github.com/erikpuw/puwdesk";
pub const EXE_NAME: &str = "puwdesk.exe";
pub const UNINSTALLER_NAME: &str = "puwdesk_uninstall.exe";
const THEMES_DIR: &str = "themes";
// The picture new users find in their list; the app looks for it under the same name (src/settings.rs).
const PICTURE: &str = "pictures/Saigon.jpg";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PAYLOAD_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/puwdesk_payload.gz"));
const LICENSE_TXT: &str = include_str!("../../LICENSE");
const UNINSTALL_REG_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PuwDesk";
// Same key and value the app's own "Start with Windows" option uses (src/autostart.rs).
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "puwdesk";
const SHORTCUT_NAME: &str = "puwdesk.lnk";
const SHORTCUT_DESC: &str = "puwdesk - Live wallpaper for Windows";

#[derive(Clone, Debug)]
pub struct InstallOptions {
    pub install_dir: PathBuf,
    pub create_start_menu: bool,
    pub create_desktop: bool,
    pub enable_startup: bool,
    pub launch_after: bool,
}

pub fn default_install_dir() -> PathBuf {
    if let Ok(pf) = std::env::var("ProgramFiles") {
        PathBuf::from(pf).join(APP_NAME)
    } else {
        PathBuf::from(r"C:\Program Files\puwdesk")
    }
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elev as *mut TOKEN_ELEVATION).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elev.TokenIsElevated != 0
    }
}

pub fn path_needs_admin(dir: &Path) -> bool {
    let lower = dir.display().to_string().to_ascii_lowercase();
    for env_key in [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "SystemRoot",
        "ProgramData",
    ] {
        if let Ok(root) = std::env::var(env_key) {
            let root_l = root.to_ascii_lowercase();
            if !root_l.is_empty() && (lower == root_l || lower.starts_with(&(root_l + "\\"))) {
                return true;
            }
        }
    }
    false
}

pub fn needs_elevation(opts: &InstallOptions) -> bool {
    path_needs_admin(&opts.install_dir)
}

pub fn relaunch_elevated(args: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Cannot locate installer exe: {e}"))?;
    let exe_h = HSTRING::from(exe.as_os_str());
    let args_h = HSTRING::from(args);
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            &exe_h,
            &args_h,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (r.0 as isize) <= 32 {
        return Err("UAC elevation was cancelled or denied.".into());
    }
    Ok(())
}

pub fn start_menu_shortcut_path(all_users: bool) -> Option<PathBuf> {
    let base = if all_users { "ProgramData" } else { "APPDATA" };
    std::env::var(base).ok().map(|dir| {
        PathBuf::from(dir)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(SHORTCUT_NAME)
    })
}

pub fn desktop_shortcut_path() -> Option<PathBuf> {
    std::env::var("USERPROFILE")
        .ok()
        .map(|home| PathBuf::from(home).join("Desktop").join(SHORTCUT_NAME))
}

/// Files carried in the installer: `puwdesk.exe`, `themes/<name>.pdtheme` with its `.png` preview, and `PICTURE`.
pub struct PayloadFile {
    pub path: String,
    pub data: Vec<u8>,
}

pub fn decompress_payload() -> Result<Vec<PayloadFile>, String> {
    let mut bytes = Vec::new();
    GzDecoder::new(PAYLOAD_GZ)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Decompress payload failed: {e}"))?;
    let files = parse_payload(&bytes)?;
    if !files.iter().any(|f| f.path == EXE_NAME)
        || !files.iter().any(|f| f.path.ends_with(".pdtheme"))
        || !files.iter().any(|f| f.path == PICTURE)
    {
        return Err("Installer payload is incomplete. Build it with scripts/package.ps1.".into());
    }
    Ok(files)
}

pub fn parse_payload(mut bytes: &[u8]) -> Result<Vec<PayloadFile>, String> {
    let mut take = |len: usize| -> Result<&[u8], String> {
        if len > bytes.len() {
            return Err("Installer payload is damaged".into());
        }
        let (head, tail) = bytes.split_at(len);
        bytes = tail;
        Ok(head)
    };
    let count = u32::from_le_bytes(take(4)?.try_into().unwrap());
    let mut files = Vec::new();
    for _ in 0..count {
        let name_len = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
        let path = String::from_utf8(take(name_len)?.to_vec())
            .map_err(|_| "Installer payload is damaged".to_string())?;
        let valid = path == EXE_NAME
            || path == PICTURE
            || path.strip_prefix("themes/").is_some_and(|name| {
                (name.ends_with(".pdtheme") || name.ends_with(".png"))
                    && !name.contains(['/', '\\', ':'])
                    && !name.starts_with('.')
            });
        if !valid {
            return Err(format!("Installer payload has an unexpected file {path}"));
        }
        let size = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
        files.push(PayloadFile {
            path,
            data: take(size)?.to_vec(),
        });
    }
    if !bytes.is_empty() {
        return Err("Installer payload is damaged".into());
    }
    Ok(files)
}

pub fn stop_running_app() {
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snap, &mut entry).is_ok();
        while more {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if name.eq_ignore_ascii_case(EXE_NAME) {
                if let Ok(h) = OpenProcess(
                    PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
                    false,
                    entry.th32ProcessID,
                ) {
                    let _ = TerminateProcess(h, 0);
                    let _ = WaitForSingleObject(h, 3_000);
                    let _ = CloseHandle(h);
                }
            }
            more = Process32NextW(snap, &mut entry).is_ok();
        }
        let _ = CloseHandle(snap);
    }
}

pub fn startup_command(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

fn set_startup(exe: &Path) -> Result<(), String> {
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(RUN_KEY),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if status.is_err() {
        return Err(format!("Cannot open Windows startup key: {status:?}"));
    }
    let res = reg_set_sz(hkey, RUN_VALUE, &startup_command(exe));
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    res
}

fn remove_startup() {
    unsafe {
        let _ = RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(RUN_KEY),
            &HSTRING::from(RUN_VALUE),
        );
    }
}

pub fn perform_install(opts: &InstallOptions) -> Result<PathBuf, String> {
    let files = decompress_payload()?;
    stop_running_app();

    fs::create_dir_all(&opts.install_dir)
        .map_err(|e| format!("Cannot create folder {}: {e}", opts.install_dir.display()))?;

    let target_exe = opts.install_dir.join(EXE_NAME);
    let uninstaller_exe = opts.install_dir.join(UNINSTALLER_NAME);

    // Packs from an older version are replaced wholesale, so none outlive the app they fit.
    let _ = fs::remove_dir_all(opts.install_dir.join(THEMES_DIR));
    for file in &files {
        let target = opts.install_dir.join(&file.path);
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
        }
        fs::write(&target, &file.data)
            .map_err(|e| format!("Cannot write {} (close puwdesk first): {e}", file.path))?;
    }
    let _ = fs::write(opts.install_dir.join("LICENSE.txt"), LICENSE_TXT);

    if let Ok(self_exe) = std::env::current_exe() {
        if self_exe != uninstaller_exe {
            let _ = fs::copy(&self_exe, &uninstaller_exe);
        }
    }

    let system_wide = is_elevated() && path_needs_admin(&opts.install_dir);
    let shortcuts = [
        (
            opts.create_start_menu,
            start_menu_shortcut_path(system_wide),
        ),
        (opts.create_desktop, desktop_shortcut_path()),
    ];
    for (wanted, lnk) in shortcuts {
        if let (true, Some(lnk)) = (wanted, lnk) {
            create_shortcut(&lnk, &target_exe, &opts.install_dir, SHORTCUT_DESC)?;
        }
    }

    let estimated_kb =
        (files.iter().map(|f| f.data.len() as u64).sum::<u64>() / 1024).max(1) as u32;
    let reg_root = if system_wide {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    };
    register_uninstall_entry(
        reg_root,
        &opts.install_dir,
        &target_exe,
        &uninstaller_exe,
        estimated_kb,
    )?;

    if opts.enable_startup {
        set_startup(&target_exe)?;
    } else {
        remove_startup();
    }

    Ok(target_exe)
}

pub fn perform_uninstall(install_dir: &Path) -> Result<(), String> {
    stop_running_app();
    remove_startup();

    for all_users in [false, true] {
        if let Some(lnk) = start_menu_shortcut_path(all_users) {
            let _ = fs::remove_file(lnk);
        }
    }
    if let Some(lnk) = desktop_shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    unregister_uninstall_entry();

    let _ = fs::remove_file(install_dir.join(EXE_NAME));
    let _ = fs::remove_dir_all(install_dir.join(THEMES_DIR));
    remove_picture(install_dir);
    let _ = fs::remove_file(install_dir.join("LICENSE.txt"));

    Ok(())
}

/// Deletes the shipped picture, and its folder unless the user keeps pictures of their own there.
fn remove_picture(install_dir: &Path) {
    let picture = install_dir.join(PICTURE);
    let _ = fs::remove_file(&picture);
    if let Some(folder) = picture.parent() {
        let _ = fs::remove_dir(folder);
    }
}

/// Deletes the uninstaller and the then-empty folder. Call right before this process exits, because Windows
/// keeps a running program's file.
pub fn remove_uninstaller(install_dir: &Path) {
    let uninstaller = install_dir.join(UNINSTALLER_NAME);
    if uninstaller.exists() {
        let cmd = format!(
            "ping 127.0.0.1 -n 2 >nul & del /f /q \"{}\" >nul 2>&1 & rmdir \"{}\" >nul 2>&1",
            uninstaller.display(),
            install_dir.display()
        );
        let _ = Command::new("cmd.exe")
            // `args` would escape the quotes around the paths in a way cmd.exe does not understand.
            .raw_arg(format!("/c {cmd}"))
            .current_dir(std::env::temp_dir())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    } else {
        let _ = fs::remove_dir(install_dir);
    }
}

pub fn launch_installed_app(exe_path: &Path) {
    if is_elevated() && Command::new("explorer.exe").arg(exe_path).spawn().is_ok() {
        return;
    }
    let file = HSTRING::from(exe_path.as_os_str());
    let dir = exe_path
        .parent()
        .map(|d| HSTRING::from(d.as_os_str()))
        .unwrap_or_default();
    unsafe {
        let _ = ShellExecuteW(None, w!("open"), &file, PCWSTR::null(), &dir, SW_SHOWNORMAL);
    }
}

fn reg_set_sz(hkey: HKEY, name: &str, value: &str) -> Result<(), String> {
    let name_h = HSTRING::from(name);
    let bytes: Vec<u8> = value
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    let status = unsafe { RegSetValueExW(hkey, &name_h, None, REG_SZ, Some(&bytes)) };
    if status.is_ok() {
        Ok(())
    } else {
        Err(format!("RegSetValueExW({name}) failed: {status:?}"))
    }
}

fn reg_set_dword(hkey: HKEY, name: &str, value: u32) -> Result<(), String> {
    let name_h = HSTRING::from(name);
    let status =
        unsafe { RegSetValueExW(hkey, &name_h, None, REG_DWORD, Some(&value.to_le_bytes())) };
    if status.is_ok() {
        Ok(())
    } else {
        Err(format!("RegSetValueExW({name}) failed: {status:?}"))
    }
}

fn register_uninstall_entry(
    root: HKEY,
    install_dir: &Path,
    app_exe: &Path,
    uninstaller_exe: &Path,
    estimated_kb: u32,
) -> Result<(), String> {
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            root,
            &HSTRING::from(UNINSTALL_REG_SUBKEY),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if status.is_err() {
        return Err(format!("Cannot register Uninstall entry: {status:?}"));
    }
    let uninstall_cmd = format!("\"{}\" --uninstall", uninstaller_exe.display());
    let res = (|| {
        reg_set_sz(hkey, "DisplayName", APP_NAME)?;
        reg_set_sz(hkey, "DisplayVersion", APP_VERSION)?;
        reg_set_sz(hkey, "Publisher", APP_PUBLISHER)?;
        reg_set_sz(hkey, "URLInfoAbout", APP_URL)?;
        reg_set_sz(hkey, "DisplayIcon", &app_exe.display().to_string())?;
        reg_set_sz(hkey, "InstallLocation", &install_dir.display().to_string())?;
        reg_set_sz(hkey, "UninstallString", &uninstall_cmd)?;
        reg_set_dword(hkey, "EstimatedSize", estimated_kb)?;
        reg_set_dword(hkey, "NoModify", 1)?;
        reg_set_dword(hkey, "NoRepair", 1)?;
        Ok(())
    })();
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    res
}

fn unregister_uninstall_entry() {
    let subkey = HSTRING::from(UNINSTALL_REG_SUBKEY);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &subkey);
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, &subkey);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_the_uninstaller_leaves_no_folder_behind() {
        let dir = std::env::temp_dir().join(format!("puwdesk gỡ thử {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(UNINSTALLER_NAME), b"test").unwrap();
        remove_uninstaller(&dir);
        for _ in 0..80 {
            if !dir.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        fs::remove_dir_all(&dir).unwrap();
        panic!("The cleanup command did not delete the uninstaller");
    }

    #[test]
    fn uninstalling_removes_the_shipped_picture_but_not_the_users_own() {
        let dir = std::env::temp_dir().join(format!("puwdesk-pictures-{}", std::process::id()));
        let pictures = dir.join("pictures");
        fs::create_dir_all(&pictures).unwrap();
        fs::write(dir.join(PICTURE), b"shipped").unwrap();
        fs::write(pictures.join("mine.jpg"), b"mine").unwrap();
        remove_picture(&dir);
        let kept = (
            dir.join(PICTURE).exists(),
            pictures.join("mine.jpg").exists(),
        );
        fs::remove_file(pictures.join("mine.jpg")).unwrap();
        remove_picture(&dir);
        let folder_left = pictures.exists();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((kept, folder_left), ((false, true), false));
    }

    #[test]
    fn startup_command_is_quoted_like_the_app_writes_it() {
        assert_eq!(
            startup_command(Path::new(r"C:\Program Files\puwdesk\puwdesk.exe")),
            r#""C:\Program Files\puwdesk\puwdesk.exe""#
        );
    }

    fn entry(name: &str, data: &[u8]) -> Vec<u8> {
        let mut out = (name.len() as u16).to_le_bytes().to_vec();
        out.extend(name.as_bytes());
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn payload_parses_exe_theme_packs_and_picture_and_rejects_escaping_paths() {
        let mut ok = 4u32.to_le_bytes().to_vec();
        ok.extend(entry("puwdesk.exe", b"MZ"));
        ok.extend(entry("themes/floating-garden.pdtheme", b"PD"));
        ok.extend(entry("themes/floating-garden.png", b"PNG"));
        ok.extend(entry(PICTURE, b"JPG"));
        let files = parse_payload(&ok).unwrap();
        assert_eq!(files[1].path, "themes/floating-garden.pdtheme");
        assert_eq!(files[1].data, b"PD");
        assert_eq!(files[2].path, "themes/floating-garden.png");
        assert_eq!(files[3].path, PICTURE);
        for bad in [
            "themes/../evil.pdtheme",
            "themes/a\\b.pdtheme",
            "other.exe",
            "themes/x.dll",
            "pictures/../evil.jpg",
            "pictures/other.jpg",
        ] {
            let mut data = 1u32.to_le_bytes().to_vec();
            data.extend(entry(bad, b"x"));
            assert!(parse_payload(&data).is_err(), "{bad}");
        }
        assert!(parse_payload(&ok[..ok.len() - 1]).is_err());
    }

    #[test]
    fn path_needs_admin_detects_program_files_only() {
        assert!(path_needs_admin(Path::new(r"C:\Program Files\puwdesk")));
        assert!(!path_needs_admin(Path::new(r"D:\Apps\puwdesk")));
    }
}
