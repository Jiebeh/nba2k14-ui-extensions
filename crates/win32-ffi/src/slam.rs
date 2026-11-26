//! Rust bindings and dual-mode lifecycle bridge for Dokitooo/SLAM (SDK v1).
//!
//! Supports three deployment modes seamlessly from a single `.asi` binary:
//! 1. **Native SLAM (`SLAM\<Mod>\<Mod>.asi`)**: SLAM calls `SlamModStart(api, self)`,
//!    we register `api->on_game_ready(...)`, and route IAT/memory hooks through `SLAM_API`.
//! 2. **Co-installed SLAM (`scripts\<Mod>\<Mod>.asi` + `SLAM.asi` or SLAM `dinput8.dll`)**:
//!    The attach watcher detects `Local\SLAM_core_<pid>` and calls `core->adopt(hmodule)` so
//!    SLAM takes ownership and invokes `SlamModStart`.
//! 3. **Standalone (`scripts\<Mod>\<Mod>.asi`, no SLAM)**: After a short detection window,
//!    the attach watcher falls back to the standalone initialization path with zero popups.

use crate::{
    CloseHandle, CreateThread, DisableThreadLibraryCalls, GetCurrentProcessId, Handle,
    MapViewOfFile, OpenFileMappingA, Sleep, UnmapViewOfFile,
};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub const SLAM_API_VERSION: u32 = 1;
pub const SLAM_CORE_MAGIC: u32 = 0x4D41_4C53; // 'SLAM'

pub const SLAM_OK: i32 = 0;
pub const SLAM_ERR_ARGS: i32 = -1;
pub const SLAM_ERR_CONFLICT: i32 = -2;
pub const SLAM_ERR_MEMORY: i32 = -3;
pub const SLAM_ERR_NOT_FOUND: i32 = -4;
pub const SLAM_ERR_HOOK: i32 = -5;

const FILE_MAP_READ: u32 = 0x0004;

#[repr(C)]
pub struct SlamMod {
    _private: [u8; 0],
}

pub type SlamReadyCb = unsafe extern "C" fn(user: *mut c_void);

#[repr(C)]
pub struct SlamModInfo {
    pub size: u32,
    pub name: *const c_char,
    pub version: *const c_char,
    pub author: *const c_char,
    pub api_version: u32,
}

unsafe impl Sync for SlamModInfo {}

#[repr(C)]
pub struct SlamApi {
    pub size: u32,
    pub api_version: u32,
    pub slam_version: *const c_char,

    pub game_dir: Option<unsafe extern "C" fn() -> *const c_char>,
    pub mod_dir: Option<unsafe extern "C" fn(*mut SlamMod) -> *const c_char>,
    pub mod_ini: Option<unsafe extern "C" fn(*mut SlamMod) -> *const c_char>,

    pub log: Option<unsafe extern "C" fn(*mut SlamMod, *const c_char, ...)>,

    pub hook: Option<
        unsafe extern "C" fn(*mut SlamMod, *mut c_void, *mut c_void, *mut *mut c_void) -> i32,
    >,
    pub unhook: Option<unsafe extern "C" fn(*mut SlamMod, *mut c_void, *mut c_void) -> i32>,
    pub patch: Option<unsafe extern "C" fn(*mut SlamMod, *mut c_void, *const c_void, u32) -> i32>,
    pub unpatch: Option<unsafe extern "C" fn(*mut SlamMod, *mut c_void) -> i32>,
    pub read: Option<unsafe extern "C" fn(*const c_void, *mut c_void, u32) -> i32>,

    pub on_game_ready:
        Option<unsafe extern "C" fn(*mut SlamMod, SlamReadyCb, *mut c_void) -> i32>,

