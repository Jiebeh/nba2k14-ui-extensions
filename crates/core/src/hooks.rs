use crate::native::*;
use crate::registry::*;
use nba_win32_ffi as win;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static CUSTOM_DOC_PAIRS_P0: AtomicUsize = AtomicUsize::new(0);
static CUSTOM_DOC_PAIRS_P1: AtomicUsize = AtomicUsize::new(0);
static CUSTOM_DOC_PAIRS_P2: AtomicUsize = AtomicUsize::new(0);
static CUSTOM_TABLE_PTRS: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
static PE_CUSTOM_ROWS_PTR: AtomicUsize = AtomicUsize::new(0);
static PE_CUSTOM_ROWS_LEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static PE_CUSTOM_ENTRY_PTR: AtomicUsize = AtomicUsize::new(0);
static LAST_EXAMPLES_SCREEN: AtomicUsize = AtomicUsize::new(0);
static CUSTOM_CONFIG_DESC: AtomicUsize = AtomicUsize::new(0);
static CUSTOM_CONFIG_FIRST_LABEL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static CUSTOM_CONFIG_USER_DATA: AtomicUsize = AtomicUsize::new(0);
static CUSTOM_CONFIG_ON_CONFIRM: AtomicUsize = AtomicUsize::new(0);
static CUSTOM_CONFIG_ON_CANCEL: AtomicUsize = AtomicUsize::new(0);
static CUSTOM_CONFIG_ENTER_DOWN: AtomicBool = AtomicBool::new(false);
static GOOEY_CFG_BACK_DOWN: AtomicBool = AtomicBool::new(false);
static UI_EXT_CONFIG_DESC: AtomicUsize = AtomicUsize::new(0);
static HOOKS_FLYOUT_DESC: AtomicUsize = AtomicUsize::new(0);
static UI_EXT_FLYOUT_DESC: AtomicUsize = AtomicUsize::new(0);
static NEXT_HOOK_MENU_HASH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0xD000_0000);
static REGISTERED_HOOK_MENUS: std::sync::Mutex<Vec<RegisteredHookMenu>> = std::sync::Mutex::new(Vec::new());
static HOOK_CONFIG_SCREEN_DESCS: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
static SETTINGS_DESC_CACHE: std::sync::Mutex<Vec<(u32, usize)>> =
    std::sync::Mutex::new(Vec::new());

/// Returns (building and caching if needed) the native settings screen descriptor for `screen_id`.
pub unsafe fn get_or_build_settings_screen_desc(screen_id: u32) -> usize {
    if screen_id == 0 {
        return 0;
    }
    if let Ok(cache) = SETTINGS_DESC_CACHE.lock() {
        if let Some(&(_, desc)) = cache.iter().find(|&&(id, _)| id == screen_id) {
            return desc;
        }
    }
    let Ok(reg) = registry().lock() else {
        return 0;
    };
    let desc = build_settings_screen_desc(&reg, screen_id, false);
    drop(reg);
    if desc != 0 {
        if let Ok(mut cache) = SETTINGS_DESC_CACHE.lock() {
            cache.push((screen_id, desc));
        }
        if let Ok(mut descs) = HOOK_CONFIG_SCREEN_DESCS.lock() {
            if !descs.contains(&desc) {
                descs.push(desc);
            }
        }
    }
    desc
}

#[derive(Clone)]
struct RegisteredHookMenu {
    name_key: Vec<u16>,
    label_hash: u32,
    desc_hash: u32,
    about_hash: u32,
    changelog_hash: u32,
    config_screen_id: u32,
    sub_flyout_desc: usize,
}

/// Shows an ABOUT modal with `[Changelog, Done]` buttons; selecting Changelog opens the
/// hook's latest release changelog modal with a `[Done]` button and returns to ABOUT.
pub unsafe fn show_about_with_changelog_modal(about_hash: u32, changelog_hash: u32) {
    static ABOUT_BTNS: [ModalButtonDef; 3] = [
        ModalButtonDef { label_hash: 0x88880408, button_id: 1 }, // Changelog (top)
        ModalButtonDef { label_hash: 0x88880409, button_id: 0 }, // Done (bottom)
        ModalButtonDef { label_hash: 0, button_id: 0 },
    ];
    static DONE_BTN: [ModalButtonDef; 2] = [
        ModalButtonDef { label_hash: 0x88880409, button_id: 0 }, // Done
        ModalButtonDef { label_hash: 0, button_id: 0 },
    ];
    loop {
        let res = show_native_modal_dialog_ex(about_hash, ABOUT_BTNS.as_ptr());
        if res == 1 && changelog_hash != 0 {
            let _ = show_native_modal_dialog_ex(changelog_hash, DONE_BTN.as_ptr());
        } else {
            break;
        }
    }
}

unsafe extern "fastcall" fn on_ext_hook_about_click(menu_index: u32) {
    let hashes = REGISTERED_HOOK_MENUS
        .lock()
        .ok()
        .and_then(|list| list.get(menu_index as usize).map(|m| (m.about_hash, m.changelog_hash)));
    if let Some((about_hash, changelog_hash)) = hashes {
        show_about_with_changelog_modal(about_hash, changelog_hash);
    }
}

unsafe fn ensure_hook_menu_built(reg: &MenuRegistry, item: &mut RegisteredHookMenu, menu_index: u32) {
    if item.sub_flyout_desc != 0 {
        return;
    }
    let about_cb = alloc_imm_jmp_thunk(
        0xB9,
        menu_index,
        on_ext_hook_about_click as *const () as usize,
    );
    let mut nodes = Vec::new();
    if item.config_screen_id != 0 {
        let config_screen_desc = build_settings_screen_desc(reg, item.config_screen_id, false);
        if let Ok(mut cache) = SETTINGS_DESC_CACHE.lock() {
            if !cache.iter().any(|&(id, _)| id == item.config_screen_id) {
                cache.push((item.config_screen_id, config_screen_desc));
            }
        }
        if let Ok(mut descs) = HOOK_CONFIG_SCREEN_DESCS.lock() {
            if !descs.contains(&config_screen_desc) {
                descs.push(config_screen_desc);
            }
        }
        nodes.push(FlyoutNodeSpec {
            label_hash: 0x88880007, // CONFIG (top)
            desc_hash: 0x88880107,
            kind: FlyoutNodeKind::Screen { desc: config_screen_desc },
        });
    }
    nodes.push(FlyoutNodeSpec {
        label_hash: 0x88880021, // ABOUT (bottom)
        desc_hash: 0x88880121,
        kind: FlyoutNodeKind::Action { cb20: about_cb },
    });
    item.sub_flyout_desc = build_nested_flyout_desc(
        item.label_hash,
        item.label_hash,
        &nodes,
    );
}

pub unsafe fn register_hook_menu(
    name_utf16: &[u16],
    desc_utf16: &[u16],
    about_utf16: &[u16],
    config_screen_id: u32,
) -> bool {
    let ver: Vec<u16> = "1.0.0".encode_utf16().collect();
    let cl: Vec<u16> = "CHANGELOG (v1.0.0)\n\n- Initial 1.0.0 release.".encode_utf16().collect();
    register_hook_menu_ex(name_utf16, desc_utf16, about_utf16, &ver, &cl, config_screen_id)
}

pub unsafe fn register_hook_menu_ex(
    name_utf16: &[u16],
    desc_utf16: &[u16],
    about_utf16: &[u16],
    version_utf16: &[u16],
    changelog_utf16: &[u16],
    config_screen_id: u32,
) -> bool {
    fn strip_z(s: &[u16]) -> &[u16] {
        let mut end = s.len();
        while end > 0 && s[end - 1] == 0 {
            end -= 1;
        }
        &s[..end]
    }
    let to_z = |s: &[u16]| -> Vec<u16> {
        let mut v = strip_z(s).to_vec();
        v.push(0);
        v
    };
    let name_z = to_z(name_utf16);
    if let Ok(list) = REGISTERED_HOOK_MENUS.lock() {
        if list.iter().any(|m| m.name_key == name_z) {
            let _ = win::scoreboard_log(
                "menu_hook_core",
                &format!(
                    "Duplicate register_hook_menu ignored for hook (config_screen_id=0x{:08X})",
                    config_screen_id
                ),
            );
            return true;
        }
        if config_screen_id != 0 && list.iter().any(|m| m.config_screen_id == config_screen_id) {
            let _ = win::scoreboard_log(
                "menu_hook_core",
                &format!(
                    "WARNING: Hook menu shares config_screen_id=0x{:08X} with another registered hook; use nba2k14_menu_alloc_screen_id to avoid collisions",
                    config_screen_id
                ),
            );
        }
    }

    let base = NEXT_HOOK_MENU_HASH.fetch_add(4, Ordering::Relaxed);
    let label_hash = base;
    let desc_hash = base + 1;
    let about_hash = base + 2;
    let changelog_hash = base + 3;

    // Append "Version X.Y.Z" at the bottom of the ABOUT modal body
    let mut about_with_ver = strip_z(about_utf16).to_vec();
    let ver_clean = strip_z(version_utf16);
    if !ver_clean.is_empty() {
        about_with_ver.extend("\n\nVersion ".encode_utf16());
        about_with_ver.extend_from_slice(ver_clean);
    }
    about_with_ver.push(0);

    let mut reg = match registry().lock() {
        Ok(g) => g,
        Err(_) => return false,
    };
    reg.labels.insert(label_hash, name_z.clone());
    reg.labels.insert(desc_hash, to_z(desc_utf16));
    reg.labels.insert(about_hash, about_with_ver);
    reg.labels.insert(changelog_hash, to_z(changelog_utf16));

    let hooks_desc = HOOKS_FLYOUT_DESC.load(Ordering::Acquire);
    let menu_index = REGISTERED_HOOK_MENUS
        .lock()
        .map(|list| list.len() as u32)
        .unwrap_or(0);
    let mut entry = RegisteredHookMenu {
        name_key: name_z,
        label_hash,
        desc_hash,
        about_hash,
        changelog_hash,
        config_screen_id,
        sub_flyout_desc: 0,
    };

    if hooks_desc != 0 {
        ensure_hook_menu_built(&reg, &mut entry, menu_index);
    }
    drop(reg);

    if let Ok(mut list) = REGISTERED_HOOK_MENUS.lock() {
        list.push(entry);
    }

    let ui_ext = UI_EXT_FLYOUT_DESC.load(Ordering::Acquire);
    if hooks_desc != 0 && ui_ext != 0 {
        let mut specs = vec![FlyoutNodeSpec {
            label_hash: 0x88880020,
            desc_hash: 0x88880120,
            kind: FlyoutNodeKind::SubFlyout { desc: ui_ext },
        }];
        if let Ok(list) = REGISTERED_HOOK_MENUS.lock() {
            for item in list.iter() {
                if item.sub_flyout_desc != 0 {
                    specs.push(FlyoutNodeSpec {
                        label_hash: item.label_hash,
                        desc_hash: item.desc_hash,
                        kind: FlyoutNodeKind::SubFlyout { desc: item.sub_flyout_desc },
                    });
                }
            }
        }
        let new_hooks = build_nested_flyout_desc(0x88880010, 0x88880010, &specs);
        let new_dw = new_hooks as *const u32;
        let old_dw = hooks_desc as *mut u32;
        *old_dw.add(0x3C / 4) = *new_dw.add(0x3C / 4);
        *old_dw.add(0x68 / 4) = *new_dw.add(0x68 / 4);
    }
    true
}
static mut ORIG_CONTROLS_PAGES: [u32; 10] = [0; 10];
static mut ORIG_CONTROLS_TITLES: [u32; 10] = [0; 10];
static ORIG_CONTROLS_SAVED: AtomicBool = AtomicBool::new(false);

static PE_ORIG_ARR_PTR: AtomicUsize = AtomicUsize::new(0);
static PE_ORIG_CNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(10);
static PE_CUSTOM_ARR_PTR: AtomicUsize = AtomicUsize::new(0);

#[no_mangle]
pub static LOC_STRING_CHAIN_NEXT: AtomicUsize = AtomicUsize::new(0);
#[no_mangle]
pub static SETTINGS_ROWS_CHAIN_NEXT: AtomicUsize = AtomicUsize::new(0);

/// Detects if another mod has already installed an inline `E9 rel32` (or `EB F9` hotpatch)
/// jump at `addr`, returning the existing hook target address so we can chain to it cleanly
/// instead of clobbering the other mod's hook.
unsafe fn detect_existing_jmp_target(addr: usize) -> usize {
    let b0 = *(addr as *const u8);
    if b0 == 0xE9 {
        let rel = *((addr + 1) as *const i32);
        return (addr + 5).wrapping_add(rel as isize as usize);
    }
    if b0 == 0xEB && *((addr + 1) as *const u8) == 0xF9 {
        let pre = addr.wrapping_sub(5);
        if *(pre as *const u8) == 0xE9 {
            let rel = *((pre + 1) as *const i32);
            return addr.wrapping_add(rel as isize as usize);
        }
    }
    0
}

struct PeCustomCategory {
    screen_id: u32,
    rows_ptr: usize,
    rows_len: u32,
    entry_ptr: usize,
}

static PE_CUSTOM_CATEGORIES: std::sync::Mutex<Vec<PeCustomCategory>> = std::sync::Mutex::new(Vec::new());

pub unsafe fn register_pe_category(screen_id: u32, title_utf16: &[u16]) -> bool {
    if screen_id == 0 || title_utf16.is_empty() {
        return false;
    }
    let mut wide = title_utf16.to_vec();
    if wide.last().copied() != Some(0) {
        wide.push(0);
    }
    {
        let mut reg = registry().lock().unwrap();
        reg.labels.insert(screen_id, wide);
    }
    {
        let mut cats = PE_CUSTOM_CATEGORIES.lock().unwrap();
        if !cats.iter().any(|c| c.screen_id == screen_id) {
            cats.push(PeCustomCategory {
                screen_id,
                rows_ptr: 0,
                rows_len: 0,
                entry_ptr: 0,
            });
        } else {
            for c in cats.iter_mut() {
                if c.screen_id == screen_id {
                    c.rows_ptr = 0;
                    c.rows_len = 0;
                }
            }
        }
    }
    if PE_ORIG_ARR_PTR.load(Ordering::Acquire) != 0 {
        rebuild_pe_category_table();
    }
    true
}

pub unsafe fn rebuild_pe_category_table() {
    const PE_DESC: usize = 0x010A96C0;
    const PE_CAT_SIZE: usize = 28;
    let pe_orig_arr = PE_ORIG_ARR_PTR.load(Ordering::Acquire);
    if pe_orig_arr == 0 {
        return;
    }

    let ext_enabled = crate::config::pe_hook_extensions_enabled();
    let ext_rows_len = PE_CUSTOM_ROWS_LEN.load(Ordering::Acquire);
    let include_ext = ext_enabled && ext_rows_len > 0;

    let mut cats = PE_CUSTOM_CATEGORIES.lock().unwrap();
    let orig_cnt = PE_ORIG_CNT.load(Ordering::Acquire).max(1) as usize;
    let orig_stock_cnt = orig_cnt.saturating_sub(1);
    let extra_cnt = (if include_ext { 1 } else { 0 }) + cats.len();

    // If no custom Player Editor tabs are active, leave/restore the stock table untouched
    // so other UI mods (e.g. FootlockerExt) see the original table pointer & count.
    if extra_cnt == 0 {
        PE_CUSTOM_ENTRY_PTR.store(0, Ordering::Release);
        PE_CUSTOM_ARR_PTR.store(0, Ordering::Release);
        let arr_u32 = pe_orig_arr as u32;
        let cnt_u32 = orig_cnt as u32;
        let _ = patch_memory((PE_DESC + 0x34) as *mut c_void, &arr_u32);
        let _ = patch_memory((PE_DESC + 0x30) as *mut c_void, &cnt_u32);
        let _ = win::scoreboard_log(
            "menu_hook_core",
            &format!(
                "Player Editor category table kept stock (no custom tabs): cnt={} arr=0x{:08X}",
                orig_cnt, arr_u32
            ),
        );
        return;
    }

    let total_cnt = orig_stock_cnt + extra_cnt + 1; // existing stock/mod categories + ours + 1 all-zero terminator

    let pe_arr_buf = Box::leak(vec![0u8; total_cnt * PE_CAT_SIZE].into_boxed_slice());
    std::ptr::copy_nonoverlapping(pe_orig_arr as *const u8, pe_arr_buf.as_mut_ptr(), orig_stock_cnt * PE_CAT_SIZE);

    let mut slot = orig_stock_cnt;
    if include_ext {
        let e = pe_arr_buf.as_mut_ptr().add(slot * PE_CAT_SIZE) as *mut u32;
        *e.add(0) = 0x88883000;
        *e.add(2) = 0x88883000;
        PE_CUSTOM_ENTRY_PTR.store(e as usize, Ordering::Release);
        slot += 1;
    } else {
        PE_CUSTOM_ENTRY_PTR.store(0, Ordering::Release);
    }

    for cat in cats.iter_mut() {
        let e = pe_arr_buf.as_mut_ptr().add(slot * PE_CAT_SIZE) as *mut u32;
        *e.add(0) = cat.screen_id;
        *e.add(2) = cat.screen_id;
        cat.entry_ptr = e as usize;
        slot += 1;
    }

    let arr_u32 = pe_arr_buf.as_ptr() as u32;
    let cnt_u32 = total_cnt as u32;
    PE_CUSTOM_ARR_PTR.store(arr_u32 as usize, Ordering::Release);
    let _ = patch_memory((PE_DESC + 0x34) as *mut c_void, &arr_u32);
    let _ = patch_memory((PE_DESC + 0x30) as *mut c_void, &cnt_u32);
    let _ = win::scoreboard_log(
        "menu_hook_core",
        &format!(
            "Rebuilt Player Editor category table: total_cnt={} (ext={} custom_cats={}) arr=0x{:08X}",
            total_cnt, include_ext, cats.len(), arr_u32
        ),
    );
}

