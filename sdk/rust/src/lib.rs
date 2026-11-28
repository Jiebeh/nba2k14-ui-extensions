use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

mod win {
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;

    pub type Handle = *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetModuleHandleW(name: *const u16) -> Handle;
        pub fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    }

    pub fn wide(value: &OsStr) -> Vec<u16> {
        value.encode_wide().chain(std::iter::once(0)).collect()
    }
}

pub type OptionId = u32;

/// Non-overlapping 32-bit ID ranges owned by `menu_hook_core.asi` (ABI v4).
///
/// NBA 2K14 identifies every screen, option row, choice label, and modal string by a single
/// 32-bit integer hash. Splitting that 32-bit space into fixed prefixes guarantees that
/// screens, options, choices, modals, and hook menus can never accidentally collide.
pub mod id_namespace {
    /// Mask isolating the top 4-bit namespace prefix (`0xF000_0000`).
    pub const NAMESPACE_MASK: u32 = 0xF000_0000;
    /// Mask isolating the 28-bit local ID within a namespace (`0x0FFF_FFFF`).
    pub const LOCAL_ID_MASK: u32 = 0x0FFF_FFFF;

    /// Built-in `menu_hook_core.asi` menus, labels, and help strings.
    pub const CORE_INTERNAL: u32 = 0x8888_0000;
    /// Dynamically allocated custom `ScreenId`s (`MenuHook::alloc_screen_id`).
    pub const CUSTOM_SCREENS: u32 = 0x9000_0000;
    /// Dynamically allocated globally unique `OptionId`s (`nba2k14_menu_alloc_option_id`).
    pub const CUSTOM_OPTIONS: u32 = 0xA000_0000;
    /// Dynamically allocated choice/picker item label hashes.
    pub const CHOICE_LABELS: u32 = 0xB000_0000;
    /// Ephemeral modal body hashes (freed when the modal closes).
    pub const EPHEMERAL_MODALS: u32 = 0xC000_0000;
    /// External `OPTIONS -> HOOKS` flyout & modal hashes.
    pub const HOOK_MENUS: u32 = 0xD000_0000;
}

/// Well-known menu screen category identifiers recovered from NBA 2K14.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum ScreenId {
    /// In-game pause menu options
    PauseSettings = 0x1ec6b4fc,
    /// Video and graphics settings
    VideoSettings = 0x2ec6b4fc,
    /// Presentation and broadcast settings
    Presentation = 0x3ec6b4fc,
    /// Gameplay difficulty and sliders
    GameplaySliders = 0x4ec6b4fc,
    /// Coach and strategy settings
    CoachSettings = 0x5ec6b4fc,
    /// Controller and keybindings
    Controller = 0x6ec6b4fc,
    /// UI Extensions Config screen
    Config = 0x88881006,
    /// Player Editor HOOK EXTENSIONS sub-category
    PlayerEditor = 0x88883000,
    /// Custom / arbitrary screen ID
    Custom(u32),
}

impl ScreenId {
    pub const fn id(&self) -> u32 {
        match *self {
            ScreenId::PauseSettings => 0x1ec6b4fc,
            ScreenId::VideoSettings => 0x2ec6b4fc,
            ScreenId::Presentation => 0x3ec6b4fc,
            ScreenId::GameplaySliders => 0x4ec6b4fc,
            ScreenId::CoachSettings => 0x5ec6b4fc,
            ScreenId::Controller => 0x6ec6b4fc,
            ScreenId::Config => 0x88881006,
            ScreenId::PlayerEditor => 0x88883000,
            ScreenId::Custom(val) => val,
        }
    }
}

/// Known stock game option hashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum StockOption {
    GameSpeed = 0x48c0876b,
    QuarterLength = 0x0e0addf9,
    Fatigue = 0xc48cf6f4,
    Injuries = 0x72405666,
    ShootingType = 0xf90aa235,
    FtShootingType = 0x29186d74,
    CrowdDetail = 0x6606dde5,
    Custom(u32),
}

