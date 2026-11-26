use crate::hooks::*;
use crate::native::*;
use crate::registry::*;
use nba_win32_ffi as win;
use std::ffi::c_void;

/// Resolves a collision-free `option_id` against the global registry.
/// If `requested` is 0 or already taken by another plugin/option, allocates a unique ID
/// from `0xA000_0000..0xAFFF_FFFF` and logs the remap to `menu_hook_core.log`.
fn resolve_unique_option_id(reg: &MenuRegistry, requested: u32, screen_id: u32, kind: &str) -> u32 {
    if requested != 0 && !reg.is_option_id_taken(requested) {
        return requested;
    }
    let remapped = alloc_option_id();
    let _ = win::scoreboard_log(
        "menu_hook_core",
        &format!(
            "Option ID collision/zero on screen 0x{:08X} ({}): requested=0x{:08X} -> remapped=0x{:08X}",
            screen_id, kind, requested, remapped
        ),
    );
    remapped
}

#[repr(C)]
pub struct NativeToggleDesc {
    pub screen_id: u32,
    pub option_id: u32,
    pub label_utf16: *const u16,
    pub label_len: usize,
    pub user_data: *mut c_void,
    pub getter: extern "C" fn(user_data: *mut c_void) -> i32,
    pub setter: extern "C" fn(user_data: *mut c_void, new_val: i32),
}

#[repr(C)]
pub struct NativeSliderDesc {
    pub screen_id: u32,
    pub option_id: u32,
    pub label_utf16: *const u16,
    pub label_len: usize,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub user_data: *mut c_void,
    pub getter: extern "C" fn(user_data: *mut c_void) -> i32,
    pub setter: extern "C" fn(user_data: *mut c_void, new_val: i32),
}

#[repr(C)]
pub struct NativeChoiceDesc {
    pub screen_id: u32,
    pub option_id: u32,
    pub label_utf16: *const u16,
    pub label_len: usize,
    pub choice_count: usize,
    pub choices_utf16: *const *const u16,
    pub user_data: *mut c_void,
    pub getter: extern "C" fn(user_data: *mut c_void) -> i32,
    pub setter: extern "C" fn(user_data: *mut c_void, new_idx: i32),
}