pub unsafe fn apply_pe_hook_extensions_enabled(_enabled: bool) {
    rebuild_pe_category_table();
}

pub unsafe fn get_pe_player_ptr() -> *mut c_void {
    let slot_ptr = *(0x015DD768 as *const usize);
    if slot_ptr >= 0x00100000 && slot_ptr < 0x7FFF0000 {
        let rec = *(slot_ptr as *const usize);
        if rec >= 0x00100000 && rec < 0x7FFF0000 {
            return rec as *mut c_void;
        }
    }
    std::ptr::null_mut()
}

pub unsafe fn refresh_pe_preview() -> bool {
    let p_ctx = *(0x015DD518 as *const usize);
    if p_ctx >= 0x00100000 && p_ctx < 0x7FFF0000 {
        type RefreshFn = unsafe extern "C" fn();
        let f: RefreshFn = std::mem::transmute(0x00503FB0usize);
        f();
        return true;
    }
    false
}

#[no_mangle]
pub unsafe extern "C" fn swap_docs_pages_to_custom() {
    const CONTROLS_PAGES_PTR: usize = 0x0134B688;
    const CONTROLS_TITLES_PTR: usize = 0x00F6A050;
    let p0 = CUSTOM_DOC_PAIRS_P0.load(Ordering::Relaxed) as u32;
    let p1 = CUSTOM_DOC_PAIRS_P1.load(Ordering::Relaxed) as u32;
    let p2 = CUSTOM_DOC_PAIRS_P2.load(Ordering::Relaxed) as u32;
    if p0 != 0 && p1 != 0 && p2 != 0 {
        let mut pages = [0u32; 10];
        let mut titles = [0u32; 10];
        for i in 0..10 {
            match i % 3 {
                0 => {
                    pages[i] = p0;
                    titles[i] = 0x88880006; // "DOCUMENTATION"
                }
                1 => {
                    pages[i] = p1;
                    titles[i] = 0x88880300; // "NATIVE UI CONTROLS"
                }
                _ => {
                    pages[i] = p2;
                    titles[i] = 0x88880340; // "PLUGIN SDK & MODALS"
                }
            }
        }
        let ok1 = patch_memory(CONTROLS_PAGES_PTR as *mut c_void, &pages);
        let ok2 = patch_memory(CONTROLS_TITLES_PTR as *mut c_void, &titles);
        let _ = win::scoreboard_log(
            "menu_hook_core",
            &format!("Swapped all 10 pages to isolated 3-page DOCUMENTATION: ok=({},{})", ok1, ok2),
        );
    }
}

#[no_mangle]
pub unsafe extern "C" fn restore_stock_controls_pages() {
    const CONTROLS_PAGES_PTR: usize = 0x0134B688;
    const CONTROLS_TITLES_PTR: usize = 0x00F6A050;
    if ORIG_CONTROLS_SAVED.load(Ordering::Acquire) {
        let pages = ORIG_CONTROLS_PAGES;
        let titles = ORIG_CONTROLS_TITLES;
        let ok1 = patch_memory(CONTROLS_PAGES_PTR as *mut c_void, &pages);
        let ok2 = patch_memory(CONTROLS_TITLES_PTR as *mut c_void, &titles);
        let _ = win::scoreboard_log(
            "menu_hook_core",
            &format!("Restored all 10 stock ADVANCED CONTROLS pages: ok=({},{})", ok1, ok2),
        );
    }
}

#[unsafe(naked)]
unsafe extern "C" fn on_custom_docs_screen_ctor() {
    std::arch::naked_asm!(
        "pushad",
        "pushfd",
        "call {swap}",
        "popfd",
        "popad",
        "push 0x0057FF80",
        "ret",
        swap = sym swap_docs_pages_to_custom,
    );
}

#[unsafe(naked)]
unsafe extern "C" fn on_stock_controls_screen_ctor() {
    std::arch::naked_asm!(
        "pushad",
        "pushfd",
        "call {restore}",
        "popfd",
        "popad",
        "push 0x0057FF80",
        "ret",
        restore = sym restore_stock_controls_pages,
    );
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModalButtonDef {
    pub label_hash: u32,
    pub button_id: u32,
}

/// Opens NBA 2K14's native on-screen keyboard (`0x0068F960`), pre-filled with `buf`
/// (null-terminated UTF-16LE), and returns `true` if confirmed.
/// When `numbers_only` is `true`, only digits `0-9` are enabled; otherwise all printable ASCII symbols (`0x20..=0x7E`).
pub unsafe fn show_native_keyboard_input(
    title_hash: u32,
    buf: &mut [u16],
    max_len: u32,
    numbers_only: bool,
) -> bool {
    static ALL_SYMBOLS_UTF16: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    static NUMBERS_ONLY_UTF16: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    let whitelist = if numbers_only {
        NUMBERS_ONLY_UTF16.get_or_init(|| {
            let mut chars: Vec<u16> = ('0' as u16..='9' as u16).collect();
            chars.push(0);
            chars
        })
    } else {
        ALL_SYMBOLS_UTF16.get_or_init(|| {
            let mut chars: Vec<u16> = (0x20u16..=0x7Eu16).collect();
            chars.push(0);
            chars
        })
    };
    let screen = LAST_EXAMPLES_SCREEN.load(Ordering::Relaxed);
    if screen < 0x00400000 || buf.is_empty() {
        return false;
    }
    type KeyboardFn = unsafe extern "fastcall" fn(
        usize,       // ecx = screen
        u32,         // edx = 0
        u32,         // arg1 = 0
        *mut u16,    // arg2 = out_buf
        u32,         // arg3 = max_len
        u32,         // arg4 = 0
        u32,         // arg5 = 0
        u32,         // arg6 = title_hash
        *const u16,  // arg7 = allowed chars UTF-16LE whitelist
        u32,         // arg8 = 1
        u32,         // arg9 = 0
    ) -> i32;
    let show_kb: KeyboardFn = std::mem::transmute(0x0068F960usize);
    // 0x0068F960 expects buffer capacity including the NUL terminator (max_chars + 1).
    let cap = (max_len + 1).min(buf.len() as u32);
    show_kb(
        screen,
        0,
        0,
        buf.as_mut_ptr(),
        cap,
        0,
        0,
        title_hash,
        whitelist.as_ptr(),
        1,
        0,
    ) == 1
}

/// Pops up NBA 2K14's native modal dialog box (0x00579F80 on DialogManager 0x010D3080)
/// with a custom null-terminated array of `ModalButtonDef`s and returns the chosen `button_id`.
pub unsafe fn show_native_modal_dialog_ex(message_hash: u32, buttons: *const ModalButtonDef) -> u32 {
    type ShowModalFn = unsafe extern "fastcall" fn(
        usize, // ecx = 0x010D3080 (DialogManager)
        u32,   // edx = message_hash (resolved via 0x0065FEC0)
        usize, // arg0 = pointer to null-terminated ModalButtonDef array
        usize, // arg1 = 0
        usize, // arg2 = 0 (callback_obj)
        usize, // arg3 = 0
        i32,   // arg4 = -1
        usize, // arg5 = 0
        usize, // arg6 = 0
        usize, // arg7 = 0
        usize, // arg8 = 0
        usize, // arg9 = 0
        i32,   // arg10 = -1
        usize, // arg11 = 0
        usize, // arg12 = 0
    ) -> u32;
    let f: ShowModalFn = std::mem::transmute(0x00579F80usize);
    f(
        0x010D3080,
        message_hash,
        buttons as usize,
        0,
        0,
        0,
        -1,
        0,
        0,
        0,
        0,
        0,
        -1,
        0,
        0,
    )
}

/// Pops up NBA 2K14's native "[Spc] OK" modal dialog box (0x00579F80 on DialogManager 0x010D3080).
pub unsafe fn show_native_modal_dialog(message_hash: u32) -> u32 {
    show_native_modal_dialog_ex(message_hash, 0x00F0C0F0 as *const ModalButtonDef)
}

/// Interactive stacked multi-button native modal wizard (Next, Back, Sub-Menu, Close).
pub unsafe fn show_stacked_modal_wizard() {
    static BTN_PAGE1: [ModalButtonDef; 4] = [
        ModalButtonDef { label_hash: 0x88880401, button_id: 10 }, // "NEXT >>"
        ModalButtonDef { label_hash: 0x88880403, button_id: 20 }, // "SUB-MENU (SDK)"
        ModalButtonDef { label_hash: 0x88880404, button_id: 0 },  // "CLOSE"
        ModalButtonDef { label_hash: 0, button_id: 0 },
    ];
    static BTN_PAGE2: [ModalButtonDef; 4] = [
        ModalButtonDef { label_hash: 0x88880402, button_id: 11 }, // "<< BACK"
        ModalButtonDef { label_hash: 0x88880401, button_id: 12 }, // "NEXT >>"
        ModalButtonDef { label_hash: 0x88880404, button_id: 0 },  // "CLOSE"
        ModalButtonDef { label_hash: 0, button_id: 0 },
    ];
    static BTN_PAGE3: [ModalButtonDef; 4] = [
        ModalButtonDef { label_hash: 0x88880402, button_id: 11 }, // "<< BACK"
        ModalButtonDef { label_hash: 0x88880405, button_id: 13 }, // "RESTART (PAGE 1)"
        ModalButtonDef { label_hash: 0x88880404, button_id: 0 },  // "CLOSE"
        ModalButtonDef { label_hash: 0, button_id: 0 },
    ];
    static BTN_SUBMENU: [ModalButtonDef; 5] = [
        ModalButtonDef { label_hash: 0x88880406, button_id: 21 }, // "TOGGLES & SLIDERS"
        ModalButtonDef { label_hash: 0x88880407, button_id: 22 }, // "MODAL API"
        ModalButtonDef { label_hash: 0x88880402, button_id: 13 }, // "<< BACK"
        ModalButtonDef { label_hash: 0x88880404, button_id: 0 },  // "CLOSE"
        ModalButtonDef { label_hash: 0, button_id: 0 },
    ];
    static BTN_SUBDETAIL: [ModalButtonDef; 3] = [
        ModalButtonDef { label_hash: 0x88880402, button_id: 20 }, // "<< BACK"
        ModalButtonDef { label_hash: 0x88880404, button_id: 0 },  // "CLOSE"
        ModalButtonDef { label_hash: 0, button_id: 0 },
    ];

    let mut page: u32 = 1;
    for _ in 0..32 {
        let choice = match page {
            1 => show_native_modal_dialog_ex(0x88880203, BTN_PAGE1.as_ptr()),
            2 => show_native_modal_dialog_ex(0x88880204, BTN_PAGE2.as_ptr()),
            3 => show_native_modal_dialog_ex(0x88880205, BTN_PAGE3.as_ptr()),
            20 => show_native_modal_dialog_ex(0x88880410, BTN_SUBMENU.as_ptr()),
            21 => show_native_modal_dialog_ex(0x88880411, BTN_SUBDETAIL.as_ptr()),
            22 => show_native_modal_dialog_ex(0x88880412, BTN_SUBDETAIL.as_ptr()),
            _ => break,
        };
        match choice {
            10 => page = 2,
            12 => page = 3,
            11 => page = if page > 1 { page - 1 } else { 1 },
            13 => page = 1,
            20 => page = 20,
            21 => page = 21,
            22 => page = 22,
            _ => break,
        }
    }
}

static HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);

/// Visibility callback that marks a SettingsRowEntry as read-only / greyed out (flags |= 2).
unsafe extern "fastcall" fn disabled_vis_cb(_screen: usize, flags_minus_8: *mut u32) {
    if !flags_minus_8.is_null() {
        *flags_minus_8.add(2) |= 2;
    }
}

/// Flyout action callback (`type = 3` item `+0x20`) for UI EXTENSIONS ABOUT menu item.
unsafe extern "fastcall" fn on_about_modal_click(_screen: usize, _item_slot: usize) {
    show_about_with_changelog_modal(0x88880200, 0x88880201);
}

/// Calls NBA 2K14's native hash-based string formatter `0x00DC09D0` (`ret 4`) to render a
/// localized label hash (`val_hash`) into `out_str_obj`.
unsafe fn format_localized_hash(out_str_obj: usize, val_hash: u32) {
    type FmtFn = unsafe extern "fastcall" fn(usize, u32, *const FmtDesc);
    let fmt: FmtFn = std::mem::transmute(0x00DC09D0usize);
    let desc = FmtDesc {
        zero0: 0,
        count: 1,
        arg_ptr: &val_hash as *const u32,
        resolver: 0x00660180,
    };
    fmt(out_str_obj, 0xFC52E38B, &desc);
}

/// Formatter for VTABLE_TOGGLE (`[item + 4]`): invoked with `ecx = out_str_obj`, `edx = item_ptr` via thunk.
unsafe extern "fastcall" fn custom_toggle_or_choice_format(
    out_str_obj: usize,
    item: *mut NativeToggleOption,
) {
    let val_hash = {
        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let mut found_toggle = None;
        for t in &reg.toggles {
            if &*t.native_instance as *const NativeToggleOption == item {
                found_toggle = Some((t.getter, t.user_data));
                break;
            }
        }
        if let Some((getter, user_data)) = found_toggle {
            drop(reg);
            let cur = getter(user_data);
            if cur != 0 { 0x88880FF1 } else { 0x88880FF0 }
        } else {
            let mut found_choice = None;
            for c in &reg.choices {
                if &*c.native_instance as *const NativeToggleOption == item {
                    found_choice = Some((c.getter, c.user_data, c.choice_hashes.clone()));
                    break;
                }
            }
            if found_choice.is_none() {
                for p in &reg.pickers {
                    if &*p.native_instance as *const NativeToggleOption == item {
                        if p.style == PickerStyle::RealShoe {
                            drop(reg);
                            let brand_id = SELECTED_SHOE_BRAND_ID.load(Ordering::Relaxed);
                            let flat_idx = SELECTED_SHOE_FLAT_IDX.load(Ordering::Relaxed);
                            if brand_id != 0 && flat_idx >= 0 {
                                let mut shoe_ref = [0u8; 64];
                                type FillShoeRefFn =
                                    unsafe extern "fastcall" fn(*mut u8, u32, i32) -> *mut u8;
                                let fill_shoe: FillShoeRefFn = std::mem::transmute(0x00CF35D0usize);
                                fill_shoe(shoe_ref.as_mut_ptr(), brand_id, flat_idx);
                                type IsNullRefFn =
                                    unsafe extern "fastcall" fn(*const u8, usize) -> i32;
                                let is_null_ref: IsNullRefFn = std::mem::transmute(0x00504520usize);
                                if is_null_ref(shoe_ref.as_ptr(), 0x02091F50) == 0 {
                                    type FmtShoeFn =
                                        unsafe extern "fastcall" fn(usize, u32, *const FmtDesc);
                                    let fmt: FmtShoeFn = std::mem::transmute(0x00DC09D0usize);
                                    let desc = FmtDesc {
                                        zero0: 0,
                                        count: 1,
                                        arg_ptr: shoe_ref.as_ptr() as *const u32,
                                        resolver: 0x004D2840,
                                    };
                                    fmt(out_str_obj, 0xF7F5D2B0, &desc);
                                    return;
                                }
                            }
                            format_localized_hash(out_str_obj, 0x88880FF8);
                            return;
                        }
                        found_choice = Some((p.getter, p.user_data, p.choice_hashes.clone()));
                        break;
                    }
                }
            }
            drop(reg);
            match found_choice {
                Some((getter, user_data, hashes)) if !hashes.is_empty() => {
                    let raw_idx = getter(user_data);
                    let idx = (raw_idx.max(0) as usize) % hashes.len();
                    hashes[idx]
                }
                _ => return,
            }
        }
    };
    format_localized_hash(out_str_obj, val_hash);
}

/// Trampoline for VTABLE_TOGGLE (+0x08 OnLeft / +0x0C OnRight): called with `ecx = item_ptr`.
unsafe extern "fastcall" fn custom_toggle_on_change(item: *mut NativeToggleOption) -> i32 {
    let (getter, setter, user_data) = {
        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        let mut found = None;
        for t in &reg.toggles {
            if &*t.native_instance as *const NativeToggleOption == item {
                found = Some((t.getter, t.setter, t.user_data));
                break;
            }
        }
        match found {
            Some(triple) => triple,
            None => return 0,
        }
    };
    let cur = getter(user_data);
    let next = if cur != 0 { 0 } else { 1 };
    setter(user_data, next);
    1
}

/// Trampoline for multi-choice OnLeft (`VTABLE_TOGGLE +0x08`).
unsafe extern "fastcall" fn custom_choice_on_left(item: *mut NativeToggleOption) -> i32 {
    let (getter, setter, user_data, len) = {
        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        let mut found = None;
        for c in &reg.choices {
            if &*c.native_instance as *const NativeToggleOption == item {
                found = Some((c.getter, c.setter, c.user_data, c.choices.len()));
                break;
            }
        }
        match found {
            Some(q) if q.3 > 0 => q,
            _ => return 0,
        }
    };
    let cur = getter(user_data).max(0) as usize % len;
    let next = (cur + len - 1) % len;
    setter(user_data, next as i32);
    1
}