impl StockOption {
    pub const fn hash(&self) -> u32 {
        match *self {
            StockOption::GameSpeed => 0x48c0876b,
            StockOption::QuarterLength => 0x0e0addf9,
            StockOption::Fatigue => 0xc48cf6f4,
            StockOption::Injuries => 0x72405666,
            StockOption::ShootingType => 0xf90aa235,
            StockOption::FtShootingType => 0x29186d74,
            StockOption::CrowdDetail => 0x6606dde5,
            StockOption::Custom(val) => val,
        }
    }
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

type FnRegisterToggle = unsafe extern "C" fn(*const NativeToggleDesc) -> bool;
type FnRegisterSlider = unsafe extern "C" fn(*const NativeSliderDesc) -> bool;
type FnRegisterChoice = unsafe extern "C" fn(*const NativeChoiceDesc) -> bool;
type FnUpdateChoiceItems = unsafe extern "C" fn(u32, usize, *const *const u16) -> bool;
type FnRegisterScreenOpenCallback = unsafe extern "C" fn(u32, *mut c_void, extern "C" fn(*mut c_void)) -> bool;
type FnRegisterHeader = unsafe extern "C" fn(*const NativeHeaderDesc) -> bool;
type FnSetOptionVisible = unsafe extern "C" fn(u32, bool) -> bool;
type FnOverrideSliderBounds = unsafe extern "C" fn(u32, i32, i32, i32) -> bool;
type FnShowModal = unsafe extern "C" fn(*const u16, usize) -> bool;
type FnShowImageModal = unsafe extern "C" fn(*const u16, usize, *const i8) -> bool;
type FnShowVcuiInjectedModal = unsafe extern "C" fn();
type FnOpenConfigScreen = unsafe extern "C" fn(
    u32,
    *const u16,
    usize,
    *mut c_void,
    extern "C" fn(*mut c_void),
    extern "C" fn(*mut c_void),
) -> bool;
type FnOpenConfigScreenOn = unsafe extern "C" fn(
    usize,
    u32,
    *const u16,
    usize,
    *mut c_void,
    extern "C" fn(*mut c_void),
    extern "C" fn(*mut c_void),
) -> bool;
type FnRegisterHookMenu = unsafe extern "C" fn(
    *const u16,
    usize,
    *const u16,
    usize,
    *const u16,
    usize,
    u32,
) -> bool;
type FnRegisterHookMenuEx = unsafe extern "C" fn(
    *const u16,
    usize,
    *const u16,
    usize,
    *const u16,
    usize,
    *const u16,
    usize,
    *const u16,
    usize,
    u32,
) -> bool;
type FnRegisterPeCategory = unsafe extern "C" fn(u32, *const u16, usize) -> bool;
type FnGetPePlayerPtr = unsafe extern "C" fn() -> *mut c_void;
type FnRefreshPePreview = unsafe extern "C" fn() -> bool;
type FnRegisterGooeyMenuItem = unsafe extern "C" fn(u32, u32, *const u16, usize, u32) -> bool;
type FnAllocOptionId = unsafe extern "C" fn() -> u32;
type FnAllocScreenId = unsafe extern "C" fn(*const i8, *const i8) -> u32;
type FnGetVersion = unsafe extern "C" fn() -> u32;

struct CoreExports {
    register_toggle: FnRegisterToggle,
    register_slider: FnRegisterSlider,
    register_choice: FnRegisterChoice,
    update_choice_items: Option<FnUpdateChoiceItems>,
    register_screen_open_callback: Option<FnRegisterScreenOpenCallback>,
    register_header: Option<FnRegisterHeader>,
    set_option_visible: FnSetOptionVisible,
    override_slider_bounds: FnOverrideSliderBounds,
    show_modal: Option<FnShowModal>,
    show_image_modal: Option<FnShowImageModal>,
    show_vcui_injected_modal: Option<FnShowVcuiInjectedModal>,
    open_config_screen: Option<FnOpenConfigScreen>,
    open_config_screen_on: Option<FnOpenConfigScreenOn>,
    register_hook_menu: Option<FnRegisterHookMenu>,
    register_hook_menu_ex: Option<FnRegisterHookMenuEx>,
    #[allow(dead_code)]
    register_pe_category: Option<FnRegisterPeCategory>,
    #[allow(dead_code)]
    get_pe_player_ptr: Option<FnGetPePlayerPtr>,
    #[allow(dead_code)]
    refresh_pe_preview: Option<FnRefreshPePreview>,
    register_gooey_menu_item: Option<FnRegisterGooeyMenuItem>,
    alloc_option_id: Option<FnAllocOptionId>,
    alloc_screen_id: Option<FnAllocScreenId>,
    get_version: FnGetVersion,
}

static CORE_EXPORTS: OnceLock<CoreExports> = OnceLock::new();
static NEXT_CUSTOM_ID: AtomicU32 = AtomicU32::new(0x80000000);

fn get_core() -> Result<&'static CoreExports, &'static str> {
    if let Some(c) = CORE_EXPORTS.get() {
        return Ok(c);
    }
    let mut module = std::ptr::null_mut();
    for candidate in ["menu_hook_core.asi", "UIExtensions.asi"] {
        let module_name = win::wide(std::ffi::OsStr::new(candidate));
        module = unsafe { win::GetModuleHandleW(module_name.as_ptr()) };
        if !module.is_null() {
            break;
        }
    }
    if module.is_null() {
        return Err("menu_hook_core.asi is not loaded in process");
    }

    let exports = unsafe {
        macro_rules! resolve {
            ($name:literal, $ty:ty) => {{
                let proc = win::GetProcAddress(module, concat!($name, "\0").as_ptr());
                if proc.is_null() {
                    return Err(concat!("Missing export: ", $name));
                }
                std::mem::transmute::<*mut c_void, $ty>(proc)
            }};
        }

        macro_rules! resolve_opt {
            ($name:literal, $ty:ty) => {{
                let proc = win::GetProcAddress(module, concat!($name, "\0").as_ptr());
                if proc.is_null() {
                    None
                } else {
                    Some(std::mem::transmute::<*mut c_void, $ty>(proc))
                }
            }};
        }

        CoreExports {
            register_toggle: resolve!("nba2k14_menu_register_toggle", FnRegisterToggle),
            register_slider: resolve!("nba2k14_menu_register_slider", FnRegisterSlider),
            register_choice: resolve!("nba2k14_menu_register_choice", FnRegisterChoice),
            update_choice_items: resolve_opt!("nba2k14_menu_update_choice_items", FnUpdateChoiceItems),
            register_screen_open_callback: resolve_opt!(
                "nba2k14_menu_register_screen_open_callback",
                FnRegisterScreenOpenCallback
            ),
            register_header: resolve_opt!("nba2k14_menu_register_header", FnRegisterHeader),
            set_option_visible: resolve!("nba2k14_menu_set_option_visible", FnSetOptionVisible),
            override_slider_bounds: resolve!("nba2k14_menu_override_slider_bounds", FnOverrideSliderBounds),
            show_modal: resolve_opt!("nba2k14_menu_show_modal", FnShowModal),
            show_image_modal: resolve_opt!("nba2k14_menu_show_image_modal", FnShowImageModal),
            show_vcui_injected_modal: resolve_opt!("nba2k14_menu_show_vcui_injected_modal", FnShowVcuiInjectedModal),
            open_config_screen: resolve_opt!("nba2k14_menu_open_config_screen", FnOpenConfigScreen),
            open_config_screen_on: resolve_opt!("nba2k14_menu_open_config_screen_on", FnOpenConfigScreenOn),
            register_hook_menu: resolve_opt!("nba2k14_menu_register_hook_menu", FnRegisterHookMenu),
            register_hook_menu_ex: resolve_opt!("nba2k14_menu_register_hook_menu_ex", FnRegisterHookMenuEx),
            register_pe_category: resolve_opt!("nba2k14_menu_register_pe_category", FnRegisterPeCategory),
            get_pe_player_ptr: resolve_opt!("nba2k14_menu_get_pe_player_ptr", FnGetPePlayerPtr),
            refresh_pe_preview: resolve_opt!("nba2k14_menu_refresh_pe_preview", FnRefreshPePreview),
            register_gooey_menu_item: resolve_opt!(
                "nba2k14_menu_register_gooey_menu_item",
                FnRegisterGooeyMenuItem
            ),
            alloc_option_id: resolve_opt!("nba2k14_menu_alloc_option_id", FnAllocOptionId),
            alloc_screen_id: resolve_opt!("nba2k14_menu_alloc_screen_id", FnAllocScreenId),
            get_version: resolve!("nba2k14_menu_get_version", FnGetVersion),
        }
    };
    let _ = CORE_EXPORTS.set(exports);
    Ok(CORE_EXPORTS.get().unwrap())
}

/// Primary client handle for extending NBA 2K14's menus.
#[derive(Debug, Clone, Copy)]
pub struct MenuHook;

impl MenuHook {
    /// Connects to the active menu hook core in the game process.
    pub fn get() -> Result<Self, &'static str> {
        let _ = get_core()?;
        Ok(Self)
    }