    pub find_mod: Option<unsafe extern "C" fn(*const c_char, *mut c_char, u32) -> i32>,
    pub game_base: Option<unsafe extern "C" fn() -> *mut c_void>,
    pub exe_timestamp: Option<unsafe extern "C" fn() -> u32>,
    pub game_is_ready: Option<unsafe extern "C" fn() -> i32>,
    pub crash_note: Option<unsafe extern "C" fn(*mut SlamMod, *const c_char)>,
    pub hook_import: Option<
        unsafe extern "C" fn(
            *mut SlamMod,
            *const c_char,
            *const c_char,
            *mut c_void,
            *mut *mut c_void,
        ) -> i32,
    >,
    pub unhook_import: Option<
        unsafe extern "C" fn(*mut SlamMod, *const c_char, *const c_char, *mut c_void) -> i32,
    >,
}

#[repr(C)]
struct SlamCoreInfo {
    magic: u32,
    api_version: u32,
    version: [u8; 16],
    adopt: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
    started: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
}

static SLAM_API_PTR: AtomicUsize = AtomicUsize::new(0);
static SLAM_SELF_PTR: AtomicUsize = AtomicUsize::new(0);
static MOD_HMODULE: AtomicUsize = AtomicUsize::new(0);
static INIT_CALLBACK: AtomicUsize = AtomicUsize::new(0);
static SLAM_CLAIMED: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);

#[inline]
fn slam_has(api: &SlamApi, field_end_offset: usize) -> bool {
    (api.size as usize) >= field_end_offset
}

/// Returns `true` if this mod is currently running under SLAM.
pub fn is_active() -> bool {
    SLAM_API_PTR.load(Ordering::Acquire) != 0 && SLAM_SELF_PTR.load(Ordering::Acquire) != 0
}

/// Returns the `HMODULE` passed to `on_dll_attach` (or null if not attached via SLAM bridge).
pub fn current_module() -> Handle {
    MOD_HMODULE.load(Ordering::Acquire) as Handle
}

fn api_and_self() -> Option<(&'static SlamApi, *mut SlamMod)> {
    let a = SLAM_API_PTR.load(Ordering::Acquire);
    let m = SLAM_SELF_PTR.load(Ordering::Acquire);
    if a == 0 || m == 0 {
        return None;
    }
    Some((unsafe { &*(a as *const SlamApi) }, m as *mut SlamMod))
}

/// Returns SLAM's `mod_dir(self)` path (e.g., `<game>\SLAM\<Mod>\`) when running under SLAM.
pub fn mod_dir() -> Option<PathBuf> {
    let (api, me) = api_and_self()?;
    let f = api.mod_dir?;
    let p = unsafe { f(me) };
    if p.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(p) }.to_str().ok()?;
    Some(PathBuf::from(s))
}

/// Returns SLAM's `mod_ini(self)` path (e.g., `<game>\SLAM\<Mod>\<Mod>.ini`) when running under SLAM.
pub fn mod_ini() -> Option<PathBuf> {
    let (api, me) = api_and_self()?;
    let f = api.mod_ini?;
    let p = unsafe { f(me) };
    if p.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(p) }.to_str().ok()?;
    Some(PathBuf::from(s))
}

/// Returns SLAM's `game_dir()` path when running under SLAM.
pub fn game_dir() -> Option<PathBuf> {
    let (api, _) = api_and_self()?;
    let f = api.game_dir?;
    let p = unsafe { f() };
    if p.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(p) }.to_str().ok()?;
    Some(PathBuf::from(s))
}

/// Writes a line to SLAM's per-mod log (`SLAM\<Mod>\<Mod>.log`) if SLAM is active.
pub fn log_msg(msg: &str) {
    let Some((api, me)) = api_and_self() else {
        return;
    };
    let Some(log_fn) = api.log else {
        return;
    };
    if let Ok(c_msg) = CString::new(msg) {
        unsafe {
            log_fn(me, b"%s\0".as_ptr() as *const c_char, c_msg.as_ptr());
        }
    }
}

/// Sets SLAM's one-line crash report note for this mod if SLAM is active.
pub fn crash_note(text: &str) {
    let Some((api, me)) = api_and_self() else {
        return;
    };
    let end = std::mem::offset_of!(SlamApi, crash_note) + std::mem::size_of::<usize>();
    if !slam_has(api, end) {
        return;
    }
    let Some(f) = api.crash_note else {
        return;
    };
    if let Ok(c_text) = CString::new(text) {
        unsafe { f(me, c_text.as_ptr()) };
    }
}