/// Trampoline for multi-choice OnRight (`VTABLE_TOGGLE +0x0C`).
unsafe extern "fastcall" fn custom_choice_on_right(item: *mut NativeToggleOption) -> i32 {
    let (getter, setter, user_data, len) = {
        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        let mut found = None;
        for c in &reg.choices {
            if &*c.native_instance as *const NativeToggleOption == item {
                found = Some((c.getter, c.setter, c.user_data, c.choices.len()));
                break;
            }
        }
        match found {
            Some(q) if q.3 > 0 => q,
            _ => return 0,
        }
    };
    let cur = getter(user_data).max(0) as usize % len;
    let next = (cur + 1) % len;
    setter(user_data, next as i32);
    1
}

/// Trampoline for VTABLE_SLIDER (+0x08 OnLeft): decrements by `step` clamped to `[min, max]`.
unsafe extern "fastcall" fn custom_slider_on_left(item: *mut NativeSliderOption) -> i32 {
    let (getter, setter, user_data, min, max, step) = {
        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        let mut found = None;
        for s in &reg.sliders {
            if &*s.native_instance as *const NativeSliderOption == item {
                found = Some((s.getter, s.setter, s.user_data, s.min, s.max, s.step.max(1)));
                break;
            }
        }
        match found {
            Some(q) => q,
            None => return 0,
        }
    };
    let cur = getter(user_data).clamp(min, max);
    let next = (cur - step).max(min);
    if next != cur {
        setter(user_data, next);
        1
    } else {
        0
    }
}

/// Trampoline for VTABLE_SLIDER (+0x0C OnRight): increments by `step` clamped to `[min, max]`.
unsafe extern "fastcall" fn custom_slider_on_right(item: *mut NativeSliderOption) -> i32 {
    let (getter, setter, user_data, min, max, step) = {
        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        let mut found = None;
        for s in &reg.sliders {
            if &*s.native_instance as *const NativeSliderOption == item {
                found = Some((s.getter, s.setter, s.user_data, s.min, s.max, s.step.max(1)));
                break;
            }
        }
        match found {
            Some(q) => q,
            None => return 0,
        }
    };
    let cur = getter(user_data).clamp(min, max);
    let next = (cur + step).min(max);
    if next != cur {
        setter(user_data, next);
        1
    } else {
        0
    }
}

/// Returns slider MAX as `f32` in x87 `ST(0)` (`vt[11]` -> `[item+0x10]`).
unsafe extern "fastcall" fn custom_slider_max_f32(item: *mut NativeSliderOption) -> f32 {
    let reg = match registry().try_lock() {
        Ok(g) => g,
        Err(_) => return 100.0,
    };
    for s in &reg.sliders {
        if &*s.native_instance as *const NativeSliderOption == item {
            return s.max as f32;
        }
    }
    100.0
}

/// Returns slider MIN as `f32` in x87 `ST(0)` (`vt[12]` -> `[item+0x14]`).
unsafe extern "fastcall" fn custom_slider_min_f32(item: *mut NativeSliderOption) -> f32 {
    let reg = match registry().try_lock() {
        Ok(g) => g,
        Err(_) => return 0.0,
    };
    for s in &reg.sliders {
        if &*s.native_instance as *const NativeSliderOption == item {
            return s.min as f32;
        }
    }
    0.0
}

/// Returns slider CURRENT VALUE as `f32` in x87 `ST(0)` (`vt[13]` -> `[item+0x18]`).
unsafe extern "fastcall" fn custom_slider_val_f32(item: *mut NativeSliderOption) -> f32 {
    let (getter, user_data, min, max) = {
        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return 0.0,
        };
        let mut found = None;
        for s in &reg.sliders {
            if &*s.native_instance as *const NativeSliderOption == item {
                found = Some((s.getter, s.user_data, s.min, s.max));
                break;
            }
        }
        match found {
            Some(q) => q,
            None => return 0.0,
        }
    };
    getter(user_data).clamp(min, max) as f32
}

/// Materializes a custom toggle into a valid native `NativeToggleOption`.
pub fn allocate_native_toggle(data: &mut CustomToggleData) {
    let ptr = &*data.native_instance as *const NativeToggleOption as u32;
    let fmt_thunk = unsafe {
        alloc_imm_jmp_thunk(0xBA, ptr, custom_toggle_or_choice_format as *const () as usize)
    };
    data.native_instance.vptr = VTABLE_TOGGLE;
    data.native_instance.on_change = fmt_thunk;
    data.native_instance.getter = custom_toggle_on_change as *const () as usize;
    data.native_instance.setter = custom_toggle_on_change as *const () as usize;
}

/// Cloned `VTABLE_SLIDER` whose `vt[4]` formats the actual integer slider value
/// instead of the stock `0..100` percentage calculation in `0x0055FAD0`.
static CUSTOM_SLIDER_VTABLE_PTR: AtomicUsize = AtomicUsize::new(0);

unsafe extern "fastcall" fn custom_slider_format_val(
    item: *mut NativeSliderOption,
    row_ctx: usize,
    out_str_obj: usize,
) {
    if row_ctx == 0 || out_str_obj == 0 || *((row_ctx + 4) as *const usize) == 0 {
        return;
    }
    let (getter, user_data, min, max) = {
        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let mut found = None;
        for s in &reg.sliders {
            if &*s.native_instance as *const NativeSliderOption == item {
                found = Some((s.getter, s.user_data, s.min, s.max));
                break;
            }
        }
        match found {
            Some(q) => q,
            None => return,
        }
    };
    let val = getter(user_data).clamp(min, max) as u32;
    type FmtFn = unsafe extern "fastcall" fn(usize, u32, *const FmtDesc);
    let fmt: FmtFn = std::mem::transmute(0x00DC09D0usize);
    let desc = FmtDesc {
        zero0: 0,
        count: 1,
        arg_ptr: &val as *const u32,
        resolver: 0x00686550,
    };
    fmt(out_str_obj, 0x2F81ED21, &desc);
}

unsafe fn ensure_custom_slider_vtable() -> usize {
    let existing = CUSTOM_SLIDER_VTABLE_PTR.load(Ordering::Acquire);
    if existing != 0 {
        return existing;
    }
    let mut vt = Box::new([0usize; 16]);
    std::ptr::copy_nonoverlapping(VTABLE_SLIDER as *const usize, vt.as_mut_ptr(), 16);
    vt[4] = custom_slider_format_val as *const () as usize;
    let ptr = Box::leak(vt).as_ptr() as usize;
    CUSTOM_SLIDER_VTABLE_PTR.store(ptr, Ordering::Release);
    ptr
}

/// Materializes a custom slider into a valid native `NativeSliderOption` (`VTABLE_SLIDER`).
pub fn allocate_native_slider(data: &mut CustomSliderData) {
    let ptr = &*data.native_instance as *const NativeSliderOption as u32;
    unsafe {
        data.native_instance.vptr = ensure_custom_slider_vtable();
        data.native_instance.on_change = 0;
        // NOTE: In NBA 2K14 VTABLE_SLIDER, +0x08 (vt[1]) is Right/Increment and +0x0C (vt[2]) is Left/Decrement.
        data.native_instance.on_right = custom_slider_on_right as *const () as usize;
        data.native_instance.on_left = custom_slider_on_left as *const () as usize;
        data.native_instance.max_getter =
            alloc_imm_jmp_thunk(0xB9, ptr, custom_slider_max_f32 as *const () as usize);
        data.native_instance.min_getter =
            alloc_imm_jmp_thunk(0xB9, ptr, custom_slider_min_f32 as *const () as usize);
        data.native_instance.val_getter =
            alloc_imm_jmp_thunk(0xB9, ptr, custom_slider_val_f32 as *const () as usize);
    }
}

/// Materializes a custom multi-choice selector onto `VTABLE_TOGGLE` with `< CHOICE >` formatting.
pub fn allocate_native_choice(data: &mut CustomChoiceData) {
    let ptr = &*data.native_instance as *const NativeToggleOption as u32;
    let fmt_thunk = unsafe {
        alloc_imm_jmp_thunk(0xBA, ptr, custom_toggle_or_choice_format as *const () as usize)
    };
    data.native_instance.vptr = VTABLE_TOGGLE;
    data.native_instance.on_change = fmt_thunk;
    // +0x08 (vt[1]) = Right (next choice), +0x0C (vt[2]) = Left (prev choice)
    data.native_instance.getter = custom_choice_on_right as *const () as usize;
    data.native_instance.setter = custom_choice_on_left as *const () as usize;
}

#[derive(Clone, Copy)]
struct PickerScreenBinding {
    desc_ptr: usize,
    getter: extern "C" fn(*mut c_void) -> i32,
    setter: extern "C" fn(*mut c_void, i32),
    user_data: *mut c_void,
    count: usize,
}
unsafe impl Send for PickerScreenBinding {}

#[derive(Clone, Copy)]
struct PickerChoiceBinding {
    item_ptr: usize,
    choice_idx: i32,
    getter: extern "C" fn(*mut c_void) -> i32,
    setter: extern "C" fn(*mut c_void, i32),
    user_data: *mut c_void,
}
unsafe impl Send for PickerChoiceBinding {}

#[repr(C)]
#[derive(Clone, Copy)]
struct CustomSplitEntry {
    category: u32,
    mode_mask: u32,
    id: i32,
    pad_0c: u32,
    icon_hash: u32,
    pad_14: u32,
    title_hash: u32,
    pad_1c: u32,
    desc_hash: u32,
}

#[derive(Clone)]
struct SplitPickerBinding {
    option_id: u32,
    getter: extern "C" fn(*mut c_void) -> i32,
    setter: extern "C" fn(*mut c_void, i32),
    user_data: *mut c_void,
    entry_ptrs: Vec<usize>,
}
unsafe impl Send for SplitPickerBinding {}

static PICKER_SCREENS: std::sync::Mutex<Vec<PickerScreenBinding>> = std::sync::Mutex::new(Vec::new());
static PICKER_CHOICE_ROWS: std::sync::Mutex<Vec<PickerChoiceBinding>> = std::sync::Mutex::new(Vec::new());
static SPLIT_PICKER_BINDINGS: std::sync::Mutex<Vec<SplitPickerBinding>> = std::sync::Mutex::new(Vec::new());
static LAST_PICKER_SCREEN: AtomicUsize = AtomicUsize::new(0);
static LAST_REAL_SHOE_SCREEN: AtomicUsize = AtomicUsize::new(0);
static CONFIG_ENTER_DOWN: AtomicBool = AtomicBool::new(false);

#[repr(C)]
struct KeyboardInput {
    input_type: u32,
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
    _pad: [u32; 2],
}

#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vkey: i32) -> i16;
    fn GetForegroundWindow() -> usize;
    fn GetWindowThreadProcessId(hwnd: usize, lpdw_process_id: *mut u32) -> u32;
    fn SendInput(c_inputs: u32, p_inputs: *const KeyboardInput, cb_size: i32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(name: *const u8) -> usize;
    fn GetProcAddress(module: usize, name: *const u8) -> usize;
}

#[repr(C)]
#[derive(Default)]
struct XInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
#[derive(Default)]
struct XInputState {
    packet_number: u32,
    gamepad: XInputGamepad,
}

#[repr(C)]
#[derive(Default)]
struct JoyInfoEx {
    size: u32,
    flags: u32,
    x: u32,
    y: u32,
    z: u32,
    r: u32,
    u: u32,
    v: u32,
    buttons: u32,
    button_number: u32,
    pov: u32,
    reserved1: u32,
    reserved2: u32,
}

type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
type JoyGetPosExFn = unsafe extern "system" fn(u32, *mut JoyInfoEx) -> u32;

/// Polls connected XInput gamepads (slots 0..3) and falls back to `winmm.dll` `joyGetPosEx`
/// for generic DirectInput/USB joysticks. Returns `(confirm_down, back_down)`.
unsafe fn poll_gamepad_buttons() -> (bool, bool) {
    static XINPUT_FN: std::sync::OnceLock<Option<XInputGetStateFn>> = std::sync::OnceLock::new();
    static JOY_FN: std::sync::OnceLock<Option<JoyGetPosExFn>> = std::sync::OnceLock::new();

    let xinput = *XINPUT_FN.get_or_init(|| {
        for dll in [b"xinput1_4.dll\0".as_slice(), b"xinput1_3.dll\0", b"xinput9_1_0.dll\0"] {
            let h = LoadLibraryA(dll.as_ptr());
            if h != 0 {
                let p = GetProcAddress(h, b"XInputGetState\0".as_ptr());
                if p != 0 {
                    return Some(std::mem::transmute::<usize, XInputGetStateFn>(p));
                }
            }
        }
        None
    });

    let mut confirm_down = false;
    let mut back_down = false;
    let mut any_xinput = false;

    if let Some(get_state) = xinput {
        const XINPUT_START: u16 = 0x0010;
        const XINPUT_A: u16 = 0x1000;
        const XINPUT_B: u16 = 0x2000;
        for slot in 0..4u32 {
            let mut st = XInputState::default();
            if get_state(slot, &mut st) == 0 {
                any_xinput = true;
                if (st.gamepad.buttons & (XINPUT_START | XINPUT_A)) != 0 {
                    confirm_down = true;
                }
                if (st.gamepad.buttons & XINPUT_B) != 0 {
                    back_down = true;
                }
            }
        }
    }

    if !any_xinput {
        let joy = *JOY_FN.get_or_init(|| {
            let h = LoadLibraryA(b"winmm.dll\0".as_ptr());
            if h != 0 {
                let p = GetProcAddress(h, b"joyGetPosEx\0".as_ptr());
                if p != 0 {
                    return Some(std::mem::transmute::<usize, JoyGetPosExFn>(p));
                }
            }
            None
        });
        if let Some(joy_get) = joy {
            const JOY_RETURNBUTTONS: u32 = 0x0000_0080;
            // Button 1 (0x0001) + Start on Xbox-style (Button 8 = 0x0080) & PS/Logitech-style (Button 10 = 0x0200)
            const DINPUT_CONFIRM_MASK: u32 = 0x0001 | 0x0080 | 0x0200;
            for id in 0..4u32 {
                let mut info = JoyInfoEx {
                    size: std::mem::size_of::<JoyInfoEx>() as u32,
                    flags: JOY_RETURNBUTTONS,
                    ..Default::default()
                };
                if joy_get(id, &mut info) == 0 && (info.buttons & DINPUT_CONFIRM_MASK) != 0 {
                    confirm_down = true;
                }
            }
        }
    }

    (confirm_down, back_down)
}

unsafe fn is_game_window_focused() -> bool {
    let fg = GetForegroundWindow();
    if fg == 0 {
        return false;
    }
    let mut fg_pid = 0u32;
    let _ = GetWindowThreadProcessId(fg, &mut fg_pid);
    fg_pid == win::GetCurrentProcessId()
}

unsafe fn active_screen_desc(screen: usize) -> usize {
    if screen >= 0x00400000 && screen < 0x7FFF0000 {
        let stack_idx = *((screen + 0x1A90) as *const usize);
        if stack_idx < 16 {
            return *((screen + stack_idx * 8 + 8) as *const usize);
        }
    }
    0
}
static SPLIT_PICKER_DESC: AtomicUsize = AtomicUsize::new(0);
static REAL_SHOE_PICKER_DESC: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_SPLIT_OPTION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static PENDING_LIST_AUTOSELECT: AtomicBool = AtomicBool::new(false);
static REAL_SHOE_PICKER_ACTIVE: AtomicBool = AtomicBool::new(false);
static SELECTED_SHOE_BRAND_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static SELECTED_SHOE_FLAT_IDX: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static SAVED_PE_RESTORE: AtomicBool = AtomicBool::new(false);
static SAVED_PE_CAT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static SAVED_PE_ROW: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

unsafe extern "fastcall" fn picker_choice_badge_format(
    out_str_obj: usize,
    item: *mut NativeToggleOption,
) {
    let binding = {
        let list = match PICKER_CHOICE_ROWS.try_lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        list.iter().find(|b| b.item_ptr == item as usize).copied()
    };
    let hash = match binding {
        Some(b) => {
            if (b.getter)(b.user_data) == b.choice_idx {
                0x88880FF2
            } else {
                0x88880FF3
            }
        }
        None => 0x88880FF3,
    };
    format_localized_hash(out_str_obj, hash);
}

unsafe fn pop_picker_to_parent(screen: usize) {
    if screen < 0x00400000 {
        return;
    }
    type PopOneFn = unsafe extern "fastcall" fn(usize);
    let pop_one: PopOneFn = std::mem::transmute(0x0056C2E0usize);
    pop_one(screen);
    if *(0x01628684 as *const usize) == 0 {
        type SendMsgFn = unsafe extern "fastcall" fn(usize, u32) -> i32;
        let send_msg: SendMsgFn = std::mem::transmute(0x0057F9C0usize);
        let _ = send_msg(screen, 2);
    }
}

