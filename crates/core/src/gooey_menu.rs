//! Runtime Gooey UI menu injection (e.g. Blacktop landing `1v1..5v5 / CONFIG / EXIT`).
//!
//! NBA 2K14's Gooey menu scenes (`gooeyfrontend.iff`) pre-allocate a vertical list of button
//! slots (`type_hash == 0xA87C0588`) inside an active menu container (`type_hash == 0x48E3CAD5`).
//! Unused slots remain present in the scene tree with `0xB50DD1C5 = 0` (hidden/disabled) and
//! `0x6252FDFF = 0x42CDF2AF` (no-op action).
//!
//! Two minimal hooks power this cleanly for keyboard (Space/Enter), gamepad, and mouse:
//! - `0x00F92AFC` (4-byte function slot for Gooey update `0x00B36460`): when a registered movie
//!   loads, enables the next hidden slot, shifts the target item (e.g. `EXIT`) down into it, and
//!   populates the vacated slot with the custom label & `target_screen_id`.
//! - `0x00B36C80` (6-byte inline detour on `LookupScreenDesc(hash)`): resolves registered custom
//!   `target_screen_id` hashes to their native settings screen descriptors, and ensures Blacktop's
//!   shifted `EXIT` button sets `0x0134D524 = 1` so `0x00F6B348` exits cleanly to the Main Menu.

use crate::hooks::get_or_build_settings_screen_desc;
use crate::registry::registry;
use nba_win32_ffi as win;
use std::arch::global_asm;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

const GOOEY_UPDATE_SLOT: usize = 0x00F92AFC;
const ORIG_GOOEY_UPDATE_FN: usize = 0x00B36460;
const GOOEY_LOOKUP_SCREEN_DESC_FN: usize = 0x00B36C80;
const GOOEY_OPEN_MOVIE_FN: usize = 0x00B36B50;

const GOOEY_CUR_MOVIE_ID_ADDR: usize = 0x01378138;
const GOOEY_CUR_MOVIE_ROOT_ADDR: usize = 0x0137813C;
const GOOEY_PENDING_TRANSITION_FN_ADDR: usize = 0x01378168;
const GOOEY_PUSH_SCREEN_TRAMPOLINE: usize = 0x00B366A0;

const GOOEY_FIND_CHILD_BY_TYPE_FN: usize = 0x0069F140;
const GOOEY_VAL_TO_INT_FN: usize = 0x006A56B0;
const GOOEY_VAL_TO_HASH_FN: usize = 0x006A57A0;

const BLACKTOP_LANDING_MOVIE_ID: u32 = 0x16DC_10C6;
const BLACKTOP_EXIT_SCREEN_HASH: u32 = 0xC2EE_8EFB;
const BLACKTOP_LAUNCH_STATE_ADDR: usize = 0x0134D524;

const NODE_TYPE_MENU_CONTAINER: u32 = 0x48E3_CAD5;
const NODE_TYPE_BUTTON_SLOT: u32 = 0xA87C_0588;
const NODE_TYPE_TEXT_CHILD: u32 = 0xE212_C83A;

const PROP_VISIBLE: u32 = 0xB50D_D1C5;
const PROP_ACTION_KIND: u32 = 0x6252_FDFF;
const PROP_SCREEN_HASH: u32 = 0x575D_501F;
const PROP_HIGHLIGHT_EVENT: u32 = 0x8E68_AF92;
const PROP_TEXT_LABEL: u32 = 0x429E_E6D1;

const ACTION_PUSH_SCREEN: u32 = 0x6D65_E3E3;

const VAL_TYPE_INT: u32 = 0x82F6_983B;
const VAL_TYPE_HASH: u32 = 0x01EC_6D82;

#[repr(C)]
#[derive(Clone, Copy)]
struct GooeyVal {
    raw: u32,
    type_hash: u32,
}

#[derive(Clone)]
struct RegisteredGooeyItem {
    movie_id: u32,
    insert_before_label_hash: u32,
    label_hash: u32,
    target_screen_id: u32,
}

static GOOEY_HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static OPENED_FROM_GOOEY_MOVIE: AtomicU32 = AtomicU32::new(0);
static ORIG_UPDATE_PTR: AtomicUsize = AtomicUsize::new(ORIG_GOOEY_UPDATE_FN);

pub fn is_opened_from_gooey() -> bool {
    OPENED_FROM_GOOEY_MOVIE.load(Ordering::Acquire) != 0
}