    /// Allocates a globally unique, collision-free `ScreenId` from `menu_hook_core.asi`
    /// keyed by `(plugin_name, screen_name)`. Calling it again with the same pair returns the same ID.
    pub fn alloc_screen_id(&self, plugin_name: &str, screen_name: &str) -> Result<ScreenId, &'static str> {
        let core = get_core()?;
        let Some(alloc) = core.alloc_screen_id else {
            return Err("menu_hook_core.asi does not export nba2k14_menu_alloc_screen_id (requires ABI v4+)");
        };
        let Ok(c_plugin) = std::ffi::CString::new(plugin_name) else {
            return Err("Invalid plugin name");
        };
        let Ok(c_screen) = std::ffi::CString::new(screen_name) else {
            return Err("Invalid screen name");
        };
        let id = unsafe { alloc(c_plugin.as_ptr(), c_screen.as_ptr()) };
        if id == 0 {
            Err("Core rejected screen ID allocation")
        } else {
            Ok(ScreenId::Custom(id))
        }
    }

    /// Obtains an API context targeted at a specific menu screen.
    pub fn screen(&self, screen: ScreenId) -> ScreenScope {
        ScreenScope { screen_id: screen.id() }
    }

    /// Sets the visibility of any stock or custom option by hash.
    pub fn set_option_visible(&self, option_hash: u32, visible: bool) -> Result<(), &'static str> {
        let core = get_core()?;
        if unsafe { (core.set_option_visible)(option_hash, visible) } {
            Ok(())
        } else {
            Err("Failed to update option visibility")
        }
    }

    /// Dynamically replaces the selectable choice labels for an existing custom choice option.
    pub fn update_choice_items(&self, option_id: OptionId, choices: &[&str]) -> Result<(), &'static str> {
        let core = get_core()?;
        let Some(func) = core.update_choice_items else {
            return Err("menu_hook_core.asi does not export nba2k14_menu_update_choice_items");
        };
        if choices.is_empty() {
            return Err("Choice list must not be empty");
        }
        let wide_choices: Vec<Vec<u16>> = choices
            .iter()
            .map(|s| win::wide(std::ffi::OsStr::new(s)))
            .collect();
        let choice_ptrs: Vec<*const u16> = wide_choices.iter().map(|w| w.as_ptr()).collect();
        if unsafe { func(option_id, choice_ptrs.len(), choice_ptrs.as_ptr()) } {
            Ok(())
        } else {
            Err("Core rejected choice item update")
        }
    }

    /// Registers a callback invoked whenever a custom/hook settings screen is opened (`msg == 1`).
    pub fn on_screen_open<F>(&self, screen: ScreenId, callback: F) -> Result<(), &'static str>
    where
        F: FnMut() + Send + 'static,
    {
        let core = get_core()?;
        let Some(func) = core.register_screen_open_callback else {
            return Err("menu_hook_core.asi does not export nba2k14_menu_register_screen_open_callback");
        };
        struct OpenCbCtx<F> {
            callback: F,
        }
        let ctx = Box::into_raw(Box::new(OpenCbCtx { callback }));
        extern "C" fn trampoline<F: FnMut()>(ctx: *mut c_void) {
            let data = unsafe { &mut *(ctx as *mut OpenCbCtx<F>) };
            (data.callback)();
        }
        if unsafe { func(screen.id(), ctx as *mut c_void, trampoline::<F>) } {
            Ok(())
        } else {
            let _ = unsafe { Box::from_raw(ctx) };
            Err("Core rejected screen-open callback registration")
        }
    }

    /// Hides a stock option completely from the menu.
    pub fn hide_option(&self, option: StockOption) -> Result<(), &'static str> {
        self.set_option_visible(option.hash(), false)
    }

    /// Overrides min, max, and step increments on an existing stock slider.
    pub fn override_slider_bounds(&self, option: StockOption, min: i32, max: i32, step: i32) -> Result<(), &'static str> {
        let core = get_core()?;
        if unsafe { (core.override_slider_bounds)(option.hash(), min, max, step) } {
            Ok(())
        } else {
            Err("Failed to override slider bounds")
        }
    }

    /// Returns the active ABI version of the menu hook core.
    pub fn version(&self) -> Result<u32, &'static str> {
        let core = get_core()?;
        Ok(unsafe { (core.get_version)() })
    }

    /// Displays a native modal dialog with the given body text.
    pub fn show_modal(&self, body_text: &str) -> bool {
        show_modal(body_text)
    }

    /// Displays a native modal dialog with an image (PNG/JPG) rendered in the upper panel.
    pub fn show_image_modal(&self, image_path: &str, body_text: &str) -> bool {
        show_image_modal(image_path, body_text)
    }

    /// Displays the live runtime VCUI-injected modal demo.
    pub fn show_vcui_injected_modal(&self) -> bool {
        show_vcui_injected_modal()
    }

    /// Opens a custom VCUI configuration screen with Enter/Escape callbacks.
    pub fn open_config_screen(
        &self,
        screen: ScreenId,
        title: &str,
        user_data: *mut c_void,
        on_confirm: extern "C" fn(*mut c_void),
        on_cancel: extern "C" fn(*mut c_void),
    ) -> bool {
        let Ok(core) = get_core() else { return false; };
        let Some(func) = core.open_config_screen else { return false; };
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { func(screen.id(), wide.as_ptr(), wide.len() - 1, user_data, on_confirm, on_cancel) }
    }

    /// Opens a custom VCUI configuration screen on a specific `screen_host` pointer.
    pub fn open_config_screen_on(
        &self,
        screen_host: usize,
        screen: ScreenId,
        title: &str,
        user_data: *mut c_void,
        on_confirm: extern "C" fn(*mut c_void),
        on_cancel: extern "C" fn(*mut c_void),
    ) -> bool {
        let Ok(core) = get_core() else { return false; };
        let Some(func) = core.open_config_screen_on else { return false; };
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { func(screen_host, screen.id(), wide.as_ptr(), wide.len() - 1, user_data, on_confirm, on_cancel) }
    }

    /// Registers a hook's own entry under `OPTIONS -> HOOKS` with `ABOUT` and `CONFIG`.
    pub fn register_hook_menu(
        &self,
        name: &str,
        description: &str,
        about_text: &str,
        config_screen: ScreenId,
    ) -> bool {
        let Ok(core) = get_core() else { return false; };
        let Some(func) = core.register_hook_menu else { return false; };
        let name_w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let desc_w: Vec<u16> = description.encode_utf16().chain(std::iter::once(0)).collect();
        let about_w: Vec<u16> = about_text.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            func(
                name_w.as_ptr(),
                name_w.len() - 1,
                desc_w.as_ptr(),
                desc_w.len() - 1,
                about_w.as_ptr(),
                about_w.len() - 1,
                config_screen.id(),
            )
        }
    }

    /// Registers a hook's entry under `OPTIONS -> HOOKS` with `CONFIG` (top) and `ABOUT` (bottom),
    /// including a version footer and a `Changelog` modal button.
    pub fn register_hook_menu_with_changelog(
        &self,
        name: &str,
        description: &str,
        about_text: &str,
        version: &str,
        changelog_text: &str,
        config_screen: ScreenId,
    ) -> bool {
        let Ok(core) = get_core() else { return false; };
        if let Some(func) = core.register_hook_menu_ex {
            let name_w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let desc_w: Vec<u16> = description.encode_utf16().chain(std::iter::once(0)).collect();
            let about_w: Vec<u16> = about_text.encode_utf16().chain(std::iter::once(0)).collect();
            let ver_w: Vec<u16> = version.encode_utf16().chain(std::iter::once(0)).collect();
            let cl_w: Vec<u16> = changelog_text.encode_utf16().chain(std::iter::once(0)).collect();
            return unsafe {
                func(
                    name_w.as_ptr(),
                    name_w.len() - 1,
                    desc_w.as_ptr(),
                    desc_w.len() - 1,
                    about_w.as_ptr(),
                    about_w.len() - 1,
                    ver_w.as_ptr(),
                    ver_w.len() - 1,
                    cl_w.as_ptr(),
                    cl_w.len() - 1,
                    config_screen.id(),
                )
            };
        }
        self.register_hook_menu(name, description, about_text, config_screen)
    }

    /// Registers a new custom sub-category tab inside the Player Editor (`< VITALS ... >`).
    pub fn register_player_editor_category(&self, screen: ScreenId, title: &str) -> bool {
        let Ok(core) = get_core() else { return false; };
        let Some(func) = core.register_pe_category else { return false; };
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { func(screen.id(), wide.as_ptr(), wide.len() - 1) }
    }

    /// Returns the native player record pointer currently open in Player Editor (or null).
    pub fn pe_player_ptr(&self) -> *mut c_void {
        let Ok(core) = get_core() else { return std::ptr::null_mut(); };
        let Some(func) = core.get_pe_player_ptr else { return std::ptr::null_mut(); };
        unsafe { func() }
    }

    /// Triggers a live 3D player model preview refresh in Player Editor.
    pub fn refresh_pe_preview(&self) -> bool {
        let Ok(core) = get_core() else { return false; };
        let Some(func) = core.refresh_pe_preview else { return false; };
        unsafe { func() }
    }

    /// Injects a custom button into a native Gooey menu scene (e.g. Blacktop landing `0x16DC10C6`),
    /// inserting it directly above the existing item matching `insert_before_label_hash`
    /// (e.g. `EXIT = 0xCF347CC5`) and pushing `target_screen` when selected.
    pub fn add_gooey_menu_item(
        &self,
        movie_id: u32,
        insert_before_label_hash: u32,
        label: &str,
        target_screen: ScreenId,
    ) -> bool {
        let Ok(core) = get_core() else { return false; };
        let Some(func) = core.register_gooey_menu_item else { return false; };
        let wide: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            func(
                movie_id,
                insert_before_label_hash,
                wide.as_ptr(),
                wide.len() - 1,
                target_screen.id(),
            )
        }
    }
}