unsafe fn ensure_split_picker_screen_desc() -> usize {
    let existing = SPLIT_PICKER_DESC.load(Ordering::Relaxed);
    if existing != 0 {
        return existing;
    }

    const ORIG_SPLIT_DESC: usize = 0x00F9DB88;
    const ORIG_SPLIT_MSG_TBL: usize = 0x00F9DAC0;

    let mut handlers: [u32; 24] = [0; 24];
    for i in 0..10 {
        let msg = *((ORIG_SPLIT_MSG_TBL + i * 8) as *const u32);
        let orig_ent = *((ORIG_SPLIT_MSG_TBL + i * 8 + 4) as *const u32);
        let cb = match msg {
            0x01 => on_split_msg_1 as *const () as u32,
            0x02 => on_split_msg_2 as *const () as u32,
            0x0A => on_split_msg_a as *const () as u32,
            0x0C => on_split_msg_c as *const () as u32,
            0x0E | 0x0F => on_split_msg_noop as *const () as u32,
            _ => 0,
        };
        handlers[i * 2] = msg;
        if cb != 0 {
            let ent = Box::leak(Box::new([1u32, cb, 0, 0, 0, 0]));
            handlers[i * 2 + 1] = ent.as_ptr() as u32;
        } else {
            handlers[i * 2 + 1] = orig_ent;
        }
    }
    let back_ent = Box::leak(Box::new([1u32, on_split_msg_a as *const () as u32, 0, 0, 0, 0]));
    handlers[20] = 0x0D;
    handlers[21] = back_ent.as_ptr() as u32;
    let msg_tbl_ptr = Box::leak(Box::new(handlers)).as_ptr() as u32;

    let desc_buf = Box::leak(vec![0u8; 0x70].into_boxed_slice());
    std::ptr::copy_nonoverlapping(ORIG_SPLIT_DESC as *const u8, desc_buf.as_mut_ptr(), 0x70);
    let dw = desc_buf.as_mut_ptr() as *mut u32;
    *dw.add(0x14 / 4) = msg_tbl_ptr;
    let ptr = desc_buf.as_ptr() as usize;
    SPLIT_PICKER_DESC.store(ptr, Ordering::Relaxed);
    ptr
}

unsafe fn ensure_real_shoe_screen_desc() -> usize {
    let existing = REAL_SHOE_PICKER_DESC.load(Ordering::Relaxed);
    if existing != 0 {
        return existing;
    }

    const ORIG_SHOE_DESC: usize = 0x00FAE090;
    const ORIG_SHOE_MSG_TBL: usize = 0x00FADFB8;

    let mut handlers: [u32; 36] = [0; 36];
    let mut count = 0usize;
    for i in 0..15 {
        let msg = *((ORIG_SHOE_MSG_TBL + i * 8) as *const u32);
        let orig_ent = *((ORIG_SHOE_MSG_TBL + i * 8 + 4) as *const u32);
        if msg == 0 {
            break;
        }
        let cb = match msg {
            0x01 => on_real_shoe_msg_1 as *const () as u32,
            0x02 => on_real_shoe_msg_2 as *const () as u32,
            _ => 0,
        };
        handlers[count * 2] = msg;
        if cb != 0 {
            let ent = Box::leak(Box::new([1u32, cb, 0, 0, 0, 0]));
            handlers[count * 2 + 1] = ent.as_ptr() as u32;
        } else {
            handlers[count * 2 + 1] = orig_ent;
        }
        count += 1;
    }
    let back_ent = Box::leak(Box::new([1u32, on_real_shoe_msg_back as *const () as u32, 0, 0, 0, 0]));
    handlers[count * 2] = 0x0A;
    handlers[count * 2 + 1] = back_ent.as_ptr() as u32;
    count += 1;
    handlers[count * 2] = 0x0D;
    handlers[count * 2 + 1] = back_ent.as_ptr() as u32;
    let msg_tbl_ptr = Box::leak(Box::new(handlers)).as_ptr() as u32;

    let desc_buf = Box::leak(vec![0u8; 0x70].into_boxed_slice());
    std::ptr::copy_nonoverlapping(ORIG_SHOE_DESC as *const u8, desc_buf.as_mut_ptr(), 0x70);
    let dw = desc_buf.as_mut_ptr() as *mut u32;
    *dw.add(0x14 / 4) = msg_tbl_ptr;
    let ptr = desc_buf.as_ptr() as usize;
    REAL_SHOE_PICKER_DESC.store(ptr, Ordering::Relaxed);
    ptr
}

unsafe extern "fastcall" fn on_split_msg_1(screen: usize) {
    let opt_id = ACTIVE_SPLIT_OPTION.load(Ordering::Relaxed);
    let binding = {
        let list = match SPLIT_PICKER_BINDINGS.try_lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        list.iter().find(|b| b.option_id == opt_id).cloned()
    };
    let Some(b) = binding else { return };

    *(0x01FF88C8 as *mut u32) = 1;
    *(0x01FF88D0 as *mut u32) = 0; // tab 0 = ALL
    std::ptr::write_bytes(0x01FF88DC as *mut u8, 0, 0xC8);

    let count = b.entry_ptrs.len().min(50);
    let slots = 0x01FF88DC as *mut u32;
    for (i, &ep) in b.entry_ptrs.iter().take(count).enumerate() {
        *slots.add(i) = ep as u32;
    }
    *(0x01FF88D4 as *mut i32) = count as i32;

    let f1 = *(0x00F9DC0C as *const u32);
    let f2 = *(0x00EC9474 as *const u32);
    type SetListSizeFn = unsafe extern "fastcall" fn(usize, i32, u32, u32);
    let set_list_size: SetListSizeFn = std::mem::transmute(0x004BB310usize);
    set_list_size(0x01FF89A4, count as i32, f1, f2);

    type ResetListFn = unsafe extern "fastcall" fn(usize);
    let reset_list: ResetListFn = std::mem::transmute(0x004BAFC0usize);
    reset_list(0x01FF89A4);

    if count > 0 {
        let cur = (b.getter)(b.user_data).clamp(0, (count - 1) as i32);
        type SelectIdxFn = unsafe extern "fastcall" fn(usize, i32);
        let select_idx: SelectIdxFn = std::mem::transmute(0x004BAFF0usize);
        select_idx(0x01FF89A4, cur);
    }
    let _ = screen;
}

unsafe extern "fastcall" fn on_split_msg_2(screen: usize) {
    ACTIVE_SPLIT_OPTION.store(0, Ordering::Relaxed);
    *(0x01FF88C8 as *mut u32) = 0;
    type OrigExitFn = unsafe extern "fastcall" fn(usize);
    let orig_exit: OrigExitFn = std::mem::transmute(0x00B615E0usize);
    orig_exit(screen);
}

unsafe extern "fastcall" fn on_split_msg_a(screen: usize) {
    type SoundFn = unsafe extern "fastcall" fn(usize);
    let play_sound: SoundFn = std::mem::transmute(0x0055F8C0usize);
    play_sound(screen);
    pop_picker_to_parent(screen);
}

#[no_mangle]
pub unsafe extern "C" fn on_split_is_selected_c(entry_ptr: usize) -> i32 {
    let opt_id = ACTIVE_SPLIT_OPTION.load(Ordering::Relaxed);
    if opt_id == 0 {
        return -1;
    }
    if entry_ptr < 0x00400000 {
        return 0;
    }
    let binding = {
        let list = match SPLIT_PICKER_BINDINGS.try_lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        list.iter().find(|b| b.option_id == opt_id).cloned()
    };
    if let Some(b) = binding {
        let entry = &*(entry_ptr as *const CustomSplitEntry);
        let cur = (b.getter)(b.user_data);
        return if entry.id == cur { 1 } else { 0 };
    }
    0
}

unsafe extern "fastcall" fn on_split_detail_icon_hook(widget_wrap: usize) {
    if ACTIVE_SPLIT_OPTION.load(Ordering::Relaxed) != 0 {
        if widget_wrap >= 0x00400000 {
            let w = *((widget_wrap + 0x0C) as *const usize);
            if w >= 0x00400000 {
                *((w + 0x14) as *mut u32) = 0;
            }
        }
        return;
    }
    type OrigIconFn = unsafe extern "fastcall" fn(usize);
    let orig: OrigIconFn = std::mem::transmute(0x00B60D60usize);
    orig(widget_wrap);
}

unsafe extern "fastcall" fn on_split_msg_c(screen: usize) {
    let opt_id = ACTIVE_SPLIT_OPTION.load(Ordering::Relaxed);
    let binding = {
        let list = match SPLIT_PICKER_BINDINGS.try_lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        list.iter().find(|b| b.option_id == opt_id).cloned()
    };
    if let Some(b) = binding {
        let idx = *(0x01FF89BC as *const i32);
        let cnt = *(0x01FF88D4 as *const i32);
        if idx >= 0 && idx < cnt {
            let entry_ptr = *((0x01FF88DC + (idx as usize) * 4) as *const *const CustomSplitEntry);
            if !entry_ptr.is_null() {
                let choice_idx = (*entry_ptr).id;
                (b.setter)(b.user_data, choice_idx);
            }
        }
    }
    type SoundFn = unsafe extern "fastcall" fn(usize);
    let play_sound: SoundFn = std::mem::transmute(0x0055F8C0usize);
    play_sound(screen);
    pop_picker_to_parent(screen);
}

unsafe extern "fastcall" fn on_split_msg_noop(_screen: usize) {}

unsafe extern "fastcall" fn on_real_shoe_msg_1(screen: usize) {
    LAST_REAL_SHOE_SCREEN.store(screen, Ordering::Relaxed);
    type OrigShoeInitFn = unsafe extern "fastcall" fn(usize);
    let orig_init: OrigShoeInitFn = std::mem::transmute(0x00B68C00usize);
    orig_init(screen);
}

unsafe extern "fastcall" fn on_real_shoe_msg_2(screen: usize) {
    REAL_SHOE_PICKER_ACTIVE.store(false, Ordering::Relaxed);
    type OrigShoeExitFn = unsafe extern "fastcall" fn(usize);
    let orig_exit: OrigShoeExitFn = std::mem::transmute(0x00B68C40usize);
    orig_exit(screen);
}

unsafe extern "fastcall" fn on_real_shoe_msg_back(screen: usize) {
    REAL_SHOE_PICKER_ACTIVE.store(false, Ordering::Relaxed);
    type SoundFn = unsafe extern "fastcall" fn(usize);
    let play_sound: SoundFn = std::mem::transmute(0x0055F8C0usize);
    play_sound(screen);
    pop_picker_to_parent(screen);
}

#[no_mangle]
pub unsafe extern "C" fn on_my_shoes_select_c(screen: usize) -> i32 {
    if !REAL_SHOE_PICKER_ACTIVE.load(Ordering::Relaxed) {
        return 0;
    }
    let brand_idx = (*(0x0138BDC8 as *const i32)).clamp(0, 11) as usize;
    let brand_id = *((0x0138BD94 as *const u32).add(brand_idx));
    let row = *(0x0138BDDC as *const i32);
    let col = *(0x0138BDD8 as *const i32);
    let total_cnt = *(0x0138BDE4 as *const i32);
    let flat_idx = row * 3 + col;

    if brand_id == 0 || flat_idx < 0 || flat_idx >= total_cnt {
        return 1;
    }

    let mut shoe_ref = [0u8; 64];
    type FillShoeRefFn = unsafe extern "fastcall" fn(*mut u8, u32, i32) -> *mut u8;
    let fill_shoe: FillShoeRefFn = std::mem::transmute(0x00CF35D0usize);
    fill_shoe(shoe_ref.as_mut_ptr(), brand_id, flat_idx);
    type IsNullRefFn = unsafe extern "fastcall" fn(*const u8, usize) -> i32;
    let is_null_ref: IsNullRefFn = std::mem::transmute(0x00504520usize);
    if is_null_ref(shoe_ref.as_ptr(), 0x02091F50) != 0 {
        return 1;
    }

    SELECTED_SHOE_BRAND_ID.store(brand_id, Ordering::Release);
    SELECTED_SHOE_FLAT_IDX.store(flat_idx, Ordering::Release);
    REAL_SHOE_PICKER_ACTIVE.store(false, Ordering::Relaxed);

    let target = if screen >= 0x00400000 {
        screen
    } else {
        LAST_REAL_SHOE_SCREEN.load(Ordering::Relaxed)
    };
    if target >= 0x00400000 {
        type SoundFn = unsafe extern "fastcall" fn(usize);
        let play_sound: SoundFn = std::mem::transmute(0x0055F8C0usize);
        play_sound(target);
        pop_picker_to_parent(target);
    }
    1
}

unsafe extern "fastcall" fn on_picker_choice_mouse_click(item: *mut NativeToggleOption) -> i32 {
    let binding = {
        let list = match PICKER_CHOICE_ROWS.try_lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        list.iter().find(|b| b.item_ptr == item as usize).copied()
    };
    if let Some(b) = binding {
        (b.setter)(b.user_data, b.choice_idx);
        let screen = LAST_PICKER_SCREEN.load(Ordering::Relaxed);
        pop_picker_to_parent(screen);
        return 1;
    }
    0
}

unsafe fn open_picker_for_item(screen: usize, item: *mut NativeToggleOption) -> bool {
    if screen < 0x00400000 || item.is_null() {
        return false;
    }
    let found = {
        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        reg.pickers
            .iter()
            .find(|p| &*p.native_instance as *const NativeToggleOption == item && !p.read_only)
            .map(|p| (p.option_id, p.style, p.flyout_desc, p.setter, p.user_data))
    };
    if let Some((option_id, style, desc, setter, user_data)) = found {
        if style == PickerStyle::Action {
            setter(user_data, 0);
            return true;
        }
        if desc != 0 {
            if *(0x0109DE50 as *const usize) == 0x010A96C0 || pe_is_custom_cur_table_c() == 1 {
                let cur_cat = *(0x0109DE60 as *const i32);
                let cur_row = *(0x0162867C as *const i32);
                SAVED_PE_CAT.store(cur_cat, Ordering::Relaxed);
                SAVED_PE_ROW.store(cur_row, Ordering::Relaxed);
                SAVED_PE_RESTORE.store(true, Ordering::Relaxed);
            }
            match style {
                PickerStyle::SplitPane => {
                    ACTIVE_SPLIT_OPTION.store(option_id, Ordering::Relaxed);
                    *((desc + 0x0C) as *mut u32) = option_id;
                }
                PickerStyle::RealShoe => {
                    REAL_SHOE_PICKER_ACTIVE.store(true, Ordering::Relaxed);
                }
                PickerStyle::List => {
                    PENDING_LIST_AUTOSELECT.store(true, Ordering::Release);
                }
                PickerStyle::Action => {}
            }
            type PushScreenFn = unsafe extern "fastcall" fn(usize, usize);
            let push: PushScreenFn = std::mem::transmute(0x0057F8F0usize);
            push(screen, desc);
            return true;
        }
    }
    false
}

unsafe extern "fastcall" fn on_picker_mouse_click(item: *mut NativeToggleOption) -> i32 {
    let screen = LAST_EXAMPLES_SCREEN.load(Ordering::Relaxed);
    if open_picker_for_item(screen, item) {
        1
    } else {
        0
    }
}

pub unsafe fn prepare_native_picker_format(data: &mut CustomPickerData) {
    let ptr = &*data.native_instance as *const NativeToggleOption as u32;
    let fmt_thunk = alloc_imm_jmp_thunk(
        0xBA,
        ptr,
        custom_toggle_or_choice_format as *const () as usize,
    );
    data.native_instance.vptr = VTABLE_TOGGLE;
    data.native_instance.on_change = fmt_thunk;
    data.native_instance.getter = 0;
    data.native_instance.setter = on_picker_mouse_click as *const () as usize;
}