pub fn clear_opened_from_gooey() {
    OPENED_FROM_GOOEY_MOVIE.store(0, Ordering::Release);
}

/// Replaces the active settings screen with the Gooey movie that launched it
/// (e.g. Blacktop landing `1v1..5v5 / CONFIG / EXIT`), completely bypassing the Main Menu flyout.
pub unsafe fn return_to_gooey_movie(screen: usize) -> bool {
    let movie_id = OPENED_FROM_GOOEY_MOVIE.swap(0, Ordering::AcqRel);
    if movie_id == 0 || screen < 0x0040_0000 {
        return false;
    }
    type OpenGooeyMovieFn = unsafe extern "fastcall" fn(usize, u32, u32, u32, u32);
    let open_movie: OpenGooeyMovieFn = std::mem::transmute(GOOEY_OPEN_MOVIE_FN);
    open_movie(screen, movie_id, 0, 0xD946_357B, 0x148);
    let _ = win::scoreboard_log(
        "menu_hook_core",
        &format!(
            "Returned from Gooey-launched CONFIG directly to Gooey movie 0x{:08X} (screen=0x{:08X})",
            movie_id, screen
        ),
    );
    true
}
static LAST_INJECTED_ROOT: AtomicUsize = AtomicUsize::new(0);
static NEXT_GOOEY_LABEL_HASH: AtomicU32 = AtomicU32::new(0xD800_0000);

static REGISTERED_ITEMS: Mutex<Vec<RegisteredGooeyItem>> = Mutex::new(Vec::new());

type GooeyUpdateFn = unsafe extern "fastcall" fn(usize);
type GetPropFn = unsafe extern "fastcall" fn(usize, u32, *mut GooeyVal) -> i32;
type SetPropFn = unsafe extern "fastcall" fn(usize, u32, *const GooeyVal);
type FindChildFn = unsafe extern "fastcall" fn(usize, u32) -> usize;
type ValToIntFn = unsafe extern "fastcall" fn(*const GooeyVal, u32) -> i32;
type ValToHashFn = unsafe extern "fastcall" fn(*const GooeyVal, u32) -> u32;

global_asm!(
    r#"
    .global _detour_gooey_lookup_screen
    _detour_gooey_lookup_screen:
        push edx
        push ecx
        push ecx
        call _gooey_lookup_screen_c
        add esp, 4
        pop ecx
        pop edx
        test eax, eax
        jnz 1f
        cmp ecx, 0x6e43de81
        push 0x00b36c86
        ret
    1:
        ret
    "#
);

extern "C" {
    fn detour_gooey_lookup_screen();
}

#[no_mangle]
pub unsafe extern "C" fn gooey_lookup_screen_c(screen_hash: u32) -> usize {
    let cur_movie = *(GOOEY_CUR_MOVIE_ID_ADDR as *const u32);

    // Ensure shifted Blacktop EXIT sets exit state = 1 before 0x00F6B348 runs
    if cur_movie == BLACKTOP_LANDING_MOVIE_ID && screen_hash == BLACKTOP_EXIT_SCREEN_HASH {
        *(BLACKTOP_LAUNCH_STATE_ADDR as *mut u32) = 1;
        let _ = win::scoreboard_log(
            "menu_hook_core",
            "Gooey Blacktop EXIT selected -> set exit state [0x0134D524]=1",
        );
        return 0;
    }

    let is_custom = REGISTERED_ITEMS
        .lock()
        .map(|list| list.iter().any(|i| i.target_screen_id == screen_hash))
        .unwrap_or(false);

    if is_custom {
        if cur_movie == BLACKTOP_LANDING_MOVIE_ID {
            *(BLACKTOP_LAUNCH_STATE_ADDR as *mut u32) = 0;
        }
        // Force PushScreen (0x00B366A0) instead of ReplaceScreen (0x00B36680) so the
        // underlying Gooey menu (e.g. Blacktop 1v1..5v5 / CONFIG / EXIT) stays on the
        // stack and returns cleanly when the user presses Back/Escape.
        OPENED_FROM_GOOEY_MOVIE.store(cur_movie, Ordering::Release);
        *(GOOEY_PENDING_TRANSITION_FN_ADDR as *mut usize) = GOOEY_PUSH_SCREEN_TRAMPOLINE;
        let desc = get_or_build_settings_screen_desc(screen_hash);
        let _ = win::scoreboard_log(
            "menu_hook_core",
            &format!(
                "Gooey custom screen lookup 0x{:08X} -> desc=0x{:08X} (forced PushScreen)",
                screen_hash, desc
            ),
        );
        return desc;
    }

    0
}