/// Displays a native modal dialog with the given body text.
pub fn show_modal(body_text: &str) -> bool {
    let Ok(core) = get_core() else { return false; };
    let Some(f) = core.show_modal else { return false; };
    let wide = win::wide(std::ffi::OsStr::new(body_text));
    unsafe { f(wide.as_ptr(), wide.len()) }
}

/// Displays a native modal dialog with an image (PNG/JPG) rendered in the upper panel (SDK v2).
pub fn show_image_modal(image_path: &str, body_text: &str) -> bool {
    let Ok(core) = get_core() else { return false; };
    let Some(f) = core.show_image_modal else { return false; };
    let wide = win::wide(std::ffi::OsStr::new(body_text));
    let Ok(c_path) = std::ffi::CString::new(image_path) else { return false; };
    unsafe { f(wide.as_ptr(), wide.len(), c_path.as_ptr()) }
}

/// Displays the live runtime VCUI-injected modal demo (SDK v2).
pub fn show_vcui_injected_modal() -> bool {
    let Ok(core) = get_core() else { return false; };
    let Some(f) = core.show_vcui_injected_modal else { return false; };
    unsafe { f(); }
    true
}

/// Builder scope tied to a specific menu screen.
pub struct ScreenScope {
    screen_id: u32,
}

impl ScreenScope {
    /// Allocates a globally unique `OptionId` from `menu_hook_core.asi` (ABI v4+) so multiple
    /// ASI plugins sharing the same screen never collide, falling back to a local ID on older cores.
    fn next_option_id(&self) -> u32 {
        if let Ok(core) = get_core() {
            if let Some(alloc) = core.alloc_option_id {
                let id = unsafe { alloc() };
                if id != 0 {
                    return id;
                }
            }
        }
        let seq = NEXT_CUSTOM_ID.fetch_add(1, Ordering::Relaxed) & 0xFF;
        let screen_tag = ((self.screen_id >> 8) ^ (self.screen_id & 0xFF)) & 0xFF;
        0x8100_0000 | (screen_tag << 8) | seq
    }