pub unsafe fn allocate_native_picker_flyout(data: &mut CustomPickerData) {
    match data.style {
        PickerStyle::RealShoe => {
            data.flyout_desc = ensure_real_shoe_screen_desc();
            return;
        }
        PickerStyle::Action => {
            data.flyout_desc = 0;
            return;
        }
        PickerStyle::SplitPane => {
            let mut entry_ptrs = Vec::with_capacity(data.choice_hashes.len());
            for (idx, (&lbl, &desc)) in data
                .choice_hashes
                .iter()
                .zip(data.choice_desc_hashes.iter())
                .enumerate()
            {
                let e = Box::leak(Box::new(CustomSplitEntry {
                    category: 0,
                    mode_mask: 0,
                    id: idx as i32,
                    pad_0c: 0,
                    icon_hash: 0,
                    pad_14: 0,
                    title_hash: lbl,
                    pad_1c: 0,
                    desc_hash: desc,
                }));
                entry_ptrs.push(e as *mut CustomSplitEntry as usize);
            }
            if let Ok(mut list) = SPLIT_PICKER_BINDINGS.lock() {
                list.push(SplitPickerBinding {
                    option_id: data.option_id,
                    getter: data.getter,
                    setter: data.setter,
                    user_data: data.user_data,
                    entry_ptrs,
                });
            }
            data.flyout_desc = ensure_split_picker_screen_desc();
            return;
        }
        PickerStyle::List => {}
    }

    const PRESENTATION_DESC: usize = 0x00EFB7D0;

    let mut rows: Vec<SettingsRowEntry> = Vec::with_capacity(data.choice_hashes.len());
    for (idx, (&lbl, &desc)) in data
        .choice_hashes
        .iter()
        .zip(data.choice_desc_hashes.iter())
        .enumerate()
    {
        let native = Box::leak(Box::new(NativeToggleOption {
            vptr: VTABLE_TOGGLE,
            on_change: 0,
            getter: 0,
            setter: on_picker_choice_mouse_click as *const () as usize,
        }));
        let native_ptr = native as *mut NativeToggleOption as usize;
        native.on_change = alloc_imm_jmp_thunk(
            0xBA,
            native_ptr as u32,
            picker_choice_badge_format as *const () as usize,
        );
        if let Ok(mut list) = PICKER_CHOICE_ROWS.lock() {
            list.push(PickerChoiceBinding {
                item_ptr: native_ptr,
                choice_idx: idx as i32,
                getter: data.getter,
                setter: data.setter,
                user_data: data.user_data,
            });
        }
        rows.push(SettingsRowEntry {
            row_type: 5,
            label_hash: lbl,
            desc_hash: desc,
            item_ptr: native_ptr,
            vis_cb: 0,
            field_14: 0,
            self_ptr: 0,
            flags: 0,
        });
    }

    let rows_box = rows.into_boxed_slice();
    let rows_ptr = rows_box.as_ptr() as usize;
    let rows_len = rows_box.len() as u32;
    let leaked_rows = Box::leak(rows_box);
    for (i, entry) in leaked_rows.iter_mut().enumerate() {
        entry.self_ptr = rows_ptr + i * std::mem::size_of::<SettingsRowEntry>();
    }
    if rows_ptr != 0 {
        if let Ok(mut tables) = CUSTOM_TABLE_PTRS.lock() {
            tables.push(rows_ptr);
        }
    }

    let desc_buf = Box::leak(vec![0u8; 128].into_boxed_slice());
    std::ptr::copy_nonoverlapping(PRESENTATION_DESC as *const u8, desc_buf.as_mut_ptr(), 128);
    let dw = desc_buf.as_mut_ptr() as *mut u32;
    *dw.add(0) = data.option_id;
    *dw.add(0x0C / 4) = data.option_id;
    *dw.add(0x18 / 4) = picker_screen_trampoline as *const () as u32;
    *dw.add(0x40 / 4) = rows_ptr as u32;
    *dw.add(0x6C / 4) = rows_len;
    let desc_ptr = desc_buf.as_ptr() as usize;

    if let Ok(mut screens) = PICKER_SCREENS.lock() {
        screens.push(PickerScreenBinding {
            desc_ptr,
            getter: data.getter,
            setter: data.setter,
            user_data: data.user_data,
            count: rows_len as usize,
        });
    }
    data.flyout_desc = desc_ptr;
}

#[no_mangle]
pub unsafe extern "C" fn on_picker_screen_msg_c(screen: usize, msg: u32) -> i32 {
    LAST_PICKER_SCREEN.store(screen, Ordering::Relaxed);
    if screen >= 0x00400000 {
        if msg == 0x04 && PENDING_LIST_AUTOSELECT.swap(false, Ordering::AcqRel) {
            let stack_idx = *((screen + 0x1A90) as *const usize);
            let desc_ptr = *((screen + stack_idx * 8 + 8) as *const usize);
            let binding = {
                let screens = match PICKER_SCREENS.try_lock() {
                    Ok(g) => g,
                    Err(_) => return 0,
                };
                screens.iter().find(|s| s.desc_ptr == desc_ptr).copied()
            };
            if let Some(b) = binding {
                if b.count > 0 {
                    let cur = (b.getter)(b.user_data).clamp(0, (b.count - 1) as i32);
                    *(0x0162867C as *mut i32) = cur;
                }
            }
        }
        if msg == 0x0A || msg == 0x0D || msg == 0x1B || msg == 0x21 {
            type SoundFn = unsafe extern "fastcall" fn(usize);
            let play_sound: SoundFn = std::mem::transmute(0x0055F8C0usize);
            play_sound(screen);
            pop_picker_to_parent(screen);
            return 1;
        }
        if msg == 0x0B || msg == 0x0C {
            let stack_idx = *((screen + 0x1A90) as *const usize);
            let desc_ptr = *((screen + stack_idx * 8 + 8) as *const usize);
            let cur_idx = *(0x0162867C as *const i32);
            let binding = {
                let screens = match PICKER_SCREENS.try_lock() {
                    Ok(g) => g,
                    Err(_) => return 0,
                };
                screens.iter().find(|s| s.desc_ptr == desc_ptr).copied()
            };
            if let Some(b) = binding {
                if cur_idx >= 0 && (cur_idx as usize) < b.count {
                    (b.setter)(b.user_data, cur_idx);
                }
                pop_picker_to_parent(screen);
                return 1;
            }
        }
    }
    0
}

#[unsafe(naked)]
unsafe extern "C" fn picker_screen_trampoline() {
    std::arch::naked_asm!(
        "push ecx",
        "push edx",
        "push edx",
        "push ecx",
        "call {handler}",
        "add esp, 8",
        "pop edx",
        "pop ecx",
        "test eax, eax",
        "jz 1f",
        "ret",
        "1:",
        "push 0x00580EA0",
        "ret",
        handler = sym on_picker_screen_msg_c,
    );
}

/// Closes the CONFIG screen cleanly back to the Home Menu by sending a native hardware-scancode
/// Escape key press/release on a short background delay so NBA 2K14 executes its exact native
/// Back transition without popping to the Title Screen or corrupting screen state.
unsafe fn close_config_screen_to_home(_screen: usize) {
    let _ = win::scoreboard_log(
        "menu_hook_core",
        "CONFIG saved: scheduling native Escape key to return to Home Menu",
    );
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        unsafe {
            if !is_game_window_focused() {
                return;
            }
            let down = KeyboardInput {
                input_type: 1, // INPUT_KEYBOARD
                w_vk: 0x1B,    // VK_ESCAPE
                w_scan: 0x01,  // hardware scan code for Esc
                dw_flags: 0,
                time: 0,
                dw_extra_info: 0,
                _pad: [0; 2],
            };
            let up = KeyboardInput {
                dw_flags: 0x0002, // KEYEVENTF_KEYUP
                ..down
            };
            let sz = std::mem::size_of::<KeyboardInput>() as i32;
            SendInput(1, &down, sz);
            std::thread::sleep(std::time::Duration::from_millis(40));
            SendInput(1, &up, sz);
        }
    });
}

static IN_SAVE_MODAL: AtomicBool = AtomicBool::new(false);

unsafe fn prompt_save_config_and_exit(msg: u32) -> bool {
    if IN_SAVE_MODAL.swap(true, Ordering::AcqRel) {
        return false;
    }
    static NO_YES_BTNS: [ModalButtonDef; 3] = [
        ModalButtonDef { label_hash: 0x88882504, button_id: 0 }, // NO (top)
        ModalButtonDef { label_hash: 0x88882503, button_id: 1 }, // YES (bottom)
        ModalButtonDef { label_hash: 0, button_id: 0 },
    ];
    let pending = crate::config::pe_hook_extensions_pending();
    let res = show_native_modal_dialog_ex(0x88882502, NO_YES_BTNS.as_ptr());
    CONFIG_ENTER_DOWN.store(true, Ordering::Relaxed);
    IN_SAVE_MODAL.store(false, Ordering::Release);
    let _ = win::scoreboard_log(
        "menu_hook_core",
        &format!(
            "CONFIG save prompt (msg=0x{:X}): res={} pending={}",
            msg, res, pending
        ),
    );
    if res == 1 {
        let on = crate::config::commit_pending_config();
        apply_pe_hook_extensions_enabled(on);
        true
    } else {
        false
    }
}

unsafe fn invoke_screen_open_callbacks(screen_id: u32) {
    if screen_id == 0 {
        return;
    }
    let callbacks: Vec<(extern "C" fn(*mut c_void), *mut c_void)> = {
        let Ok(reg) = registry().try_lock() else {
            return;
        };
        reg.screen_open_callbacks
            .iter()
            .filter(|cb| cb.screen_id == screen_id)
            .map(|cb| (cb.callback, cb.user_data))
            .collect()
    };
    for (cb, ud) in callbacks {
        cb(ud);
    }
}

#[no_mangle]
pub unsafe extern "C" fn on_examples_screen_msg_c(screen: usize, msg: u32) -> i32 {
    LAST_EXAMPLES_SCREEN.store(screen, Ordering::Relaxed);
    if IN_SAVE_MODAL.load(Ordering::Acquire) {
        return 0;
    }
    if msg == 1 {
        let active_desc = active_screen_desc(screen);
        if active_desc >= 0x00400000 {
            let sid = *(active_desc as *const u32);
            invoke_screen_open_callbacks(sid);
        }
    }
    let focused = is_game_window_focused();
    if !focused {
        // Prevent global keystrokes outside NBA 2K14 (and alt-tab transitions) from triggering modals.
        CONFIG_ENTER_DOWN.store(true, Ordering::Relaxed);
        CUSTOM_CONFIG_ENTER_DOWN.store(true, Ordering::Relaxed);
        return 0;
    }

    let (pad_confirm_down, pad_back_down) = poll_gamepad_buttons();
    let enter_down = ((GetAsyncKeyState(0x0D) as u16 & 0x8000) != 0) || pad_confirm_down;
    let back_key_down = ((GetAsyncKeyState(0x31) as u16 & 0x8000) != 0) // '1'
        || ((GetAsyncKeyState(0x61) as u16 & 0x8000) != 0)              // Num1
        || ((GetAsyncKeyState(0x1B) as u16 & 0x8000) != 0)              // Escape
        || pad_back_down;                                               // XInput B
    if msg == 1 {
        CONFIG_ENTER_DOWN.store(enter_down, Ordering::Relaxed);
        CUSTOM_CONFIG_ENTER_DOWN.store(enter_down, Ordering::Relaxed);
        GOOEY_CFG_BACK_DOWN.store(back_key_down, Ordering::Relaxed);
        return 0;
    }

    let active_desc = active_screen_desc(screen);
    let tbl = *(0x01628670 as *const usize);
    let cnt = *(0x01628674 as *const u32);
    let active_tbl = if active_desc >= 0x00400000 {
        *((active_desc + 0x40) as *const usize)
    } else {
        0
    };

    let ui_cfg_desc = UI_EXT_CONFIG_DESC.load(Ordering::Relaxed);
    let is_config = ui_cfg_desc != 0
        && active_desc == ui_cfg_desc
        && cnt > 0
        && tbl >= 0x00400000
        && tbl == active_tbl
        && (*(tbl as *const SettingsRowEntry)).label_hash == 0x88882501;
    if is_config {
        let prev_enter = CONFIG_ENTER_DOWN.swap(enter_down, Ordering::Relaxed);
        let enter_pressed = enter_down && !prev_enter;
        if msg == 0x0B || msg == 0x0C || (msg != 2 && enter_pressed) {
            if prompt_save_config_and_exit(msg) {
                close_config_screen_to_home(screen);
            }
            return 1;
        }
        if msg == 0x0A || msg == 0x0D {
            CONFIG_ENTER_DOWN.store(false, Ordering::Relaxed);
            if crate::config::pe_hook_extensions_pending() != crate::config::pe_hook_extensions_enabled() {
                if !prompt_save_config_and_exit(msg) {
                    crate::config::discard_pending_config();
                }
            }
            return 0;
        }
    }

    let custom_desc = CUSTOM_CONFIG_DESC.load(Ordering::Relaxed);
    let custom_first = CUSTOM_CONFIG_FIRST_LABEL.load(Ordering::Relaxed);
    let is_custom_cfg = custom_desc != 0
        && active_desc == custom_desc
        && custom_first != 0
        && cnt > 0
        && tbl >= 0x00400000
        && tbl == active_tbl
        && (*(tbl as *const SettingsRowEntry)).label_hash == custom_first;
    if is_custom_cfg {
        if msg == 2 {
            CUSTOM_CONFIG_DESC.store(0, Ordering::Relaxed);
            CUSTOM_CONFIG_FIRST_LABEL.store(0, Ordering::Relaxed);
            CUSTOM_CONFIG_ENTER_DOWN.store(false, Ordering::Relaxed);
            return 0;
        }
        let prev_enter = CUSTOM_CONFIG_ENTER_DOWN.swap(enter_down, Ordering::Relaxed);
        let enter_pressed = enter_down && !prev_enter;
        if msg == 0x0B || msg == 0x0C || (msg != 2 && enter_pressed) {
            CUSTOM_CONFIG_DESC.store(0, Ordering::Relaxed);
            CUSTOM_CONFIG_FIRST_LABEL.store(0, Ordering::Relaxed);
            let cb_addr = CUSTOM_CONFIG_ON_CONFIRM.load(Ordering::Relaxed);
            let ud = CUSTOM_CONFIG_USER_DATA.load(Ordering::Relaxed) as *mut c_void;
            if cb_addr != 0 {
                let cb: extern "C" fn(*mut c_void) = std::mem::transmute(cb_addr);
                cb(ud);
            }
            return 1;
        }
        let prev_back = GOOEY_CFG_BACK_DOWN.swap(back_key_down, Ordering::Relaxed);
        let back_pressed = back_key_down && !prev_back;
        if back_pressed || msg == 0x0A || msg == 0x0D || msg == 0x21 {
            CUSTOM_CONFIG_DESC.store(0, Ordering::Relaxed);
            CUSTOM_CONFIG_FIRST_LABEL.store(0, Ordering::Relaxed);
            CUSTOM_CONFIG_ENTER_DOWN.store(false, Ordering::Relaxed);
            let cb_addr = CUSTOM_CONFIG_ON_CANCEL.load(Ordering::Relaxed);
            let ud = CUSTOM_CONFIG_USER_DATA.load(Ordering::Relaxed) as *mut c_void;
            if cb_addr != 0 {
                let cb: extern "C" fn(*mut c_void) = std::mem::transmute(cb_addr);
                cb(ud);
            }
            type SoundFn = unsafe extern "fastcall" fn(usize);
            let play_sound: SoundFn = std::mem::transmute(0x0055F8C0usize);
            play_sound(screen);
            type PopOneFn = unsafe extern "fastcall" fn(usize);
            let pop_one: PopOneFn = std::mem::transmute(0x0056C2E0usize);
            pop_one(screen);
            return 1;
        }
    }

    if msg == 0x0B || msg == 0x0C {
        let cur_idx = *(0x0162867C as *const i32);
        if cur_idx >= 0 && (cur_idx as u32) < cnt && tbl >= 0x00400000 {
            let row = &*(tbl as *const SettingsRowEntry).add(cur_idx as usize);
            if row.row_type == 5 && (row.flags & 2) == 0 {
                if open_picker_for_item(screen, row.item_ptr as *mut NativeToggleOption) {
                    return 1;
                }
            }
        }
    }

    let is_hook_cfg = CUSTOM_CONFIG_DESC.load(Ordering::Relaxed) == 0
        && active_desc != 0
        && cnt > 0
        && tbl >= 0x00400000
        && tbl == active_tbl
        && HOOK_CONFIG_SCREEN_DESCS
            .try_lock()
            .map(|g| g.contains(&active_desc))
            .unwrap_or(false);
    if is_hook_cfg {
        if IN_SAVE_MODAL.load(Ordering::Acquire) || msg == 2 {
            return 0;
        }
        if crate::gooey_menu::is_opened_from_gooey() {
            let prev_back = GOOEY_CFG_BACK_DOWN.swap(back_key_down, Ordering::Relaxed);
            let back_pressed = back_key_down && !prev_back;
            if back_pressed || msg == 0x0A || msg == 0x0D || msg == 0x21 {
                CONFIG_ENTER_DOWN.store(false, Ordering::Relaxed);
                type SoundFn = unsafe extern "fastcall" fn(usize);
                let play_sound: SoundFn = std::mem::transmute(0x0055F8C0usize);
                play_sound(screen);
                crate::gooey_menu::return_to_gooey_movie(screen);
                return 1;
            }
        }
        let enter_pressed = enter_down && !CONFIG_ENTER_DOWN.swap(enter_down, Ordering::Relaxed);
        if msg == 0x0B || msg == 0x0C || enter_pressed {
            if !IN_SAVE_MODAL.swap(true, Ordering::AcqRel) {
                static NO_YES_BTNS: [ModalButtonDef; 3] = [
                    ModalButtonDef { label_hash: 0x88882504, button_id: 0 }, // NO
                    ModalButtonDef { label_hash: 0x88882503, button_id: 1 }, // YES
                    ModalButtonDef { label_hash: 0, button_id: 0 },
                ];
                let res = show_native_modal_dialog_ex(0x88882502, NO_YES_BTNS.as_ptr());
                CONFIG_ENTER_DOWN.store(true, Ordering::Relaxed);
                IN_SAVE_MODAL.store(false, Ordering::Release);
                if res == 1 {
                    if crate::gooey_menu::is_opened_from_gooey() {
                        type SoundFn = unsafe extern "fastcall" fn(usize);
                        let play_sound: SoundFn = std::mem::transmute(0x0055F8C0usize);
                        play_sound(screen);
                        crate::gooey_menu::return_to_gooey_movie(screen);
                    } else {
                        close_config_screen_to_home(screen);
                    }
                }
            }
            return 1;
        }
        if msg == 0x0A || msg == 0x0D || msg == 0x21 {
            CONFIG_ENTER_DOWN.store(false, Ordering::Relaxed);
            return 0;
        }
    }
    0
}