unsafe fn get_prop(node: usize, prop_hash: u32) -> Option<GooeyVal> {
    if node < 0x0040_0000 {
        return None;
    }
    let prop_bag = *((node + 0x0C) as *const usize);
    if prop_bag < 0x0040_0000 {
        return None;
    }
    let vtbl = *(prop_bag as *const usize);
    if vtbl < 0x0040_0000 {
        return None;
    }
    let get_fn: GetPropFn = std::mem::transmute(*((vtbl + 0x0C) as *const usize));
    let mut val = GooeyVal {
        raw: 0,
        type_hash: VAL_TYPE_INT,
    };
    if get_fn(prop_bag, prop_hash, &mut val) != 0 {
        Some(val)
    } else {
        None
    }
}

unsafe fn set_prop(node: usize, prop_hash: u32, raw: u32, type_hash: u32) -> bool {
    if node < 0x0040_0000 {
        return false;
    }
    let prop_bag = *((node + 0x0C) as *const usize);
    if prop_bag < 0x0040_0000 {
        return false;
    }
    let vtbl = *(prop_bag as *const usize);
    if vtbl < 0x0040_0000 {
        return false;
    }
    let set_fn: SetPropFn = std::mem::transmute(*((vtbl + 0x10) as *const usize));
    let val = GooeyVal { raw, type_hash };
    set_fn(prop_bag, prop_hash, &val);
    true
}

unsafe fn get_prop_int(node: usize, prop_hash: u32) -> Option<i32> {
    let val = get_prop(node, prop_hash)?;
    let to_int: ValToIntFn = std::mem::transmute(GOOEY_VAL_TO_INT_FN);
    Some(to_int(&val, 0))
}

unsafe fn get_prop_hash(node: usize, prop_hash: u32) -> Option<u32> {
    let val = get_prop(node, prop_hash)?;
    let to_hash: ValToHashFn = std::mem::transmute(GOOEY_VAL_TO_HASH_FN);
    Some(to_hash(&val, 0))
}

unsafe fn find_text_child(button_node: usize) -> usize {
    if button_node < 0x0040_0000 {
        return 0;
    }
    let find_fn: FindChildFn = std::mem::transmute(GOOEY_FIND_CHILD_BY_TYPE_FN);
    find_fn(button_node, NODE_TYPE_TEXT_CHILD)
}

unsafe fn get_button_label_hash(button_node: usize) -> Option<u32> {
    let txt = find_text_child(button_node);
    if txt < 0x0040_0000 {
        return None;
    }
    get_prop_hash(txt, PROP_TEXT_LABEL)
}

unsafe fn set_button_label_hash(button_node: usize, label_hash: u32) -> bool {
    let txt = find_text_child(button_node);
    if txt < 0x0040_0000 {
        return false;
    }
    set_prop(txt, PROP_TEXT_LABEL, label_hash, VAL_TYPE_HASH)
}

unsafe fn find_active_menu_container(movie_root: usize) -> usize {
    if movie_root < 0x0040_0000 {
        return 0;
    }
    let mut cur = *((movie_root + 0x1C) as *const usize);
    let mut guard = 0usize;
    while cur >= 0x0040_0000 && guard < 128 {
        guard += 1;
        if *((cur + 0x04) as *const u32) == NODE_TYPE_MENU_CONTAINER {
            if get_prop_int(cur, PROP_VISIBLE).unwrap_or(0) != 0 {
                return cur;
            }
        }
        cur = *((cur + 0x20) as *const usize);
    }
    0
}

unsafe fn collect_button_slots(menu_container: usize) -> Vec<usize> {
    let mut out = Vec::new();
    if menu_container < 0x0040_0000 {
        return out;
    }
    let mut cur = *((menu_container + 0x1C) as *const usize);
    let mut guard = 0usize;
    while cur >= 0x0040_0000 && guard < 64 {
        guard += 1;
        if *((cur + 0x04) as *const u32) == NODE_TYPE_BUTTON_SLOT {
            out.push(cur);
        }
        cur = *((cur + 0x20) as *const usize);
    }
    out
}