/// Patches memory through `SLAM_API::patch` when running under SLAM.
/// Returns `None` if SLAM is not active (caller should fall back to `VirtualProtect`).
pub unsafe fn patch(addr: *mut c_void, bytes: &[u8]) -> Option<i32> {
    let (api, me) = api_and_self()?;
    let f = api.patch?;
    Some(f(me, addr, bytes.as_ptr() as *const c_void, bytes.len() as u32))
}

/// Installs a cooperative detour through `SLAM_API::hook` when running under SLAM.
/// Returns `None` if SLAM is not active.
pub unsafe fn hook(
    target: *mut c_void,
    detour: *mut c_void,
    original: *mut *mut c_void,
) -> Option<i32> {
    let (api, me) = api_and_self()?;
    let f = api.hook?;
    Some(f(me, target, detour, original))
}

/// Installs a cooperative IAT hook on `nba2k14.exe` through `SLAM_API::hook_import`
/// when running under SLAM. Returns `None` if SLAM is not active or the running SLAM
/// build does not expose `hook_import`.
pub unsafe fn hook_import(
    dll: &str,
    function: &str,
    detour: *mut c_void,
) -> Option<Result<usize, i32>> {
    let (api, me) = api_and_self()?;
    let end = std::mem::offset_of!(SlamApi, hook_import) + std::mem::size_of::<usize>();
    if !slam_has(api, end) {
        return None;
    }
    let f = api.hook_import?;
    let c_dll = CString::new(dll).ok()?;
    let c_fn = CString::new(function).ok()?;
    let mut orig: *mut c_void = std::ptr::null_mut();
    let rc = f(me, c_dll.as_ptr(), c_fn.as_ptr(), detour, &mut orig);
    if rc == SLAM_OK {
        Some(Ok(orig as usize))
    } else {
        Some(Err(rc))
    }
}

fn run_init_once() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let cb_addr = INIT_CALLBACK.load(Ordering::Acquire);
    let hmod = MOD_HMODULE.load(Ordering::Acquire) as Handle;
    if cb_addr != 0 {
        let cb: fn(Handle) = unsafe { std::mem::transmute(cb_addr) };
        cb(hmod);
    }
}

unsafe extern "C" fn slam_ready_trampoline(_user: *mut c_void) {
    run_init_once();
}

/// Called from each mod's exported `SlamModStart(api, self)`.
pub unsafe fn on_mod_start(api: *const SlamApi, self_mod: *mut SlamMod) -> i32 {
    if api.is_null() || self_mod.is_null() {
        return SLAM_ERR_ARGS;
    }
    SLAM_API_PTR.store(api as usize, Ordering::Release);
    SLAM_SELF_PTR.store(self_mod as usize, Ordering::Release);
    SLAM_CLAIMED.store(true, Ordering::SeqCst);

    log_msg("SlamModStart registered; awaiting on_game_ready");

    if STARTED.load(Ordering::Acquire) {
        return SLAM_OK;
    }

    let api_ref = &*api;
    if let Some(on_ready) = api_ref.on_game_ready {
        let rc = on_ready(self_mod, slam_ready_trampoline, std::ptr::null_mut());
        if rc == SLAM_OK {
            return SLAM_OK;
        }
    }
    // Fallback if on_game_ready wasn't present
    run_init_once();
    SLAM_OK
}