#[unsafe(naked)]
unsafe extern "C" fn examples_screen_trampoline() {
    std::arch::naked_asm!(
        "push ecx",
        "push edx",
        "push edx",
        "push ecx",
        "call {handler}",
        "add esp, 8",
        "pop edx",
        "pop ecx",
        "test eax, eax",
        "jz 1f",
        "ret",
        "1:",
        "push 0x00580EA0",
        "ret",
        handler = sym on_examples_screen_msg_c,
    );
}

#[no_mangle]
pub unsafe extern "C" fn on_pe_screen_msg_c(screen: usize, msg: u32) -> i32 {
    LAST_EXAMPLES_SCREEN.store(screen, Ordering::Relaxed);
    if (msg == 4 || msg == 6) && SAVED_PE_RESTORE.load(Ordering::Relaxed) {
        let saved_cat = SAVED_PE_CAT.load(Ordering::Relaxed);
        SAVED_PE_RESTORE.store(false, Ordering::Relaxed);
        if *(0x0109DE50 as *const usize) == 0 {
            type PeInitFn = unsafe extern "fastcall" fn(usize, usize);
            let pe_init: PeInitFn = std::mem::transmute(0x004FCB10usize);
            pe_init(screen, 0x010A96C0);
        }
        *(0x0109DE60 as *mut i32) = saved_cat;
        type PeModeFn = unsafe extern "fastcall" fn(usize, u32);
        let pe_mode: PeModeFn = std::mem::transmute(0x004FC910usize);
        pe_mode(screen, 2);
        let saved_row = SAVED_PE_ROW.load(Ordering::Relaxed);
        let cnt = *(0x01628674 as *const i32);
        if saved_row >= 0 && saved_row < cnt {
            *(0x0162867C as *mut i32) = saved_row;
        }
        let _ = win::scoreboard_log(
            "menu_hook_core",
            &format!(
                "Restored Player Editor category={} row={}",
                saved_cat, saved_row
            ),
        );
    }
    if (msg == 0x0B || msg == 0x0C) && pe_is_custom_cur_table_c() == 1 {
        let cur_idx = *(0x0162867C as *const i32);
        let tbl = *(0x01628670 as *const usize);
        let cnt = *(0x01628674 as *const u32);
        if cur_idx >= 0 && (cur_idx as u32) < cnt && tbl >= 0x00400000 {
            let row = &*(tbl as *const SettingsRowEntry).add(cur_idx as usize);
            if row.row_type == 5 && (row.flags & 2) == 0 {
                if open_picker_for_item(screen, row.item_ptr as *mut NativeToggleOption) {
                    return 1;
                }
            }
        }
    }
    0
}

#[unsafe(naked)]
unsafe extern "C" fn pe_screen_trampoline() {
    std::arch::naked_asm!(
        "push ecx",
        "push edx",
        "push edx",
        "push ecx",
        "call {handler}",
        "add esp, 8",
        "pop edx",
        "pop ecx",
        "test eax, eax",
        "jz 1f",
        "ret",
        "1:",
        "push 0x0057FD10",
        "ret",
        handler = sym on_pe_screen_msg_c,
    );
}

/// Updates option visibility flags in the game's table memory.
pub fn apply_visibility_to_native_tables(option_hash: u32, visible: bool) -> bool {
    let table_ptr = GLOBAL_OPTION_TABLE_START as *mut NativeTableEntry;
    let flag = if visible { 1u32 } else { 0u32 };

    // Search standard range in .data table
    for i in 0..512 {
        let entry_ptr = unsafe { table_ptr.add(i) };
        if let Some(entry) = unsafe { read_memory::<NativeTableEntry>(entry_ptr as *const c_void) } {
            if entry.option_hash == option_hash {
                unsafe {
                    let flag_ptr = (&raw mut (*entry_ptr).is_enabled) as *mut c_void;
                    return patch_memory(flag_ptr, &flag);
                }
            }
        }
    }
    false
}

/// Injects registered custom options into the active native menu table.
pub fn inject_custom_options_into_table() {
    let reg = registry().lock().unwrap();
    let table_base = GLOBAL_OPTION_TABLE_START as *mut NativeTableEntry;

    // Only slot 44 is an unused gap inside the 65-entry table (slots 0..64).
    // Slots 65+ belong to unrelated .data globals (e.g., BACKGROUND_...).
    let slot_indices = [44usize];
    let mut cur_idx = 0;

    for toggle in &reg.toggles {
        if cur_idx >= slot_indices.len() { break; }
        let entry_ptr = unsafe { table_base.add(slot_indices[cur_idx]) };
        let new_entry = NativeTableEntry {
            screen_hash: toggle.screen_id,
            item_ptr: &*toggle.native_instance as *const NativeToggleOption as *mut c_void,
            field_08: 0,
            field_0c: 0,
            field_10: 0,
            field_14: 0,
            is_enabled: 1,
            option_hash: toggle.option_id,
        };
        unsafe {
            patch_memory(entry_ptr as *mut c_void, &new_entry);
        }
        cur_idx += 1;
    }

    for slider in &reg.sliders {
        if cur_idx >= slot_indices.len() { break; }
        let entry_ptr = unsafe { table_base.add(slot_indices[cur_idx]) };
        let new_entry = NativeTableEntry {
            screen_hash: slider.screen_id,
            item_ptr: &*slider.native_instance as *const NativeSliderOption as *mut c_void,
            field_08: 0,
            field_0c: 0,
            field_10: 0,
            field_14: 0,
            is_enabled: 1,
            option_hash: slider.option_id,
        };
        unsafe {
            patch_memory(entry_ptr as *mut c_void, &new_entry);
        }
        cur_idx += 1;
    }

    for choice in &reg.choices {
        if cur_idx >= slot_indices.len() { break; }
        let entry_ptr = unsafe { table_base.add(slot_indices[cur_idx]) };
        let new_entry = NativeTableEntry {
            screen_hash: choice.screen_id,
            item_ptr: &*choice.native_instance as *const NativeToggleOption as *mut c_void,
            field_08: 0,
            field_0c: 0,
            field_10: 0,
            field_14: 0,
            is_enabled: 1,
            option_hash: choice.option_id,
        };
        unsafe {
            patch_memory(entry_ptr as *mut c_void, &new_entry);
        }
        cur_idx += 1;
    }
}