unsafe fn try_inject_gooey_menu(movie_id: u32, movie_root: usize) {
    let items: Vec<RegisteredGooeyItem> = match REGISTERED_ITEMS.lock() {
        Ok(list) => list
            .iter()
            .filter(|i| i.movie_id == movie_id)
            .cloned()
            .collect(),
        Err(_) => return,
    };
    if items.is_empty() {
        return;
    }

    let container = find_active_menu_container(movie_root);
    if container == 0 {
        return;
    }
    let buttons = collect_button_slots(container);
    if buttons.len() < 2 {
        return;
    }

    if LAST_INJECTED_ROOT.load(Ordering::Acquire) == movie_root {
        let already = items.iter().all(|item| {
            buttons
                .iter()
                .any(|&b| get_button_label_hash(b) == Some(item.label_hash))
        });
        if already {
            return;
        }
    }

    let mut any_injected = false;

    for item in &items {
        if buttons
            .iter()
            .any(|&b| get_button_label_hash(b) == Some(item.label_hash))
        {
            continue;
        }

        let Some(target_idx) = buttons
            .iter()
            .position(|&b| get_button_label_hash(b) == Some(item.insert_before_label_hash))
        else {
            continue;
        };

        let Some(free_idx) = ((target_idx + 1)..buttons.len())
            .find(|&idx| get_prop_int(buttons[idx], PROP_VISIBLE).unwrap_or(1) == 0)
        else {
            let _ = win::scoreboard_log(
                "menu_hook_core",
                &format!(
                    "Gooey menu 0x{:08X}: no hidden slot available after index {} (total={})",
                    movie_id,
                    target_idx,
                    buttons.len()
                ),
            );
            continue;
        };

        // Shift buttons [target_idx..free_idx] down by 1 into [target_idx+1..=free_idx]
        for i in (target_idx + 1..=free_idx).rev() {
            let src = buttons[i - 1];
            let dst = buttons[i];

            let orig_label = get_button_label_hash(src).unwrap_or(0);
            let orig_action = get_prop_hash(src, PROP_ACTION_KIND).unwrap_or(ACTION_PUSH_SCREEN);
            let orig_screen = get_prop_hash(src, PROP_SCREEN_HASH).unwrap_or(0);
            let orig_hi_ev = get_prop_hash(src, PROP_HIGHLIGHT_EVENT).unwrap_or(0);

            let _ = set_prop(dst, PROP_VISIBLE, 1, VAL_TYPE_INT);
            let _ = set_prop(dst, PROP_ACTION_KIND, orig_action, VAL_TYPE_HASH);
            if orig_screen != 0 {
                let _ = set_prop(dst, PROP_SCREEN_HASH, orig_screen, VAL_TYPE_HASH);
            }
            if orig_hi_ev != 0 {
                let _ = set_prop(dst, PROP_HIGHLIGHT_EVENT, orig_hi_ev, VAL_TYPE_HASH);
            }
            if orig_label != 0 {
                let _ = set_button_label_hash(dst, orig_label);
            }
        }

        // Populate vacated slot `buttons[target_idx]` with our custom menu item
        let custom_btn = buttons[target_idx];
        let _ = set_prop(custom_btn, PROP_VISIBLE, 1, VAL_TYPE_INT);
        let _ = set_prop(custom_btn, PROP_ACTION_KIND, ACTION_PUSH_SCREEN, VAL_TYPE_HASH);
        let _ = set_prop(custom_btn, PROP_SCREEN_HASH, item.target_screen_id, VAL_TYPE_HASH);
        let _ = set_button_label_hash(custom_btn, item.label_hash);
        any_injected = true;

        let _ = win::scoreboard_log(
            "menu_hook_core",
            &format!(
                "Injected Gooey menu item on movie 0x{:08X} (root=0x{:08X}): slot {} (btn=0x{:08X}, label=0x{:08X}, screen=0x{:08X}), shifted target -> slot {}",
                movie_id, movie_root, target_idx, custom_btn, item.label_hash, item.target_screen_id, free_idx
            ),
        );
    }

    if any_injected {
        LAST_INJECTED_ROOT.store(movie_root, Ordering::Release);
    }
}

unsafe extern "fastcall" fn hooked_gooey_update(screen: usize) {
    let orig: GooeyUpdateFn = std::mem::transmute(ORIG_UPDATE_PTR.load(Ordering::Acquire));
    orig(screen);

    let movie_id = *(GOOEY_CUR_MOVIE_ID_ADDR as *const u32);
    let movie_root = *(GOOEY_CUR_MOVIE_ROOT_ADDR as *const usize);
    if movie_id != 0 && movie_root >= 0x0040_0000 {
        try_inject_gooey_menu(movie_id, movie_root);
    } else if movie_root == 0 {
        LAST_INJECTED_ROOT.store(0, Ordering::Release);
    }
}

