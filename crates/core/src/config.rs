use nba_win32_ffi as win;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static PE_HOOK_EXTENSIONS_ENABLED: AtomicBool = AtomicBool::new(true);
static PE_HOOK_EXTENSIONS_PENDING: AtomicBool = AtomicBool::new(true);

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleFileNameW(hmodule: usize, lpfilename: *mut u16, nsize: u32) -> u32;
}

pub fn ini_path() -> PathBuf {
    if let Some(p) = win::slam::mod_ini() {
        return p;
    }
    let hmod = crate::self_module_handle();
    if hmod != 0 {
        let mut buf = [0u16; 520];
        let len = unsafe { GetModuleFileNameW(hmod, buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if len > 0 && len < buf.len() {
            let s = String::from_utf16_lossy(&buf[..len]);
            let p = PathBuf::from(s);
            if let Some(dir) = p.parent() {
                // If already inside scripts/menu_hook_core/, keep .ini next to .asi;
                // otherwise place it in <scripts>/menu_hook_core/menu_hook_core.ini!
                if dir.file_name().and_then(|n| n.to_str()).map(|n| n.eq_ignore_ascii_case("menu_hook_core")).unwrap_or(false) {
                    return dir.join("menu_hook_core.ini");
                }
                return dir.join("menu_hook_core").join("menu_hook_core.ini");
            }
        }
    }
    PathBuf::from("scripts\\menu_hook_core\\menu_hook_core.ini")
}

pub fn pe_hook_extensions_enabled() -> bool {
    PE_HOOK_EXTENSIONS_ENABLED.load(Ordering::Acquire)
}

pub fn pe_hook_extensions_pending() -> bool {
    PE_HOOK_EXTENSIONS_PENDING.load(Ordering::Acquire)
}

pub fn set_pe_hook_extensions_pending(enabled: bool) {
    PE_HOOK_EXTENSIONS_PENDING.store(enabled, Ordering::Release);
}

pub fn commit_pending_config() -> bool {
    let on = PE_HOOK_EXTENSIONS_PENDING.load(Ordering::Acquire);
    PE_HOOK_EXTENSIONS_ENABLED.store(on, Ordering::Release);
    save_config();
    on
}

pub fn discard_pending_config() {
    let saved = PE_HOOK_EXTENSIONS_ENABLED.load(Ordering::Acquire);
    PE_HOOK_EXTENSIONS_PENDING.store(saved, Ordering::Release);
}

pub fn load_config() {
    let path = ini_path();
    match std::fs::read_to_string(&path) {
        Ok(contents) => {
            for line in contents.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') || trimmed.starts_with('[') {
                    continue;
                }
                if let Some((k, v)) = trimmed.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("EnablePlayerEditorHookExtensions") {
                        let val = v.trim();
                        let on = val == "1" || val.eq_ignore_ascii_case("true") || val.eq_ignore_ascii_case("on");
                        PE_HOOK_EXTENSIONS_ENABLED.store(on, Ordering::Release);
                        PE_HOOK_EXTENSIONS_PENDING.store(on, Ordering::Release);
                    }
                }
            }
            let _ = win::scoreboard_log(
                "menu_hook_core",
                &format!(
                    "Loaded config from {:?}: EnablePlayerEditorHookExtensions={}",
                    path,
                    pe_hook_extensions_enabled()
                ),
            );
        }
        Err(_) => {
            save_config();
        }
    }
}

pub fn save_config() {
    let path = ini_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let val = if pe_hook_extensions_enabled() { 1 } else { 0 };
    let text = format!(
        "[General]\r\nEnablePlayerEditorHookExtensions={}\r\n",
        val
    );
    let _ = std::fs::write(&path, text);
    let _ = win::scoreboard_log(
        "menu_hook_core",
        &format!(
            "Saved config to {:?}: EnablePlayerEditorHookExtensions={}",
            path, val
        ),
    );
}