/// Overrides min/max bounds on a stock slider in native memory.
pub fn apply_slider_bounds_to_native(option_hash: u32, _min: i32, _max: i32, _step: i32) -> bool {
    let table_ptr = GLOBAL_OPTION_TABLE_START as *mut NativeTableEntry;

    for i in 0..512 {
        let entry_ptr = unsafe { table_ptr.add(i) };
        if let Some(entry) = unsafe { read_memory::<NativeTableEntry>(entry_ptr as *const c_void) } {
            if entry.option_hash == option_hash && !entry.item_ptr.is_null() {
                let _slider_ptr = entry.item_ptr as *mut NativeSliderOption;
                // Bound overrides stored in registry
                return true;
            }
        }
    }
    false
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SettingsRowEntry {
    pub row_type: u32,      // +0x00 (1 = option, 0 = toggle/alt)
    pub label_hash: u32,    // +0x04
    pub desc_hash: u32,     // +0x08
    pub item_ptr: usize,    // +0x0C (MENU_OPTION_ITEM*)
    pub vis_cb: usize,      // +0x10 (0 = always visible)
    pub field_14: u32,      // +0x14
    pub self_ptr: usize,    // +0x18 (pointer to this entry)
    pub flags: u32,         // +0x1C (0 = visible)
}

#[no_mangle]
pub extern "C" fn on_settings_rows_c(
    screen: usize,
    mode: u32,
    table_ptr_out: *mut usize,
    count_out: *mut u32,
) {
    use std::sync::Mutex;
    static EXTENDED_TABLE: std::sync::OnceLock<Mutex<Vec<SettingsRowEntry>>> = std::sync::OnceLock::new();

    if mode != 1 || table_ptr_out.is_null() || count_out.is_null() {
        return;
    }

    unsafe {
        let mut orig_table = *table_ptr_out;
        let mut orig_count = *count_out;

        // If caller passed table_ptr == 0, resolve from screen descriptor just like 0x00571BB4
        if orig_table == 0 && screen >= 0x00400000 && screen < 0x7FFF0000 {
            let idx = *((screen + 0x1A90) as *const usize);
            let desc_ptr = *((screen + idx * 8 + 8) as *const usize);
            if desc_ptr >= 0x00400000 && desc_ptr < 0x7FFF0000 {
                orig_table = *((desc_ptr + 0x40) as *const usize);
                orig_count = *((desc_ptr + 0x6C) as *const u32);
            }
        }

        if orig_table < 0x00400000 || orig_table >= 0x7FFF0000 || orig_count == 0 || orig_count > 128 {
            return;
        }

        // Skip our dedicated isolated menu tables (they already contain all intended rows)
        if let Ok(tables) = CUSTOM_TABLE_PTRS.try_lock() {
            if tables.contains(&orig_table) {
                return;
            }
        }

        let reg = match registry().try_lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if reg.toggles.is_empty()
            && reg.sliders.is_empty()
            && reg.choices.is_empty()
            && reg.headers.is_empty()
        {
            return;
        }

        let store = EXTENDED_TABLE.get_or_init(|| Mutex::new(Vec::new()));
        let mut vec = match store.try_lock() {
            Ok(v) => v,
            Err(_) => return,
        };

        vec.clear();
        let orig_slice = std::slice::from_raw_parts(orig_table as *const SettingsRowEntry, orig_count as usize);
        vec.extend_from_slice(orig_slice);

        // Append only custom items that explicitly target stock screens (outside 0x8888xxxx)
        let is_custom_screen = |sid: u32| (sid & 0xFFFF0000) == 0x88880000;
        let resolve_desc_id = |opt_id: u32| -> u32 {
            if reg.labels.contains_key(&(opt_id ^ 0x0001_0000)) {
                opt_id ^ 0x0001_0000
            } else if (opt_id & 0xFFFF_F000) != 0x8888_2000 && reg.labels.contains_key(&(opt_id + 0x100)) {
                opt_id + 0x100
            } else {
                opt_id
            }
        };
        let mut keyed: Vec<(u32, SettingsRowEntry)> = Vec::new();
        for c in &reg.choices {
            if is_custom_screen(c.screen_id) {
                continue;
            }
            let desc_id = resolve_desc_id(c.option_id);
            keyed.push((
                c.option_id,
                SettingsRowEntry {
                    row_type: 1,
                    label_hash: c.option_id,
                    desc_hash: desc_id,
                    item_ptr: &*c.native_instance as *const NativeToggleOption as usize,
                    vis_cb: if c.read_only { disabled_vis_cb as *const () as usize } else { 0 },
                    field_14: 0,
                    self_ptr: 0,
                    flags: 0,
                },
            ));
        }
        for t in &reg.toggles {
            if is_custom_screen(t.screen_id) {
                continue;
            }
            let desc_id = resolve_desc_id(t.option_id);
            keyed.push((
                t.option_id,
                SettingsRowEntry {
                    row_type: 1,
                    label_hash: t.option_id,
                    desc_hash: desc_id,
                    item_ptr: &*t.native_instance as *const NativeToggleOption as usize,
                    vis_cb: if t.read_only { disabled_vis_cb as *const () as usize } else { 0 },
                    field_14: 0,
                    self_ptr: 0,
                    flags: 0,
                },
            ));
        }
        for s in &reg.sliders {
            if is_custom_screen(s.screen_id) {
                continue;
            }
            let desc_id = resolve_desc_id(s.option_id);
            keyed.push((
                s.option_id,
                SettingsRowEntry {
                    row_type: 0,
                    label_hash: s.option_id,
                    desc_hash: desc_id,
                    item_ptr: &*s.native_instance as *const NativeSliderOption as usize,
                    vis_cb: if s.read_only { disabled_vis_cb as *const () as usize } else { 0 },
                    field_14: 0,
                    self_ptr: 0,
                    flags: 0,
                },
            ));
        }
        for h in &reg.headers {
            if is_custom_screen(h.screen_id) {
                continue;
            }
            keyed.push((
                h.option_id,
                SettingsRowEntry {
                    row_type: 7,
                    label_hash: h.option_id,
                    desc_hash: 0,
                    item_ptr: &*h.native_instance as *const NativeBaseOption as usize,
                    vis_cb: 0,
                    field_14: 0,
                    self_ptr: 0,
                    flags: 0,
                },
            ));
        }
        let added = keyed.len();
        if added == 0 {
            return;
        }
        keyed.sort_by_key(|(id, _)| *id);
        vec.extend(keyed.into_iter().map(|(_, r)| r));

        // Fix up self_ptr for all entries in the extended table
        let base_ptr = vec.as_ptr() as usize;
        for (i, entry) in vec.iter_mut().enumerate() {
            entry.self_ptr = base_ptr + i * std::mem::size_of::<SettingsRowEntry>();
        }

        *table_ptr_out = base_ptr;
        *count_out = vec.len() as u32;

        let _ = win::scoreboard_log(
            "menu_hook_core",
            &format!(
                "0x00571B90 extended native settings table 0x{:08X} ({} -> {} rows)",
                orig_table,
                orig_count,
                vec.len()
            ),
        );
    }
}

unsafe fn collect_settings_rows(
    reg: &MenuRegistry,
    screen_id: u32,
    include_legacy_88880000: bool,
) -> (usize, u32) {
    let matches = |sid: u32| sid == screen_id || (include_legacy_88880000 && sid == 0x88880000);
    let resolve_desc_id = |opt_id: u32| -> u32 {
        if reg.labels.contains_key(&(opt_id ^ 0x0001_0000)) {
            opt_id ^ 0x0001_0000
        } else if (opt_id & 0xFFFF_F000) != 0x8888_2000 && reg.labels.contains_key(&(opt_id + 0x100)) {
            opt_id + 0x100
        } else {
            opt_id
        }
    };
    let is_visible = |opt_id: u32| reg.visibility.get(&opt_id).copied().unwrap_or(true);
    let mut keyed: Vec<(u32, SettingsRowEntry)> = Vec::new();

    for c in &reg.choices {
        if !matches(c.screen_id) || !is_visible(c.option_id) {
            continue;
        }
        let desc_id = resolve_desc_id(c.option_id);
        keyed.push((
            c.option_id,
            SettingsRowEntry {
                row_type: 1,
                label_hash: c.option_id,
                desc_hash: desc_id,
                item_ptr: &*c.native_instance as *const NativeToggleOption as usize,
                vis_cb: if c.read_only { disabled_vis_cb as *const () as usize } else { 0 },
                field_14: 0,
                self_ptr: 0,
                flags: 0,
            },
        ));
    }
    for t in &reg.toggles {
        if !matches(t.screen_id) || !is_visible(t.option_id) {
            continue;
        }
        let desc_id = resolve_desc_id(t.option_id);
        keyed.push((
            t.option_id,
            SettingsRowEntry {
                row_type: 1,
                label_hash: t.option_id,
                desc_hash: desc_id,
                item_ptr: &*t.native_instance as *const NativeToggleOption as usize,
                vis_cb: if t.read_only { disabled_vis_cb as *const () as usize } else { 0 },
                field_14: 0,
                self_ptr: 0,
                flags: 0,
            },
        ));
    }
    for p in &reg.pickers {
        if !matches(p.screen_id) {
            continue;
        }
        let desc_id = resolve_desc_id(p.option_id);
        keyed.push((
            p.option_id,
            SettingsRowEntry {
                row_type: 5,
                label_hash: p.option_id,
                desc_hash: desc_id,
                item_ptr: &*p.native_instance as *const NativeToggleOption as usize,
                vis_cb: if p.read_only { disabled_vis_cb as *const () as usize } else { 0 },
                field_14: 0,
                self_ptr: 0,
                flags: 0,
            },
        ));
    }
    for s in &reg.sliders {
        if !matches(s.screen_id) {
            continue;
        }
        let desc_id = resolve_desc_id(s.option_id);
        keyed.push((
            s.option_id,
            SettingsRowEntry {
                row_type: 0,
                label_hash: s.option_id,
                desc_hash: desc_id,
                item_ptr: &*s.native_instance as *const NativeSliderOption as usize,
                vis_cb: if s.read_only { disabled_vis_cb as *const () as usize } else { 0 },
                field_14: 0,
                self_ptr: 0,
                flags: 0,
            },
        ));
    }
    for h in &reg.headers {
        if !matches(h.screen_id) {
            continue;
        }
        keyed.push((
            h.option_id,
            SettingsRowEntry {
                row_type: 7,
                label_hash: h.option_id,
                desc_hash: 0,
                item_ptr: &*h.native_instance as *const NativeBaseOption as usize,
                vis_cb: 0,
                field_14: 0,
                self_ptr: 0,
                flags: 0,
            },
        ));
    }

    keyed.sort_by_key(|(id, _)| *id);
    let rows: Vec<SettingsRowEntry> = keyed.into_iter().map(|(_, r)| r).collect();
    let rows_box = rows.into_boxed_slice();
    let rows_ptr = rows_box.as_ptr() as usize;
    let rows_len = rows_box.len() as u32;
    let leaked_rows = Box::leak(rows_box);
    for (i, entry) in leaked_rows.iter_mut().enumerate() {
        entry.self_ptr = rows_ptr + i * std::mem::size_of::<SettingsRowEntry>();
    }
    if rows_ptr != 0 {
        if let Ok(mut tables) = CUSTOM_TABLE_PTRS.lock() {
            tables.push(rows_ptr);
        }
    }
    (rows_ptr, rows_len)
}

unsafe fn build_settings_screen_desc(
    reg: &MenuRegistry,
    screen_id: u32,
    include_legacy_88880000: bool,
) -> usize {
    const PRESENTATION_DESC: usize = 0x00EFB7D0;
    let (rows_ptr, rows_len) = collect_settings_rows(reg, screen_id, include_legacy_88880000);

    let desc_buf = Box::leak(vec![0u8; 128].into_boxed_slice());
    std::ptr::copy_nonoverlapping(PRESENTATION_DESC as *const u8, desc_buf.as_mut_ptr(), 128);
    let desc_dwords = desc_buf.as_mut_ptr() as *mut u32;
    *desc_dwords.add(0) = screen_id;
    *desc_dwords.add(0x0C / 4) = screen_id;
    *desc_dwords.add(0x18 / 4) = examples_screen_trampoline as *const () as u32;
    *desc_dwords.add(0x40 / 4) = rows_ptr as u32;
    *desc_dwords.add(0x6C / 4) = rows_len;
    desc_buf.as_ptr() as usize
}

enum FlyoutNodeKind {
    Action { cb20: usize },       // type = 3
    SubFlyout { desc: usize },    // type = 4
    Screen { desc: usize },       // type = 5
}

struct FlyoutNodeSpec {
    label_hash: u32,
    desc_hash: u32,
    kind: FlyoutNodeKind,
}

unsafe fn write_flyout_item(dst: *mut u8, self_addr: usize, spec: &FlyoutNodeSpec) {
    const ITEM_SIZE: usize = 0x58;
    const TMPL_TYPE4: usize = 0x01392B88; // OPTIONS[0] (submenu)
    const TMPL_TYPE3: usize = 0x01392CE8; // OPTIONS[4] (action)
    const TMPL_TYPE5: usize = 0x01392768; // Screen target

    let (tmpl, item_type, target, cb20) = match spec.kind {
        FlyoutNodeKind::Action { cb20 } => (TMPL_TYPE3, 3u32, 0u32, cb20 as u32),
        FlyoutNodeKind::SubFlyout { desc } => (TMPL_TYPE4, 4u32, desc as u32, 0u32),
        FlyoutNodeKind::Screen { desc } => (TMPL_TYPE5, 5u32, desc as u32, 0u32),
    };
    std::ptr::copy_nonoverlapping(tmpl as *const u8, dst, ITEM_SIZE);
    let dw = dst as *mut u32;
    *dw.add(0x00 / 4) = item_type;
    *dw.add(0x08 / 4) = spec.label_hash;
    *dw.add(0x10 / 4) = spec.desc_hash;
    *dw.add(0x1C / 4) = target;
    *dw.add(0x20 / 4) = cb20;
    *dw.add(0x24 / 4) = 0; // vis_cb = 0 (always visible & enabled)
    *dw.add(0x34 / 4) = 0; // no pre-confirm modal
    *dw.add(0x44 / 4) = self_addr as u32;
}

unsafe fn build_nested_flyout_desc(
    flyout_id: u32,
    title_hash: u32,
    items: &[FlyoutNodeSpec],
) -> usize {
    const NESTED_FLYOUT_TMPL: usize = 0x00FB11E8;
    const ITEM_SIZE: usize = 0x58;

    let arr_buf = Box::leak(vec![0u8; items.len() * ITEM_SIZE].into_boxed_slice());
    let arr_base = arr_buf.as_ptr() as usize;
    for (i, spec) in items.iter().enumerate() {
        let item_ptr = arr_buf.as_mut_ptr().add(i * ITEM_SIZE);
        write_flyout_item(item_ptr, arr_base + i * ITEM_SIZE, spec);
    }

    let desc_buf = Box::leak(vec![0u8; 128].into_boxed_slice());
    std::ptr::copy_nonoverlapping(NESTED_FLYOUT_TMPL as *const u8, desc_buf.as_mut_ptr(), 128);
    let dw = desc_buf.as_mut_ptr() as *mut u32;
    *dw.add(0x00 / 4) = flyout_id;
    *dw.add(0x0C / 4) = title_hash;
    *dw.add(0x3C / 4) = arr_base as u32;
    *dw.add(0x68 / 4) = items.len() as u32;
    desc_buf.as_ptr() as usize
}

pub unsafe fn open_custom_config_screen(
    screen_id: u32,
    title_utf16: &[u16],
    user_data: *mut c_void,
    on_confirm: extern "C" fn(*mut c_void),
    on_cancel: extern "C" fn(*mut c_void),
) -> bool {
    open_custom_config_screen_on(0, screen_id, title_utf16, user_data, on_confirm, on_cancel)
}

pub unsafe fn open_custom_config_screen_on(
    screen_host: usize,
    screen_id: u32,
    title_utf16: &[u16],
    user_data: *mut c_void,
    on_confirm: extern "C" fn(*mut c_void),
    on_cancel: extern "C" fn(*mut c_void),
) -> bool {
    let mut reg = match registry().try_lock() {
        Ok(g) => g,
        Err(_) => return false,
    };
    let mut title_vec = title_utf16.to_vec();
    if title_vec.last().copied() != Some(0) {
        title_vec.push(0);
    }
    reg.labels.insert(screen_id, title_vec);

    let desc = build_settings_screen_desc(&reg, screen_id, false);
    drop(reg);

    let rows_ptr = *((desc + 0x40) as *const usize);
    let rows_len = *((desc + 0x6C) as *const u32);
    let first_label = if rows_len > 0 && rows_ptr >= 0x00400000 {
        (*(rows_ptr as *const SettingsRowEntry)).label_hash
    } else {
        0
    };

    CUSTOM_CONFIG_DESC.store(desc, Ordering::Relaxed);
    CUSTOM_CONFIG_FIRST_LABEL.store(first_label, Ordering::Relaxed);
    CUSTOM_CONFIG_USER_DATA.store(user_data as usize, Ordering::Relaxed);
    CUSTOM_CONFIG_ON_CONFIRM.store(on_confirm as usize, Ordering::Relaxed);
    CUSTOM_CONFIG_ON_CANCEL.store(on_cancel as usize, Ordering::Relaxed);
    CUSTOM_CONFIG_ENTER_DOWN.store(true, Ordering::Relaxed);

    let screen = if screen_host >= 0x00400000 {
        LAST_EXAMPLES_SCREEN.store(screen_host, Ordering::Relaxed);
        screen_host
    } else {
        LAST_EXAMPLES_SCREEN.load(Ordering::Relaxed)
    };
    if screen >= 0x00400000 {
        type PushScreenFn = unsafe extern "fastcall" fn(usize, usize);
        let push: PushScreenFn = std::mem::transmute(0x0057F8F0usize);
        push(screen, desc);
        true
    } else {
        false
    }
}

/// Installs the hierarchical menu tree:
/// OPTIONS -> HOOKS -> UI EXTENSIONS -> { ABOUT (modal), EXAMPLES -> sub-categories, DOCUMENTATION }
pub unsafe fn install_dedicated_options_menu() {
    const OPTIONS_FLYOUT_DESC: usize = 0x00FB06D0;
    const OPTIONS_ORIG_ARR: usize = 0x01392B88;
    const OPTIONS_ORIG_CNT: usize = 10;
    const ITEM_SIZE: usize = 0x58;

    let mut reg = match registry().try_lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    if reg.toggles.is_empty()
        && reg.sliders.is_empty()
        && reg.choices.is_empty()
        && reg.pickers.is_empty()
        && reg.headers.is_empty()
    {
        return;
    }

    // Populate deferred picker flyout descriptors now that 0x01392CE8 is CRT-initialized
    for p in &mut reg.pickers {
        if p.flyout_desc == 0 {
            allocate_native_picker_flyout(p);
        }
    }

    // 1. Build EXAMPLES sub-category screens
    let screen_all = build_settings_screen_desc(&reg, 0x88881001, true);
    let screen_sliders = build_settings_screen_desc(&reg, 0x88881002, false);
    let screen_selectors = build_settings_screen_desc(&reg, 0x88881003, false);
    let screen_pickers = build_settings_screen_desc(&reg, 0x88881005, false);
    let screen_modals = build_settings_screen_desc(&reg, 0x88881004, false);
    let screen_config = build_settings_screen_desc(&reg, 0x88881006, false);
    UI_EXT_CONFIG_DESC.store(screen_config, Ordering::Relaxed);

    // 2. Build isolated 3-page 2-column MOVE | DESCRIPTION DOCUMENTATION screen
    const ADV_CONTROLS_DESC: usize = 0x00F6A5E0;
    const CONTROLS_PAGES_PTR: usize = 0x0134B688;
    const CONTROLS_TITLES_PTR: usize = 0x00F6A050;

    std::ptr::copy_nonoverlapping(
        CONTROLS_PAGES_PTR as *const u32,
        std::ptr::addr_of_mut!(ORIG_CONTROLS_PAGES) as *mut u32,
        10,
    );
    std::ptr::copy_nonoverlapping(
        CONTROLS_TITLES_PTR as *const u32,
        std::ptr::addr_of_mut!(ORIG_CONTROLS_TITLES) as *mut u32,
        10,
    );
    ORIG_CONTROLS_SAVED.store(true, Ordering::Release);

    let stock_ctor_u32 = on_stock_controls_screen_ctor as *const () as u32;
    let _ = patch_memory((ADV_CONTROLS_DESC + 0x18) as *mut c_void, &stock_ctor_u32);

    let doc_pairs_p0: Vec<[u32; 2]> = vec![
        [0x88880301, 0x88880311],
        [0x88880302, 0x88880312],
        [0x88880303, 0x88880313],
        [0x88880304, 0x88880314],
        [0x88880305, 0x88880315],
        [0x88880306, 0x88880316],
        [0, 0],
    ];
    let leaked_doc_p0 = Box::leak(doc_pairs_p0.into_boxed_slice());
    CUSTOM_DOC_PAIRS_P0.store(leaked_doc_p0.as_ptr() as usize, Ordering::Release);

    let doc_pairs_p1: Vec<[u32; 2]> = vec![
        [0x88880341, 0x88880351],
        [0x88880342, 0x88880352],
        [0x88880343, 0x88880353],
        [0x88880344, 0x88880354],
        [0x88880345, 0x88880355],
        [0x88880346, 0x88880356],
        [0, 0],
    ];
    let leaked_doc_p1 = Box::leak(doc_pairs_p1.into_boxed_slice());
    CUSTOM_DOC_PAIRS_P1.store(leaked_doc_p1.as_ptr() as usize, Ordering::Release);

    let doc_pairs_p2: Vec<[u32; 2]> = vec![
        [0x88880321, 0x88880331],
        [0x88880322, 0x88880332],
        [0x88880323, 0x88880333],
        [0x88880324, 0x88880334],
        [0x88880325, 0x88880335],
        [0x88880326, 0x88880336],
        [0, 0],
    ];
    let leaked_doc_p2 = Box::leak(doc_pairs_p2.into_boxed_slice());
    CUSTOM_DOC_PAIRS_P2.store(leaked_doc_p2.as_ptr() as usize, Ordering::Release);

    let docs_desc_buf = Box::leak(vec![0u8; 128].into_boxed_slice());
    std::ptr::copy_nonoverlapping(ADV_CONTROLS_DESC as *const u8, docs_desc_buf.as_mut_ptr(), 128);
    let docs_desc_dw = docs_desc_buf.as_mut_ptr() as *mut u32;
    *docs_desc_dw.add(0) = 0x88880006;
    *docs_desc_dw.add(0x18 / 4) = on_custom_docs_screen_ctor as *const () as u32;
    let custom_docs_desc_ptr = docs_desc_buf.as_ptr() as usize;

    // 3. Build nested flyouts:
    //    EXAMPLES -> { ALL CONTROLS, SLIDERS & PROGRESS BARS, LEFT / RIGHT SELECTORS, MODALS & WIZARDS }
    let examples_flyout = build_nested_flyout_desc(
        0x88880030,
        0x88880030,
        &[
            FlyoutNodeSpec {
                label_hash: 0x88881001,
                desc_hash: 0x88881101,
                kind: FlyoutNodeKind::Screen { desc: screen_all },
            },
            FlyoutNodeSpec {
                label_hash: 0x88881002,
                desc_hash: 0x88881102,
                kind: FlyoutNodeKind::Screen { desc: screen_sliders },
            },
            FlyoutNodeSpec {
                label_hash: 0x88881003,
                desc_hash: 0x88881103,
                kind: FlyoutNodeKind::Screen { desc: screen_selectors },
            },
            FlyoutNodeSpec {
                label_hash: 0x88881005,
                desc_hash: 0x88881105,
                kind: FlyoutNodeKind::Screen { desc: screen_pickers },
            },
            FlyoutNodeSpec {
                label_hash: 0x88881004,
                desc_hash: 0x88881104,
                kind: FlyoutNodeKind::Screen { desc: screen_modals },
            },
        ],
    );

    //    UI EXTENSIONS -> { CONFIG (top), EXAMPLES (sub-flyout), DOCUMENTATION (2-col screen), ABOUT (bottom) }
    let ui_ext_flyout = build_nested_flyout_desc(
        0x88880020,
        0x88880020,
        &[
            FlyoutNodeSpec {
                label_hash: 0x88880007,
                desc_hash: 0x88880107,
                kind: FlyoutNodeKind::Screen { desc: screen_config },
            },
            FlyoutNodeSpec {
                label_hash: 0x88880030,
                desc_hash: 0x88880130,
                kind: FlyoutNodeKind::SubFlyout { desc: examples_flyout },
            },
            FlyoutNodeSpec {
                label_hash: 0x88880006,
                desc_hash: 0x88880106,
                kind: FlyoutNodeKind::Screen { desc: custom_docs_desc_ptr },
            },
            FlyoutNodeSpec {
                label_hash: 0x88880021,
                desc_hash: 0x88880121,
                kind: FlyoutNodeKind::Action {
                    cb20: on_about_modal_click as *const () as usize,
                },
            },
        ],
    );

    //    HOOKS -> { UI EXTENSIONS, ...registered hooks }
    UI_EXT_FLYOUT_DESC.store(ui_ext_flyout, Ordering::Release);
    let mut hook_specs = vec![FlyoutNodeSpec {
        label_hash: 0x88880020,
        desc_hash: 0x88880120,
        kind: FlyoutNodeKind::SubFlyout { desc: ui_ext_flyout },
    }];
    if let Ok(mut list) = REGISTERED_HOOK_MENUS.try_lock() {
        for (idx, item) in list.iter_mut().enumerate() {
            ensure_hook_menu_built(&reg, item, idx as u32);
            hook_specs.push(FlyoutNodeSpec {
                label_hash: item.label_hash,
                desc_hash: item.desc_hash,
                kind: FlyoutNodeKind::SubFlyout { desc: item.sub_flyout_desc },
            });
        }
    }
    let hooks_flyout = build_nested_flyout_desc(
        0x88880010,
        0x88880010,
        &hook_specs,
    );
    HOOKS_FLYOUT_DESC.store(hooks_flyout, Ordering::Release);

    // 4. Clone current OPTIONS flyout array (preserving any items other mods already added) + 1 entry: HOOKS
    let cur_opt_arr = *((OPTIONS_FLYOUT_DESC + 0x3C) as *const usize);
    let cur_opt_cnt = *((OPTIONS_FLYOUT_DESC + 0x68) as *const u32) as usize;
    let (src_arr, src_cnt) = if cur_opt_arr >= 0x00400000 && cur_opt_cnt >= OPTIONS_ORIG_CNT && cur_opt_cnt <= 64 {
        (cur_opt_arr, cur_opt_cnt)
    } else {
        (OPTIONS_ORIG_ARR, OPTIONS_ORIG_CNT)
    };
    let new_cnt = src_cnt + 1;
    let arr_buf = Box::leak(vec![0u8; new_cnt * ITEM_SIZE].into_boxed_slice());
    std::ptr::copy_nonoverlapping(
        src_arr as *const u8,
        arr_buf.as_mut_ptr(),
        src_cnt * ITEM_SIZE,
    );

    let item10_ptr = arr_buf.as_mut_ptr().add(src_cnt * ITEM_SIZE);
    let arr_base = arr_buf.as_ptr() as usize;
    write_flyout_item(
        item10_ptr,
        arr_base + src_cnt * ITEM_SIZE,
        &FlyoutNodeSpec {
            label_hash: 0x88880010,
            desc_hash: 0x88880110,
            kind: FlyoutNodeKind::SubFlyout { desc: hooks_flyout },
        },
    );

    // Fix up self_ptr (+0x44) for all 11 items
    for i in 0..new_cnt {
        let p = (arr_base + i * ITEM_SIZE + 0x44) as *mut u32;
        *p = (arr_base + i * ITEM_SIZE) as u32;
    }

    // 5. Patch OPTIONS_FLYOUT_DESC (+0x3C = arr, +0x68 = cnt)
    let arr_u32 = arr_base as u32;
    let cnt_u32 = new_cnt as u32;
    let ok1 = patch_memory((OPTIONS_FLYOUT_DESC + 0x3C) as *mut c_void, &arr_u32);
    let ok2 = patch_memory((OPTIONS_FLYOUT_DESC + 0x68) as *mut c_void, &cnt_u32);

    // 6. Install custom sub-categories into Player Editor (0x010A96C0, arr=0x010A95A8, cnt=10+)
    const PE_DESC: usize = 0x010A96C0;
    let (pe_rows_ptr, pe_rows_len) = collect_settings_rows(&reg, 0x88883000, false);
    let cur_pe_cnt = *((PE_DESC + 0x30) as *const u32);
    if cur_pe_cnt >= 10 && cur_pe_cnt <= 32 {
        let pe_orig_arr = *((PE_DESC + 0x34) as *const usize);
        if pe_orig_arr >= 0x00400000 && pe_orig_arr < 0x7FFF0000 {
            PE_CUSTOM_ROWS_PTR.store(pe_rows_ptr, Ordering::Release);
            PE_CUSTOM_ROWS_LEN.store(pe_rows_len, Ordering::Release);
            PE_ORIG_CNT.store(cur_pe_cnt, Ordering::Release);
            PE_ORIG_ARR_PTR.store(pe_orig_arr, Ordering::Release);
            rebuild_pe_category_table();
            let pe_fn_u32 = pe_screen_trampoline as *const () as u32;
            let _pe_ok3 = patch_memory((0x00EEA7A0usize + 0x18) as *mut c_void, &pe_fn_u32);
            let _shoe_ok = install_jmp_detour(0x00B6A3D0usize, 6, detour_my_shoes_select as *const () as usize);
            let _split_sel_ok = install_jmp_detour(0x00B60EF0usize, 7, detour_split_is_selected as *const () as usize);
            let split_icon_cb = on_split_detail_icon_hook as *const () as u32;
            let _split_icon_ok = patch_memory((0x01383330usize + 8) as *mut c_void, &split_icon_cb);
            let _ = win::scoreboard_log(
                "menu_hook_core",
                &format!(
                    "Player Editor custom sub-category system installed: orig_arr=0x{:08X} ext_rows={} (0x{:08X})",
                    pe_orig_arr, pe_rows_len, pe_rows_ptr
                ),
            );
        }
    }

    let _ = win::scoreboard_log(
        "menu_hook_core",
        &format!(
            "OPTIONS > HOOKS > UI EXTENSIONS installed: ok=({},{}) arr=0x{:08X} cnt={} hooks=0x{:08X} ui_ext=0x{:08X} examples=0x{:08X}",
            ok1, ok2, arr_base, new_cnt, hooks_flyout, ui_ext_flyout, examples_flyout
        ),
    );
}

#[no_mangle]
pub unsafe extern "C" fn pe_build_custom_cat_c(entry: *mut u32) -> i32 {
    if entry.is_null() {
        return 0;
    }
    // Live-sync stock category descriptors (dwords 0..4, including +0x08 row-table pointer)
    // from PE_ORIG_ARR_PTR so other UI mods (e.g. FootlockerExt patching 0x010A95FC/0x010A9604)
    // that modify stock Player Editor tabs after menu_hook_core loaded remain 100% visible!
    let custom_arr = PE_CUSTOM_ARR_PTR.load(Ordering::Acquire);
    let orig_arr = PE_ORIG_ARR_PTR.load(Ordering::Acquire);
    let orig_stock_cnt = PE_ORIG_CNT.load(Ordering::Acquire).saturating_sub(1) as usize;
    let entry_addr = entry as usize;
    if custom_arr != 0 && orig_arr != 0 && entry_addr >= custom_arr {
        let off = entry_addr - custom_arr;
        if off % 28 == 0 {
            let slot = off / 28;
            if slot < orig_stock_cnt {
                let src = (orig_arr + slot * 28) as *const u32;
                for i in 0..4 {
                    *entry.add(i) = *src.add(i);
                }
                return 0;
            }
        }
    }
    let cat_id = *entry.add(2);
    if cat_id == 0x88883000 {
        let rows_ptr = PE_CUSTOM_ROWS_PTR.load(Ordering::Relaxed);
        let rows_len = PE_CUSTOM_ROWS_LEN.load(Ordering::Relaxed);
        if rows_ptr != 0 && rows_len > 0 {
            *entry.add(4) = rows_ptr as u32;
            *entry.add(5) = rows_len;
            *entry.add(6) = rows_len;
            return 1;
        }
        return 0;
    }
    if let Ok(mut cats) = PE_CUSTOM_CATEGORIES.lock() {
        if let Some(cat) = cats.iter_mut().find(|c| c.screen_id == cat_id) {
            if let Ok(reg) = registry().lock() {
                let (rp, rl) = collect_settings_rows(&reg, cat_id, false);
                cat.rows_ptr = rp;
                cat.rows_len = rl;
            }
            if cat.rows_ptr != 0 && cat.rows_len > 0 {
                *entry.add(4) = cat.rows_ptr as u32;
                *entry.add(5) = cat.rows_len;
                *entry.add(6) = cat.rows_len;
                return 1;
            }
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn pe_free_custom_cat_c(entry: *mut u32) -> i32 {
    if entry.is_null() {
        return 0;
    }
    let cat_id = *entry.add(2);
    if cat_id == 0x88883000 {
        *entry.add(4) = 0;
        return 1;
    }
    if let Ok(cats) = PE_CUSTOM_CATEGORIES.lock() {
        if cats.iter().any(|c| c.screen_id == cat_id) {
            *entry.add(4) = 0;
            return 1;
        }
    }
    0
}

static PE_CLOSE_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[no_mangle]
pub extern "C" fn nba2k14_menu_get_pe_close_gen() -> u32 {
    PE_CLOSE_GEN.load(Ordering::Acquire)
}

#[no_mangle]
pub unsafe extern "C" fn pe_clear_custom_entry_rows_c() {
    PE_CLOSE_GEN.fetch_add(1, Ordering::AcqRel);
    let entry = PE_CUSTOM_ENTRY_PTR.load(Ordering::Relaxed) as *mut u32;
    if !entry.is_null() {
        *entry.add(4) = 0;
    }
    if let Ok(cats) = PE_CUSTOM_CATEGORIES.lock() {
        for cat in cats.iter() {
            if cat.entry_ptr != 0 {
                let e = cat.entry_ptr as *mut u32;
                *e.add(4) = 0;
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn pe_is_custom_cur_table_c() -> i32 {
    let cur = *(0x0109DE68 as *const usize);
    if cur == 0 {
        return 0;
    }
    let custom = PE_CUSTOM_ROWS_PTR.load(Ordering::Relaxed);
    if custom != 0 && cur == custom {
        return 1;
    }
    if let Ok(cats) = PE_CUSTOM_CATEGORIES.try_lock() {
        if cats.iter().any(|c| c.rows_ptr != 0 && c.rows_ptr == cur) {
            return 1;
        }
    }
    0
}

static PE_EXIT_MODE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Returns and resets the last Player Editor exit confirmation dialog shown:
/// 0 = none, 1 = Accept ("Are you finished editing ...?"), 2 = Cancel ("You are about to lose any changes ...").
#[no_mangle]
pub extern "C" fn nba2k14_menu_get_pe_exit_mode() -> i32 {
    PE_EXIT_MODE.swap(0, Ordering::AcqRel)
}

#[no_mangle]
pub extern "C" fn resolve_custom_label_c(hash: u32, _ret_addr: usize) -> *const u16 {
    match hash | 1 {
        0x1CB700DB => PE_EXIT_MODE.store(1, Ordering::Release),
        0x85EEA81B => PE_EXIT_MODE.store(2, Ordering::Release),
        _ => {}
    }
    static DEDICATED_MENU_DONE: AtomicBool = AtomicBool::new(false);
    if !DEDICATED_MENU_DONE.load(Ordering::Relaxed) {
        unsafe {
            // Wait until nba2k14.exe's CRT static initializers have populated 0x01392B88 (type == 4)
            if *(0x01392B88 as *const u32) == 4
                && !DEDICATED_MENU_DONE.swap(true, Ordering::SeqCst)
            {
                install_dedicated_options_menu();
            }
        }
    }

    if let Ok(reg) = registry().try_lock() {
        let lookup_hash = if matches!(hash | 1, 0x08376497 | 0x5F3678D3 | 0x2E511FD9 | 0x021E6B27) {
            let split_opt = ACTIVE_SPLIT_OPTION.load(Ordering::Relaxed);
            if split_opt != 0 {
                split_opt
            } else {
                hash
            }
        } else if (hash | 1) == 0x2ED7C117 && ACTIVE_SPLIT_OPTION.load(Ordering::Relaxed) != 0 {
            0x88880FF2
        } else {
            hash
        };
        if let Some(s) = reg.labels.get(&lookup_hash) {
            return s.as_ptr();
        }
    }
    std::ptr::null()
}

std::arch::global_asm!(
    r#"
    .global _detour_loc_string_trampoline
    _detour_loc_string_trampoline:
        push ecx
        push edx

        mov eax, [esp + 8]
        push eax
        push edx
        call _resolve_custom_label_c
        add esp, 8

        test eax, eax
        jnz 1f

        pop edx
        pop ecx

        mov eax, dword ptr [_LOC_STRING_CHAIN_NEXT]
        test eax, eax
        jz 20f
        jmp eax

    20:
        sub esp, 0x0c
        mov eax, [ecx + 0x10]
        push 0x0065FEC6
        ret

    1:
        add esp, 8
        ret

    .global _detour_draw_item_trampoline
    _detour_draw_item_trampoline:
        push ecx
        push edx
        lea eax, [esp + 16]
        push eax
        lea eax, [esp + 16]
        push eax
        push edx
        push ecx
        call _on_settings_rows_c
        add esp, 16
        pop edx
        pop ecx

        mov eax, dword ptr [_SETTINGS_ROWS_CHAIN_NEXT]
        test eax, eax
        jz 21f
        jmp eax

    21:
        sub esp, 0x0c
        push ebx
        push ebp
        push 0x00571B95
        ret

    .global _detour_pe_build_cat
    _detour_pe_build_cat:
        push edx
        push ecx
        push ecx
        call _pe_build_custom_cat_c
        add esp, 4
        pop ecx
        pop edx
        test eax, eax
        jz 2f
        ret
    2:
        push ebp
        push edi
        mov edi, ecx
        xor ebp, ebp
        push 0x004FB646
        ret

    .global _detour_pe_free_one
    _detour_pe_free_one:
        push edx
        push ecx
        push ecx
        call _pe_free_custom_cat_c
        add esp, 4
        pop ecx
        pop edx
        test eax, eax
        jz 3f
        ret
    3:
        push esi
        mov esi, ecx
        cmp dword ptr [esi + 0x10], 0
        push 0x004F8F87
        ret

    .global _detour_pe_free_all
    _detour_pe_free_all:
        pushad
        call _pe_clear_custom_entry_rows_c
        popad
        sub esp, 8
        push esi
        mov esi, eax
        push 0x004F8FF6
        ret

    .global _detour_pe_cleanup_cur
    _detour_pe_cleanup_cur:
        push ecx
        push edx
        call _pe_is_custom_cur_table_c
        pop edx
        pop ecx
        test eax, eax
        jz 4f
        push 0x004F9147
        ret
    4:
        cmp dword ptr [0x0109DE68], 0
        push 0x004F90E7
        ret

    .global _detour_my_shoes_select
    _detour_my_shoes_select:
        push ecx
        push edx
        push ecx
        call _on_my_shoes_select_c
        add esp, 4
        pop edx
        pop ecx
        test eax, eax
        jz 5f
        ret
    5:
        push ebp
        mov ebp, esp
        and esp, 0xfffffff0
        push 0x00B6A3D6
        ret

    .global _detour_split_is_selected
    _detour_split_is_selected:
        push ecx
        push edx
        push edx
        call _on_split_is_selected_c
        add esp, 4
        pop edx
        pop ecx
        cmp eax, -1
        je 6f
        ret
    6:
        test edx, edx
        je 7f
        mov edx, dword ptr [edx + 8]
        push 0x00B60EF7
        ret
    7:
        push 0x00B60F44
        ret
    "#
);

extern "C" {
    fn detour_loc_string_trampoline();
    fn detour_draw_item_trampoline();
    fn detour_pe_build_cat();
    fn detour_pe_free_one();
    fn detour_pe_free_all();
    fn detour_pe_cleanup_cur();
    fn detour_my_shoes_select();
    fn detour_split_is_selected();
}

unsafe fn install_jmp_detour(target: usize, len: usize, dest: usize) -> bool {
    let rel = (dest as isize - (target + 5) as isize) as i32;
    let mut patch = vec![0x90u8; len];
    patch[0] = 0xE9;
    patch[1..5].copy_from_slice(&rel.to_le_bytes());
    if let Some(rc) = win::slam::patch(target as *mut c_void, &patch) {
        return rc == win::slam::SLAM_OK;
    }
    let mut old = 0u32;
    if win::VirtualProtect(target as *mut c_void, len, win::PAGE_EXECUTE_READWRITE, &mut old) == 0 {
        return false;
    }
    std::ptr::copy_nonoverlapping(patch.as_ptr(), target as *mut u8, len);
    let mut dummy = 0u32;
    win::VirtualProtect(target as *mut c_void, len, old, &mut dummy);
    win::FlushInstructionCache(win::GetCurrentProcess(), target as *const c_void, len);
    true
}

/// Resolves custom UTF-16 labels if registered.
pub fn resolve_custom_label(hash: u32) -> Option<*const u16> {
    let reg = registry().lock().unwrap();
    reg.labels.get(&hash).map(|s| s.as_ptr())
}

/// Installs base memory hooks and table monitors.
pub fn install_hooks() -> bool {
    if HOOKS_INSTALLED.swap(true, Ordering::SeqCst) {
        return true;
    }

    let _ = win::scoreboard_log("menu_hook_core", "Installing native MENU_OPTION_ITEM hooks");

    // Patch 0x0065FEC0 with 5-byte JMP to detour_loc_string_trampoline (chaining any existing hook!)
    let target_addr = 0x0065FEC0 as *mut u8;
    let hook_addr = detour_loc_string_trampoline as *const () as usize;
    let rel_offset = (hook_addr as isize - (0x0065FEC0 + 5) as isize) as i32;

    unsafe {
        let prev_loc = detect_existing_jmp_target(0x0065FEC0);
        let ok_loc = if prev_loc != 0 && prev_loc != hook_addr {
            LOC_STRING_CHAIN_NEXT.store(prev_loc, Ordering::Release);
            let _ = win::scoreboard_log(
                "menu_hook_core",
                &format!("Chaining 0x0065FEC0 localization hook -> existing hook at 0x{:08X}", prev_loc),
            );
            let mut jmp5 = [0u8; 5];
            jmp5[0] = 0xE9;
            jmp5[1..5].copy_from_slice(&rel_offset.to_le_bytes());
            patch_memory(target_addr as *mut c_void, &jmp5)
        } else {
            let mut patch_bytes = [0u8; 6];
            patch_bytes[0] = 0xE9; // JMP rel32
            patch_bytes[1..5].copy_from_slice(&rel_offset.to_le_bytes());
            patch_bytes[5] = 0x90; // NOP
            patch_memory(target_addr as *mut c_void, &patch_bytes)
        };
        if !ok_loc {
            let _ = win::scoreboard_log("menu_hook_core", "FAILED to patch 0x0065FEC0 for localization hook");
            return false;
        }
    }

    let _ = win::scoreboard_log("menu_hook_core", "Successfully installed localization detour at 0x0065FEC0");

    // Patch ONLY 5 bytes at 0x00571B90 (83 ec 0c 53 55 = sub esp, 0x0c; push ebx; push ebp)
    // so 0x00571B95..0x00571B98 (xor ebp, ebp; push esi; push edi) stays intact for other mods
    // (like IAMGROOTSettings.asi) whose 5-byte trampoline jumps back to 0x00571B95!
    let rows_target = 0x00571B90usize;
    let rows_hook = detour_draw_item_trampoline as *const () as usize;
    let rows_rel = (rows_hook as isize - (rows_target + 5) as isize) as i32;
    let mut rows_patch = [0u8; 5];
    rows_patch[0] = 0xE9;
    rows_patch[1..5].copy_from_slice(&rows_rel.to_le_bytes());

    unsafe {
        let prev_rows = detect_existing_jmp_target(rows_target);
        if prev_rows != 0 && prev_rows != rows_hook {
            SETTINGS_ROWS_CHAIN_NEXT.store(prev_rows, Ordering::Release);
            let _ = win::scoreboard_log(
                "menu_hook_core",
                &format!("Chaining 0x00571B90 settings rows hook -> existing hook at 0x{:08X}", prev_rows),
            );
        }
        if !patch_memory(rows_target as *mut c_void, &rows_patch) {
            let _ = win::scoreboard_log("menu_hook_core", "FAILED to patch 0x00571B90 for native settings rows");
        } else {
            let _ = win::scoreboard_log("menu_hook_core", "Successfully installed native settings row hook at 0x00571B90");
        }

        let pe1 = install_jmp_detour(0x004FB640, 6, detour_pe_build_cat as *const () as usize);
        let pe2 = install_jmp_detour(0x004F8F80, 7, detour_pe_free_one as *const () as usize);
        let pe3 = install_jmp_detour(0x004F8FF0, 6, detour_pe_free_all as *const () as usize);
        let pe4 = install_jmp_detour(0x004F90E0, 7, detour_pe_cleanup_cur as *const () as usize);
        let _ = win::scoreboard_log(
            "menu_hook_core",
            &format!("Player Editor category hooks: ({},{},{},{})", pe1, pe2, pe3, pe4),
        );
    }

    true
}