unsafe fn patch_slot(slot_addr: usize, expected_orig: usize, new_fn: usize, orig_out: &AtomicUsize) -> bool {
    let cur = *(slot_addr as *const usize);
    if cur == new_fn {
        return true;
    }
    if cur != expected_orig {
        let _ = win::scoreboard_log(
            "menu_hook_core",
            &format!(
                "Gooey hook chaining slot 0x{:08X}: cur=0x{:08X} (stock=0x{:08X})",
                slot_addr, cur, expected_orig
            ),
        );
    }
    orig_out.store(cur, Ordering::Release);
    let mut old_prot: u32 = 0;
    let ptr = slot_addr as *mut c_void;
    if win::VirtualProtect(ptr, 4, win::PAGE_EXECUTE_READWRITE, &mut old_prot) == 0 {
        return false;
    }
    *(slot_addr as *mut usize) = new_fn;
    let mut dummy: u32 = 0;
    let _ = win::VirtualProtect(ptr, 4, old_prot, &mut dummy);
    true
}

unsafe fn install_lookup_detour() -> bool {
    let target = GOOEY_LOOKUP_SCREEN_DESC_FN;
    let dest = detour_gooey_lookup_screen as *const () as usize;
    let rel = (dest as isize - (target + 5) as isize) as i32;
    let mut patch = [0x90u8; 6];
    patch[0] = 0xE9;
    patch[1..5].copy_from_slice(&rel.to_le_bytes());
    if let Some(rc) = win::slam::patch(target as *mut c_void, &patch) {
        return rc == win::slam::SLAM_OK;
    }
    let mut old: u32 = 0;
    if win::VirtualProtect(target as *mut c_void, 6, win::PAGE_EXECUTE_READWRITE, &mut old) == 0 {
        return false;
    }
    std::ptr::copy_nonoverlapping(patch.as_ptr(), target as *mut u8, 6);
    let mut dummy: u32 = 0;
    let _ = win::VirtualProtect(target as *mut c_void, 6, old, &mut dummy);
    win::FlushInstructionCache(win::GetCurrentProcess(), target as *const c_void, 6);
    true
}

pub unsafe fn install_gooey_menu_hooks() {
    if GOOEY_HOOKS_INSTALLED.swap(true, Ordering::SeqCst) {
        return;
    }
    let ok_upd = patch_slot(
        GOOEY_UPDATE_SLOT,
        ORIG_GOOEY_UPDATE_FN,
        hooked_gooey_update as *const () as usize,
        &ORIG_UPDATE_PTR,
    );
    let ok_lkp = install_lookup_detour();
    let _ = win::scoreboard_log(
        "menu_hook_core",
        &format!(
            "Installed Gooey menu injection hooks: update={}, lookup_screen={}",
            ok_upd, ok_lkp
        ),
    );
}

pub unsafe fn register_gooey_menu_item(
    movie_id: u32,
    insert_before_label_hash: u32,
    label_utf16: &[u16],
    target_screen_id: u32,
) -> bool {
    if movie_id == 0 || insert_before_label_hash == 0 || label_utf16.is_empty() || target_screen_id == 0 {
        return false;
    }
    let mut wide = label_utf16.to_vec();
    if wide.last().copied() != Some(0) {
        wide.push(0);
    }
    let label_hash = NEXT_GOOEY_LABEL_HASH.fetch_add(1, Ordering::Relaxed);
    {
        let Ok(mut reg) = registry().lock() else {
            return false;
        };
        reg.labels.insert(label_hash, wide);
    }
    if let Ok(mut list) = REGISTERED_ITEMS.lock() {
        if list.iter().any(|i| {
            i.movie_id == movie_id
                && i.insert_before_label_hash == insert_before_label_hash
                && i.target_screen_id == target_screen_id
        }) {
            return true;
        }
        list.push(RegisteredGooeyItem {
            movie_id,
            insert_before_label_hash,
            label_hash,
            target_screen_id,
        });
    }
    install_gooey_menu_hooks();
    let _ = win::scoreboard_log(
        "menu_hook_core",
        &format!(
            "Registered Gooey menu item: movie=0x{:08X} before=0x{:08X} label_hash=0x{:08X} screen=0x{:08X}",
            movie_id, insert_before_label_hash, label_hash, target_screen_id
        ),
    );
    true
}