unsafe extern "system" fn slam_detect_thread(_param: *mut c_void) -> u32 {
    let pid = GetCurrentProcessId();
    let map_name = format!("Local\\SLAM_core_{:08X}\0", pid);
    let hmod = MOD_HMODULE.load(Ordering::Acquire) as *mut c_void;

    // Poll briefly for SLAM's shared core mapping:
    // - If SLAM is dinput8.dll, the mapping exists immediately on iteration 0.
    // - If SLAM is SLAM.asi loaded by another ASI loader, it appears within ~100-300 ms.
    // - If SLAM is not installed at all, we fall back to standalone mode after 300 ms.
    let mut core_map: Handle = std::ptr::null_mut();
    let mut core_view: *const SlamCoreInfo = std::ptr::null();
    let mut found_slam = false;

    for _ in 0..6 {
        if SLAM_CLAIMED.load(Ordering::Acquire) {
            if !core_view.is_null() {
                UnmapViewOfFile(core_view as *const c_void);
            }
            if !core_map.is_null() {
                CloseHandle(core_map);
            }
            return 0;
        }
        if core_map.is_null() {
            core_map = OpenFileMappingA(FILE_MAP_READ, 0, map_name.as_ptr());
        }
        if !core_map.is_null() && core_view.is_null() {
            core_view = MapViewOfFile(
                core_map,
                FILE_MAP_READ,
                0,
                0,
                std::mem::size_of::<SlamCoreInfo>(),
            ) as *const SlamCoreInfo;
        }
        if !core_view.is_null() {
            let magic = std::ptr::read_volatile(&(*core_view).magic);
            if magic == SLAM_CORE_MAGIC {
                found_slam = true;
                break;
            }
        }
        Sleep(50);
    }

    if found_slam && !core_view.is_null() {
        let core = &*core_view;
        if core.api_version >= SLAM_API_VERSION {
            let already_started = SLAM_CLAIMED.load(Ordering::Acquire)
                || core.started.map(|f| f(hmod) != 0).unwrap_or(false);
            if !already_started {
                if let Some(adopt) = core.adopt {
                    adopt(hmod);
                }
            }
            UnmapViewOfFile(core_view as *const c_void);
            CloseHandle(core_map);
            return 0;
        }
    }

    if !core_view.is_null() {
        UnmapViewOfFile(core_view as *const c_void);
    }
    if !core_map.is_null() {
        CloseHandle(core_map);
    }

    // No SLAM present (or incompatible SLAM): run standalone startup path seamlessly.
    if !SLAM_CLAIMED.load(Ordering::Acquire) {
        run_init_once();
    }
    0
}

/// Call from `DllMain(DLL_PROCESS_ATTACH)` in every dual-mode mod.
///
/// `on_init` will be invoked **exactly once**:
/// - Under SLAM: on the game's main thread via `api->on_game_ready` (so keep it non-blocking,
///   e.g. install synchronous hooks/IAT hooks and spawn any watcher/polling threads).
/// - Standalone (without SLAM): on the background detect thread after a brief check.
pub unsafe fn on_dll_attach(hmodule: Handle, on_init: fn(Handle)) {
    MOD_HMODULE.store(hmodule as usize, Ordering::Release);
    INIT_CALLBACK.store(on_init as usize, Ordering::Release);
    DisableThreadLibraryCalls(hmodule);
    let t = CreateThread(
        std::ptr::null_mut(),
        0,
        Some(slam_detect_thread),
        std::ptr::null_mut(),
        0,
        std::ptr::null_mut(),
    );
    if !t.is_null() {
        CloseHandle(t);
    }
}

/// Declares the required `SlamModInfo` and `SlamModStart` DLL exports for a SLAM-compatible mod.
#[macro_export]
macro_rules! declare_slam_mod {
    ($name:literal, $version:literal, $author:literal) => {
        static __SLAM_MOD_INFO: $crate::slam::SlamModInfo = $crate::slam::SlamModInfo {
            size: core::mem::size_of::<$crate::slam::SlamModInfo>() as u32,
            name: concat!($name, "\0").as_ptr() as *const core::ffi::c_char,
            version: concat!($version, "\0").as_ptr() as *const core::ffi::c_char,
            author: concat!($author, "\0").as_ptr() as *const core::ffi::c_char,
            api_version: $crate::slam::SLAM_API_VERSION,
        };

        #[no_mangle]
        pub extern "C" fn SlamModInfo() -> *const $crate::slam::SlamModInfo {
            &__SLAM_MOD_INFO
        }

        #[no_mangle]
        pub unsafe extern "C" fn SlamModStart(
            api: *const $crate::slam::SlamApi,
            self_mod: *mut $crate::slam::SlamMod,
        ) -> i32 {
            $crate::slam::on_mod_start(api, self_mod)
        }
    };
}