#[repr(C)]
pub struct NativeHeaderDesc {
    pub screen_id: u32,
    pub option_id: u32,
    pub label_utf16: *const u16,
    pub label_len: usize,
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_register_toggle(desc: *const NativeToggleDesc) -> bool {
    if desc.is_null() { return false; }
    let d = &*desc;
    if d.label_utf16.is_null() || d.label_len == 0 { return false; }

    let label_slice = std::slice::from_raw_parts(d.label_utf16, d.label_len);
    let label = label_slice.to_vec();

    let mut reg = registry().lock().unwrap();
    let option_id = resolve_unique_option_id(&reg, d.option_id, d.screen_id, "toggle");
    let mut custom = CustomToggleData {
        screen_id: d.screen_id,
        option_id,
        label: label.clone(),
        read_only: false,
        user_data: d.user_data,
        getter: d.getter,
        setter: d.setter,
        native_instance: Box::new(NativeToggleOption {
            vptr: VTABLE_TOGGLE,
            on_change: 0,
            getter: 0,
            setter: 0,
        }),
    };

    allocate_native_toggle(&mut custom);

    reg.labels.insert(option_id, label);
    reg.toggles.push(custom);
    drop(reg);

    inject_custom_options_into_table();
    install_hooks();
    true
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_register_slider(desc: *const NativeSliderDesc) -> bool {
    if desc.is_null() { return false; }
    let d = &*desc;
    if d.label_utf16.is_null() || d.label_len == 0 { return false; }

    let label_slice = std::slice::from_raw_parts(d.label_utf16, d.label_len);
    let label = label_slice.to_vec();

    let mut reg = registry().lock().unwrap();
    let option_id = resolve_unique_option_id(&reg, d.option_id, d.screen_id, "slider");
    let mut custom = CustomSliderData {
        screen_id: d.screen_id,
        option_id,
        label: label.clone(),
        min: d.min,
        max: d.max,
        step: d.step.max(1),
        read_only: false,
        user_data: d.user_data,
        getter: d.getter,
        setter: d.setter,
        native_instance: Box::new(NativeSliderOption {
            vptr: VTABLE_SLIDER,
            on_change: 0,
            on_left: 0,
            on_right: 0,
            max_getter: 0,
            min_getter: 0,
            val_getter: 0,
        }),
    };

    allocate_native_slider(&mut custom);

    reg.labels.insert(option_id, label);
    reg.sliders.push(custom);
    drop(reg);

    inject_custom_options_into_table();
    install_hooks();
    true
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_register_choice(desc: *const NativeChoiceDesc) -> bool {
    if desc.is_null() { return false; }
    let d = &*desc;
    if d.label_utf16.is_null() || d.label_len == 0 || d.choices_utf16.is_null() { return false; }

    let label_slice = std::slice::from_raw_parts(d.label_utf16, d.label_len);
    let label = label_slice.to_vec();

    let choices_ptrs = std::slice::from_raw_parts(d.choices_utf16, d.choice_count);
    let mut choices = Vec::new();
    let mut choice_hashes = Vec::new();
    for &ptr in choices_ptrs.iter() {
        if ptr.is_null() { continue; }
        let mut len = 0;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len + 1);
        choices.push(slice.to_vec());
        // Globally unique choice hash from 0xB000_0000+ (supports unlimited choices without overflow)
        choice_hashes.push(alloc_choice_hash());
    }

    let mut reg = registry().lock().unwrap();
    let option_id = resolve_unique_option_id(&reg, d.option_id, d.screen_id, "choice");
    let mut custom = CustomChoiceData {
        screen_id: d.screen_id,
        option_id,
        label: label.clone(),
        choices: choices.clone(),
        choice_hashes: choice_hashes.clone(),
        read_only: false,
        user_data: d.user_data,
        getter: d.getter,
        setter: d.setter,
        native_instance: Box::new(NativeToggleOption {
            vptr: VTABLE_TOGGLE,
            on_change: 0,
            getter: 0,
            setter: 0,
        }),
    };

    allocate_native_choice(&mut custom);

    reg.labels.insert(option_id, label);
    for (h, w) in choice_hashes.into_iter().zip(choices.into_iter()) {
        reg.labels.insert(h, w);
    }
    reg.choices.push(custom);
    drop(reg);

    inject_custom_options_into_table();
    install_hooks();
    true
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_register_header(desc: *const NativeHeaderDesc) -> bool {
    if desc.is_null() {
        return false;
    }
    let d = &*desc;
    if d.label_utf16.is_null() || d.label_len == 0 {
        return false;
    }

    let label_slice = std::slice::from_raw_parts(d.label_utf16, d.label_len);
    let label = label_slice.to_vec();

    let mut reg = registry().lock().unwrap();
    let option_id = resolve_unique_option_id(&reg, d.option_id, d.screen_id, "header");
    let custom = CustomHeaderData {
        screen_id: d.screen_id,
        option_id,
        label: label.clone(),
        native_instance: Box::new(NativeBaseOption {
            vptr: VTABLE_BASE_OPTION,
        }),
    };

    reg.labels.insert(option_id, label);
    reg.headers.push(custom);
    drop(reg);

    inject_custom_options_into_table();
    install_hooks();
    true
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_set_option_visible(option_id: u32, visible: bool) -> bool {
    let mut reg = registry().lock().unwrap();
    reg.visibility.insert(option_id, visible);
    apply_visibility_to_native_tables(option_id, visible);
    true
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_override_slider_bounds(option_id: u32, min: i32, max: i32, step: i32) -> bool {
    let mut reg = registry().lock().unwrap();
    reg.slider_overrides.insert(option_id, SliderBounds { min, max, step });
    apply_slider_bounds_to_native(option_id, min, max, step);
    true
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_show_modal(message_utf16: *const u16, message_len: usize) -> bool {
    if message_utf16.is_null() || message_len == 0 {
        return false;
    }
    let slice = std::slice::from_raw_parts(message_utf16, message_len);
    let modal_hash = alloc_modal_hash();
    {
        let mut reg = registry().lock().unwrap();
        let mut v = slice.to_vec();
        if v.last().copied() != Some(0) {
            v.push(0);
        }
        reg.labels.insert(modal_hash, v);
    }
    show_native_modal_dialog(modal_hash);
    if let Ok(mut reg) = registry().lock() {
        reg.labels.remove(&modal_hash);
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_show_image_modal(
    message_utf16: *const u16,
    message_len: usize,
    image_path_utf8: *const std::ffi::c_char,
) -> bool {
    if message_utf16.is_null() || message_len == 0 || image_path_utf8.is_null() {
        return false;
    }
    let path = match std::ffi::CStr::from_ptr(image_path_utf8).to_str() {
        Ok(s) if !s.is_empty() => s,
        _ => return false,
    };
    let slice = std::slice::from_raw_parts(message_utf16, message_len);
    let modal_hash = alloc_modal_hash();
    {
        let mut reg = registry().lock().unwrap();
        let mut v = slice.to_vec();
        if v.last().copied() != Some(0) {
            v.push(0);
        }
        reg.labels.insert(modal_hash, v);
    }
    crate::image_modal::set_modal_image(path, true);
    show_native_modal_dialog(modal_hash);
    crate::image_modal::set_modal_image("", false);
    if let Ok(mut reg) = registry().lock() {
        reg.labels.remove(&modal_hash);
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_show_vcui_injected_modal() {
    crate::vcui_inject::show_vcui_injected_modal();
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_open_config_screen(
    screen_id: u32,
    title_utf16: *const u16,
    title_len: usize,
    user_data: *mut c_void,
    on_confirm: extern "C" fn(*mut c_void),
    on_cancel: extern "C" fn(*mut c_void),
) -> bool {
    if title_utf16.is_null() || title_len == 0 {
        return false;
    }
    let title_slice = std::slice::from_raw_parts(title_utf16, title_len);
    open_custom_config_screen(screen_id, title_slice, user_data, on_confirm, on_cancel)
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_open_config_screen_on(
    screen_host: usize,
    screen_id: u32,
    title_utf16: *const u16,
    title_len: usize,
    user_data: *mut c_void,
    on_confirm: extern "C" fn(*mut c_void),
    on_cancel: extern "C" fn(*mut c_void),
) -> bool {
    if title_utf16.is_null() || title_len == 0 {
        return false;
    }
    let title_slice = std::slice::from_raw_parts(title_utf16, title_len);
    open_custom_config_screen_on(screen_host, screen_id, title_slice, user_data, on_confirm, on_cancel)
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_register_hook_menu(
    name_utf16: *const u16,
    name_len: usize,
    desc_utf16: *const u16,
    desc_len: usize,
    about_utf16: *const u16,
    about_len: usize,
    config_screen_id: u32,
) -> bool {
    if name_utf16.is_null() || name_len == 0 || desc_utf16.is_null() || about_utf16.is_null() {
        return false;
    }
    let name_slice = std::slice::from_raw_parts(name_utf16, name_len);
    let desc_slice = std::slice::from_raw_parts(desc_utf16, desc_len);
    let about_slice = std::slice::from_raw_parts(about_utf16, about_len);
    register_hook_menu(name_slice, desc_slice, about_slice, config_screen_id)
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_register_hook_menu_ex(
    name_utf16: *const u16,
    name_len: usize,
    desc_utf16: *const u16,
    desc_len: usize,
    about_utf16: *const u16,
    about_len: usize,
    version_utf16: *const u16,
    version_len: usize,
    changelog_utf16: *const u16,
    changelog_len: usize,
    config_screen_id: u32,
) -> bool {
    if name_utf16.is_null()
        || name_len == 0
        || desc_utf16.is_null()
        || about_utf16.is_null()
        || version_utf16.is_null()
        || changelog_utf16.is_null()
    {
        return false;
    }
    let name_slice = std::slice::from_raw_parts(name_utf16, name_len);
    let desc_slice = std::slice::from_raw_parts(desc_utf16, desc_len);
    let about_slice = std::slice::from_raw_parts(about_utf16, about_len);
    let version_slice = std::slice::from_raw_parts(version_utf16, version_len);
    let changelog_slice = std::slice::from_raw_parts(changelog_utf16, changelog_len);
    register_hook_menu_ex(
        name_slice,
        desc_slice,
        about_slice,
        version_slice,
        changelog_slice,
        config_screen_id,
    )
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_register_pe_category(
    screen_id: u32,
    title_utf16: *const u16,
    title_len: usize,
) -> bool {
    if title_utf16.is_null() || title_len == 0 {
        return false;
    }
    let title_slice = std::slice::from_raw_parts(title_utf16, title_len);
    register_pe_category(screen_id, title_slice)
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_get_pe_player_ptr() -> *mut c_void {
    get_pe_player_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_refresh_pe_preview() -> bool {
    refresh_pe_preview()
}

#[no_mangle]
pub extern "C" fn nba2k14_menu_alloc_option_id() -> u32 {
    alloc_option_id()
}

#[no_mangle]
pub unsafe extern "C" fn nba2k14_menu_alloc_screen_id(
    plugin_name_utf8: *const std::ffi::c_char,
    screen_name_utf8: *const std::ffi::c_char,
) -> u32 {
    if plugin_name_utf8.is_null() || screen_name_utf8.is_null() {
        return 0;
    }
    let Ok(plugin) = std::ffi::CStr::from_ptr(plugin_name_utf8).to_str() else {
        return 0;
    };
    let Ok(screen) = std::ffi::CStr::from_ptr(screen_name_utf8).to_str() else {
        return 0;
    };
    if plugin.trim().is_empty() || screen.trim().is_empty() {
        return 0;
    }
    alloc_screen_id(plugin, screen)
}

#[no_mangle]
pub extern "C" fn nba2k14_menu_get_version() -> u32 {
    4
}