    /// Adds a non-interactive section/category header row (`row_type = 7`) to this screen.
    pub fn add_header(&self, label: &str) -> Result<OptionId, &'static str> {
        let core = get_core()?;
        let Some(register_header) = core.register_header else {
            return Err("Core does not export nba2k14_menu_register_header");
        };
        let option_id = self.next_option_id();
        let wide_label = win::wide(std::ffi::OsStr::new(label));
        let desc = NativeHeaderDesc {
            screen_id: self.screen_id,
            option_id,
            label_utf16: wide_label.as_ptr(),
            label_len: wide_label.len(),
        };
        if unsafe { register_header(&desc) } {
            std::mem::forget(wide_label);
            Ok(option_id)
        } else {
            Err("Core rejected header registration")
        }
    }

    /// Adds an ON / OFF toggle item to this screen.
    pub fn add_toggle<F>(&self, label: &str, initial: bool, on_change: F) -> Result<OptionId, &'static str>
    where
        F: FnMut(bool) + Send + 'static,
    {
        let core = get_core()?;
        let option_id = self.next_option_id();
        let wide_label = win::wide(std::ffi::OsStr::new(label));

        struct ToggleContext<F> {
            current: bool,
            callback: F,
        }

        let ctx = Box::into_raw(Box::new(ToggleContext {
            current: initial,
            callback: on_change,
        }));

        extern "C" fn getter_trampoline<F: FnMut(bool)>(ctx: *mut c_void) -> i32 {
            let data = unsafe { &*(ctx as *const ToggleContext<F>) };
            if data.current { 1 } else { 0 }
        }

        extern "C" fn setter_trampoline<F: FnMut(bool)>(ctx: *mut c_void, new_val: i32) {
            let data = unsafe { &mut *(ctx as *mut ToggleContext<F>) };
            data.current = new_val != 0;
            (data.callback)(data.current);
        }

        let desc = NativeToggleDesc {
            screen_id: self.screen_id,
            option_id,
            label_utf16: wide_label.as_ptr(),
            label_len: wide_label.len(),
            user_data: ctx as *mut c_void,
            getter: getter_trampoline::<F>,
            setter: setter_trampoline::<F>,
        };

        let success = unsafe { (core.register_toggle)(&desc) };
        if success {
            std::mem::forget(wide_label);
            Ok(option_id)
        } else {
            let _ = unsafe { Box::from_raw(ctx) };
            Err("Core rejected toggle registration")
        }
    }

    /// Adds a numeric slider item to this screen.
    pub fn add_slider<F>(&self, label: &str, initial: i32, min: i32, max: i32, step: i32, on_change: F) -> Result<OptionId, &'static str>
    where
        F: FnMut(i32) + Send + 'static,
    {
        let core = get_core()?;
        let option_id = self.next_option_id();
        let wide_label = win::wide(std::ffi::OsStr::new(label));

        struct SliderContext<F> {
            current: i32,
            callback: F,
        }

        let ctx = Box::into_raw(Box::new(SliderContext {
            current: initial.clamp(min, max),
            callback: on_change,
        }));

        extern "C" fn getter_trampoline<F: FnMut(i32)>(ctx: *mut c_void) -> i32 {
            let data = unsafe { &*(ctx as *const SliderContext<F>) };
            data.current
        }

        extern "C" fn setter_trampoline<F: FnMut(i32)>(ctx: *mut c_void, new_val: i32) {
            let data = unsafe { &mut *(ctx as *mut SliderContext<F>) };
            data.current = new_val;
            (data.callback)(data.current);
        }

        let desc = NativeSliderDesc {
            screen_id: self.screen_id,
            option_id,
            label_utf16: wide_label.as_ptr(),
            label_len: wide_label.len(),
            min,
            max,
            step,
            user_data: ctx as *mut c_void,
            getter: getter_trampoline::<F>,
            setter: setter_trampoline::<F>,
        };

        let success = unsafe { (core.register_slider)(&desc) };
        if success {
            std::mem::forget(wide_label);
            Ok(option_id)
        } else {
            let _ = unsafe { Box::from_raw(ctx) };
            Err("Core rejected slider registration")
        }
    }

    /// Adds a multi-choice option item (select carousel) to this screen.
    pub fn add_choice<F>(&self, label: &str, choices: &[&str], initial_idx: usize, on_change: F) -> Result<OptionId, &'static str>
    where
        F: FnMut(usize) + Send + 'static,
    {
        let core = get_core()?;
        let option_id = self.next_option_id();
        let wide_label = win::wide(std::ffi::OsStr::new(label));

        let wide_choices: Vec<Vec<u16>> = choices.iter().map(|s| win::wide(std::ffi::OsStr::new(s))).collect();
        let choice_ptrs: Vec<*const u16> = wide_choices.iter().map(|w| w.as_ptr()).collect();

        struct ChoiceContext<F> {
            current: usize,
            callback: F,
            _choices: Vec<Vec<u16>>,
            _choice_ptrs: Vec<*const u16>,
        }

        let ctx = Box::into_raw(Box::new(ChoiceContext {
            current: initial_idx,
            callback: on_change,
            _choices: wide_choices,
            _choice_ptrs: choice_ptrs.clone(),
        }));

        extern "C" fn getter_trampoline<F: FnMut(usize)>(ctx: *mut c_void) -> i32 {
            let data = unsafe { &*(ctx as *const ChoiceContext<F>) };
            data.current as i32
        }

        extern "C" fn setter_trampoline<F: FnMut(usize)>(ctx: *mut c_void, new_idx: i32) {
            let data = unsafe { &mut *(ctx as *mut ChoiceContext<F>) };
            data.current = new_idx.max(0) as usize;
            (data.callback)(data.current);
        }

        let desc = NativeChoiceDesc {
            screen_id: self.screen_id,
            option_id,
            label_utf16: wide_label.as_ptr(),
            label_len: wide_label.len(),
            choice_count: choices.len(),
            choices_utf16: choice_ptrs.as_ptr(),
            user_data: ctx as *mut c_void,
            getter: getter_trampoline::<F>,
            setter: setter_trampoline::<F>,
        };

        let success = unsafe { (core.register_choice)(&desc) };
        if success {
            std::mem::forget(wide_label);
            Ok(option_id)
        } else {
            let _ = unsafe { Box::from_raw(ctx) };
            Err("Core rejected choice registration")
        }
    }

    /// Adds an ON / OFF toggle backed by external getter and setter closures.
    pub fn add_toggle_dynamic<G, S>(&self, label: &str, getter: G, setter: S) -> Result<OptionId, &'static str>
    where
        G: Fn() -> bool + Send + 'static,
        S: FnMut(bool) + Send + 'static,
    {
        let core = get_core()?;
        let option_id = self.next_option_id();
        let wide_label = win::wide(std::ffi::OsStr::new(label));

        struct DynToggleCtx<G, S> {
            getter: G,
            setter: S,
        }

        let ctx = Box::into_raw(Box::new(DynToggleCtx { getter, setter }));

        extern "C" fn get_tramp<G: Fn() -> bool, S>(ctx: *mut c_void) -> i32 {
            let data = unsafe { &*(ctx as *const DynToggleCtx<G, S>) };
            if (data.getter)() { 1 } else { 0 }
        }

        extern "C" fn set_tramp<G, S: FnMut(bool)>(ctx: *mut c_void, new_val: i32) {
            let data = unsafe { &mut *(ctx as *mut DynToggleCtx<G, S>) };
            (data.setter)(new_val != 0);
        }

        let desc = NativeToggleDesc {
            screen_id: self.screen_id,
            option_id,
            label_utf16: wide_label.as_ptr(),
            label_len: wide_label.len(),
            user_data: ctx as *mut c_void,
            getter: get_tramp::<G, S>,
            setter: set_tramp::<G, S>,
        };

        if unsafe { (core.register_toggle)(&desc) } {
            std::mem::forget(wide_label);
            Ok(option_id)
        } else {
            let _ = unsafe { Box::from_raw(ctx) };
            Err("Core rejected toggle registration")
        }
    }

    /// Adds a numeric slider backed by external getter and setter closures.
    pub fn add_slider_dynamic<G, S>(
        &self,
        label: &str,
        min: i32,
        max: i32,
        step: i32,
        getter: G,
        setter: S,
    ) -> Result<OptionId, &'static str>
    where
        G: Fn() -> i32 + Send + 'static,
        S: FnMut(i32) + Send + 'static,
    {
        let core = get_core()?;
        let option_id = self.next_option_id();
        let wide_label = win::wide(std::ffi::OsStr::new(label));

        struct DynSliderCtx<G, S> {
            min: i32,
            max: i32,
            getter: G,
            setter: S,
        }

        let ctx = Box::into_raw(Box::new(DynSliderCtx { min, max, getter, setter }));

        extern "C" fn get_tramp<G: Fn() -> i32, S>(ctx: *mut c_void) -> i32 {
            let data = unsafe { &*(ctx as *const DynSliderCtx<G, S>) };
            (data.getter)().clamp(data.min, data.max)
        }

        extern "C" fn set_tramp<G, S: FnMut(i32)>(ctx: *mut c_void, new_val: i32) {
            let data = unsafe { &mut *(ctx as *mut DynSliderCtx<G, S>) };
            (data.setter)(new_val.clamp(data.min, data.max));
        }

        let desc = NativeSliderDesc {
            screen_id: self.screen_id,
            option_id,
            label_utf16: wide_label.as_ptr(),
            label_len: wide_label.len(),
            min,
            max,
            step,
            user_data: ctx as *mut c_void,
            getter: get_tramp::<G, S>,
            setter: set_tramp::<G, S>,
        };

        if unsafe { (core.register_slider)(&desc) } {
            std::mem::forget(wide_label);
            Ok(option_id)
        } else {
            let _ = unsafe { Box::from_raw(ctx) };
            Err("Core rejected slider registration")
        }
    }

    /// Adds a multi-choice selector backed by external getter and setter closures.
    pub fn add_choice_dynamic<G, S>(
        &self,
        label: &str,
        choices: &[&str],
        getter: G,
        setter: S,
    ) -> Result<OptionId, &'static str>
    where
        G: Fn() -> usize + Send + 'static,
        S: FnMut(usize) + Send + 'static,
    {
        let core = get_core()?;
        let option_id = self.next_option_id();
        let wide_label = win::wide(std::ffi::OsStr::new(label));
        let wide_choices: Vec<Vec<u16>> = choices.iter().map(|s| win::wide(std::ffi::OsStr::new(s))).collect();
        let choice_ptrs: Vec<*const u16> = wide_choices.iter().map(|w| w.as_ptr()).collect();

        struct DynChoiceCtx<G, S> {
            getter: G,
            setter: S,
            _choices: Vec<Vec<u16>>,
            _choice_ptrs: Vec<*const u16>,
        }

        let ctx = Box::into_raw(Box::new(DynChoiceCtx {
            getter,
            setter,
            _choices: wide_choices,
            _choice_ptrs: choice_ptrs.clone(),
        }));

        extern "C" fn get_tramp<G: Fn() -> usize, S>(ctx: *mut c_void) -> i32 {
            let data = unsafe { &*(ctx as *const DynChoiceCtx<G, S>) };
            (data.getter)() as i32
        }

        extern "C" fn set_tramp<G, S: FnMut(usize)>(ctx: *mut c_void, new_idx: i32) {
            let data = unsafe { &mut *(ctx as *mut DynChoiceCtx<G, S>) };
            (data.setter)(new_idx.max(0) as usize);
        }

        let desc = NativeChoiceDesc {
            screen_id: self.screen_id,
            option_id,
            label_utf16: wide_label.as_ptr(),
            label_len: wide_label.len(),
            choice_count: choices.len(),
            choices_utf16: choice_ptrs.as_ptr(),
            user_data: ctx as *mut c_void,
            getter: get_tramp::<G, S>,
            setter: set_tramp::<G, S>,
        };

        if unsafe { (core.register_choice)(&desc) } {
            std::mem::forget(wide_label);
            Ok(option_id)
        } else {
            let _ = unsafe { Box::from_raw(ctx) };
            Err("Core rejected choice registration")
        }
    }

    /// Hides an option from this screen.
    pub fn hide_option(&self, option: StockOption) -> Result<(), &'static str> {
        MenuHook::get()?.set_option_visible(option.hash(), false)
    }

    /// Overrides slider bounds on this screen.
    pub fn override_slider_bounds(&self, option: StockOption, min: i32, max: i32, step: i32) -> Result<(), &'static str> {
        MenuHook::get()?.override_slider_bounds(option, min, max, step)
    }
}
