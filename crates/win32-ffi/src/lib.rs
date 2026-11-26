pub mod slam;

use std::ffi::{c_void, OsString};
use std::io::Write;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub type Handle = *mut c_void;
pub type ThreadProc = unsafe extern "system" fn(*mut c_void) -> u32;

#[repr(C)]
pub struct FileTime { pub low: u32, pub high: u32 }

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct MemoryBasicInformation {
    pub base_address: *mut c_void,
    pub allocation_base: *mut c_void,
    pub allocation_protect: u32,
    pub region_size: usize,
    pub state: u32,
    pub protect: u32,
    pub type_: u32,
}

pub const MEM_COMMIT: u32 = 0x1000;
pub const PAGE_READWRITE: u32 = 0x04;
pub const PAGE_EXECUTE_READWRITE: u32 = 0x40;

#[link(name = "kernel32")]
extern "system" {
    pub fn LoadLibraryExW(path: *const u16, file: Handle, flags: u32) -> Handle;
    pub fn GetModuleHandleW(name: *const u16) -> Handle;
    pub fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    pub fn GetModuleFileNameW(module: Handle, path: *mut u16, size: u32) -> u32;
    pub fn GetSystemDirectoryW(path: *mut u16, size: u32) -> u32;
    pub fn GetLastError() -> u32;
    pub fn GetCurrentProcessId() -> u32;
    pub fn GetCurrentProcess() -> Handle;
    pub fn GetProcessTimes(process: Handle, created: *mut FileTime, exited: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    pub fn GetTickCount64() -> u64;
    pub fn CreateMutexW(attributes: Handle, owner: i32, name: *const u16) -> Handle;
    pub fn CreateEventW(attributes: Handle, manual: i32, initial: i32, name: *const u16) -> Handle;
    pub fn WaitForSingleObject(handle: Handle, timeout: u32) -> u32;
    pub fn ReleaseMutex(handle: Handle) -> i32;
    pub fn SetEvent(handle: Handle) -> i32;
    pub fn DisableThreadLibraryCalls(module: Handle) -> i32;
    pub fn CreateThread(attributes: Handle, stack: usize, start: Option<ThreadProc>, parameter: Handle, flags: u32, id: *mut u32) -> Handle;
    pub fn CloseHandle(handle: Handle) -> i32;
    pub fn WritePrivateProfileStringW(section: *const u16, key: *const u16, value: *const u16, file: *const u16) -> i32;
    pub fn VirtualProtect(address: *mut c_void, size: usize, new_protect: u32, old_protect: *mut u32) -> i32;
    pub fn VirtualAlloc(address: *mut c_void, size: usize, allocation_type: u32, protect: u32) -> *mut c_void;
    pub fn VirtualFree(address: *mut c_void, size: usize, free_type: u32) -> i32;
    pub fn FlushInstructionCache(process: Handle, base: *const c_void, size: usize) -> i32;
    pub fn VirtualQuery(address: *const c_void, buffer: *mut MemoryBasicInformation, length: usize) -> usize;
    pub fn ReadProcessMemory(process: Handle, base_address: *const c_void, buffer: *mut c_void, size: usize, bytes_read: *mut usize) -> i32;
    pub fn Sleep(milliseconds: u32);
    pub fn OpenFileMappingA(desired_access: u32, inherit_handle: i32, name: *const u8) -> Handle;
    pub fn MapViewOfFile(file_mapping: Handle, desired_access: u32, offset_high: u32, offset_low: u32, bytes_to_map: usize) -> *mut c_void;
    pub fn UnmapViewOfFile(base_address: *const c_void) -> i32;
}

pub fn wide(value: &std::ffi::OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn module_path(module: Handle) -> Result<PathBuf, String> {
    let mut buffer = vec![0u16; 32768];
    let size = unsafe { GetModuleFileNameW(module, buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if size == 0 || size >= buffer.len() { return Err("module path unavailable".into()); }
    Ok(PathBuf::from(OsString::from_wide(&buffer[..size])))
}

pub fn system_dinput() -> Result<PathBuf, String> {
    let mut buffer = vec![0u16; 32768];
    let size = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if size == 0 || size >= buffer.len() { return Err("system directory unavailable".into()); }
    Ok(PathBuf::from(OsString::from_wide(&buffer[..size])).join("dinput8.dll"))
}

pub fn log(file: &Path, message: &str) {
    if let Some(parent) = file.parent() { let _ = std::fs::create_dir_all(parent); }
    if let Ok(mut stream) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(stream, "{message}");
    }
}

struct ModLogSink {
    lock: std::sync::Mutex<()>,
    path: PathBuf,
}
static MOD_LOG_SINK: OnceLock<Result<ModLogSink, String>> = OnceLock::new();

fn resolve_mod_log_path() -> Result<PathBuf, String> {
    let hmod = slam::current_module();
    if !hmod.is_null() {
        if let Ok(dll_path) = module_path(hmod) {
            return Ok(dll_path.with_extension("log"));
        }
    }
    // Fallback for non-ASI callers (e.g. dinput8-proxy)
    let executable = module_path(std::ptr::null_mut())?;
    let root = executable.parent().ok_or("executable parent unavailable")?;
    Ok(root.join("scripts").join("Scoreboard.log"))
}

fn mod_log_sink() -> Result<&'static ModLogSink, &'static str> {
    let sink = MOD_LOG_SINK.get_or_init(|| {
        let path = resolve_mod_log_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let pid = unsafe { GetCurrentProcessId() };
        let mut created = FileTime { low: 0, high: 0 };
        let mut exited = FileTime { low: 0, high: 0 };
        let mut kernel = FileTime { low: 0, high: 0 };
        let mut user = FileTime { low: 0, high: 0 };
        let ticks = if unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) } != 0 {
            created.low as u64 | (created.high as u64) << 32
        } else {
            0
        };
        let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        file.write_all(format!("# [session] pid={pid} creation_filetime={ticks}\n").as_bytes())
            .map_err(|e| e.to_string())?;
        Ok(ModLogSink {
            lock: std::sync::Mutex::new(()),
            path,
        })
    });
    match sink {
        Ok(value) => Ok(value),
        Err(_) => Err("mod log unavailable"),
    }
}

/// Writes a diagnostic log line to this mod's own `<mod_name>.log` inside its own folder
/// (or via `SLAM_API::log` to `SLAM\<Mod>\<Mod>.log` when running under SLAM).
pub fn mod_log(component: &str, message: &str) -> Result<(), String> {
    if slam::is_active() {
        slam::log_msg(&format!("[{component}] {message}"));
        return Ok(());
    }
    let sink = mod_log_sink()?;
    let line = format!("# [{component}] tick_ms={} {message}\n", unsafe { GetTickCount64() });
    if line.len() > 4096 {
        return Err("log line too long".into());
    }
    let _guard = sink.lock.lock().map_err(|_| "log lock poisoned".to_string())?;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&sink.path)
        .and_then(|mut file| file.write_all(line.as_bytes()))
        .map_err(|e| e.to_string())
}

/// Alias for [`mod_log`] kept for backwards compatibility across workspace crates.
pub fn scoreboard_log(component: &str, message: &str) -> Result<(), String> {
    mod_log(component, message)
}

pub fn profile(file: &Path, section: &str, key: &str, value: &Path) -> Result<(), String> {
    if !file.exists() {
        std::fs::write(file, [0xff, 0xfe]).map_err(|error| error.to_string())?;
    }
    let section = wide(std::ffi::OsStr::new(section));
    let key = wide(std::ffi::OsStr::new(key));
    let value = wide(value.as_os_str());
    let file = wide(file.as_os_str());
    if unsafe { WritePrivateProfileStringW(section.as_ptr(), key.as_ptr(), value.as_ptr(), file.as_ptr()) } == 0 {
        return Err(format!("profile write failed: {}", unsafe { GetLastError() }));
    }
    Ok(())
}
