pub mod native;
pub mod registry;
pub mod hooks;
pub mod image_modal;
pub mod vcui_inject;
pub mod config;
pub mod ffi;
pub mod flyout;
pub mod gooey_menu;

use nba_win32_ffi as win;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

static SELF: AtomicUsize = AtomicUsize::new(0);

pub fn self_module_handle() -> usize {
    SELF.load(Ordering::Acquire)
}

unsafe extern "system" fn start(_module: *mut c_void) -> u32 {
    let _ = win::scoreboard_log("menu_hook_core", "NBA 2K14 Native Menu Hook Core initialized");
    config::load_config();
    hooks::install_hooks();
    register_intro_options();
    0
}

unsafe fn reg_toggle(
    screen_id: u32,
    option_id: u32,
    title: &str,
    read_only: bool,
    getter: extern "C" fn(*mut c_void) -> i32,
    setter: extern "C" fn(*mut c_void, i32),
    data: *mut c_void,
) {
    let lbl = win::wide(std::ffi::OsStr::new(title));
    let desc = ffi::NativeToggleDesc {
        screen_id,
        option_id,
        label_utf16: lbl.as_ptr(),
        label_len: lbl.len(),
        user_data: data,
        getter,
        setter,
    };
    ffi::nba2k14_menu_register_toggle(&desc);
    std::mem::forget(lbl);
    if read_only {
        if let Ok(mut reg) = registry::registry().lock() {
            if let Some(last) = reg.toggles.last_mut() {
                if last.option_id == option_id {
                    last.read_only = true;
                }
            }
        }
    }
}

unsafe fn reg_slider(
    screen_id: u32,
    option_id: u32,
    title: &str,
    min: i32,
    max: i32,
    step: i32,
    read_only: bool,
    state: &'static AtomicI32,
) {
    extern "C" fn atomic_get(ctx: *mut c_void) -> i32 {
        unsafe { (*(ctx as *const AtomicI32)).load(Ordering::Relaxed) }
    }
    extern "C" fn atomic_set(ctx: *mut c_void, val: i32) {
        unsafe { (*(ctx as *const AtomicI32)).store(val, Ordering::Relaxed) }
    }

    let lbl = win::wide(std::ffi::OsStr::new(title));
    let desc = ffi::NativeSliderDesc {
        screen_id,
        option_id,
        label_utf16: lbl.as_ptr(),
        label_len: lbl.len(),
        min,
        max,
        step,
        user_data: state as *const AtomicI32 as *mut c_void,
        getter: atomic_get,
        setter: atomic_set,
    };
    ffi::nba2k14_menu_register_slider(&desc);
    std::mem::forget(lbl);
    if read_only {
        if let Ok(mut reg) = registry::registry().lock() {
            if let Some(last) = reg.sliders.last_mut() {
                if last.option_id == option_id {
                    last.read_only = true;
                }
            }
        }
    }
}

unsafe fn reg_choice(
    screen_id: u32,
    option_id: u32,
    title: &str,
    items: &[&str],
    read_only: bool,
    state: &'static AtomicI32,
) {
    extern "C" fn atomic_get(ctx: *mut c_void) -> i32 {
        unsafe { (*(ctx as *const AtomicI32)).load(Ordering::Relaxed) }
    }
    extern "C" fn atomic_set(ctx: *mut c_void, val: i32) {
        unsafe { (*(ctx as *const AtomicI32)).store(val, Ordering::Relaxed) }
    }

    let lbl = win::wide(std::ffi::OsStr::new(title));
    let mut wide_items: Vec<Vec<u16>> = items
        .iter()
        .map(|s| win::wide(std::ffi::OsStr::new(s)))
        .collect();
    let ptrs: Vec<*const u16> = wide_items.iter().map(|v| v.as_ptr()).collect();
    let desc = ffi::NativeChoiceDesc {
        screen_id,
        option_id,
        label_utf16: lbl.as_ptr(),
        label_len: lbl.len(),
        choice_count: ptrs.len(),
        choices_utf16: ptrs.as_ptr(),
        user_data: state as *const AtomicI32 as *mut c_void,
        getter: atomic_get,
        setter: atomic_set,
    };
    ffi::nba2k14_menu_register_choice(&desc);
    std::mem::forget(lbl);
    for w in wide_items.drain(..) {
        std::mem::forget(w);
    }
    if read_only {
        if let Ok(mut reg) = registry::registry().lock() {
            if let Some(last) = reg.choices.last_mut() {
                if last.option_id == option_id {
                    last.read_only = true;
                }
            }
        }
    }
}

unsafe fn reg_picker(
    screen_id: u32,
    option_id: u32,
    title: &str,
    items: &[(&str, &str)],
    read_only: bool,
    style: registry::PickerStyle,
    state: &'static AtomicI32,
) {
    extern "C" fn atomic_get(ctx: *mut c_void) -> i32 {
        unsafe { (*(ctx as *const AtomicI32)).load(Ordering::Relaxed) }
    }
    extern "C" fn atomic_set(ctx: *mut c_void, val: i32) {
        unsafe { (*(ctx as *const AtomicI32)).store(val, Ordering::Relaxed) }
    }

    let label = win::wide(std::ffi::OsStr::new(title));
    let mut choice_hashes = Vec::new();
    let mut choice_desc_hashes = Vec::new();
    let mut reg = registry::registry().lock().unwrap();
    reg.labels.insert(option_id, label.clone());

    for (idx, &(name, desc)) in items.iter().enumerate() {
        let lbl_hash = 0x88A00000u32.wrapping_add((option_id & 0xFFFF) * 32 + idx as u32);
        let desc_hash = 0x88B00000u32.wrapping_add((option_id & 0xFFFF) * 32 + idx as u32);
        reg.labels.insert(lbl_hash, win::wide(std::ffi::OsStr::new(name)));
        reg.labels.insert(desc_hash, win::wide(std::ffi::OsStr::new(desc)));
        choice_hashes.push(lbl_hash);
        choice_desc_hashes.push(desc_hash);
    }

    let mut custom = registry::CustomPickerData {
        screen_id,
        option_id,
        label,
        choice_hashes,
        choice_desc_hashes,
        read_only,
        style,
        user_data: state as *const AtomicI32 as *mut c_void,
        getter: atomic_get,
        setter: atomic_set,
        native_instance: Box::new(native::NativeToggleOption {
            vptr: native::VTABLE_TOGGLE,
            on_change: 0,
            getter: 0,
            setter: 0,
        }),
        flyout_desc: 0,
    };
    hooks::prepare_native_picker_format(&mut custom);
    reg.pickers.push(custom);
}

// Persistent state for original custom UI-Extension options (no stock game reuse)
static EX_ACCENT_PALETTE: AtomicI32 = AtomicI32::new(0); // CYAN PULSE
static EX_ENGINE_BUILD: AtomicI32 = AtomicI32::new(0);   // RUST ASI V1 (read-only)
static EX_TRANSITION: AtomicI32 = AtomicI32::new(1);     // SLIDE
static EX_REPEAT_PROFILE: AtomicI32 = AtomicI32::new(1); // SNAPPY
static EX_FONT_WEIGHT: AtomicI32 = AtomicI32::new(1);    // MEDIUM
static EX_MODAL_ANCHOR: AtomicI32 = AtomicI32::new(0);   // CENTERED
static EX_CORE_LOCKED: AtomicI32 = AtomicI32::new(100);  // 100 (read-only)
static EX_FADE_SPEED: AtomicI32 = AtomicI32::new(65);
static EX_PANEL_OPACITY: AtomicI32 = AtomicI32::new(85);
static EX_FONT_SCALE: AtomicI32 = AtomicI32::new(50);
static EX_GLOW_INTENSITY: AtomicI32 = AtomicI32::new(40);
static EX_ROW_PADDING: AtomicI32 = AtomicI32::new(30);
static EX_SCROLL_DAMPING: AtomicI32 = AtomicI32::new(70);
static EX_FRAME_PACING: AtomicI32 = AtomicI32::new(90);
static EX_LOG_RETENTION: AtomicI32 = AtomicI32::new(60);
static EX_THUNK_CACHE: AtomicI32 = AtomicI32::new(25);
static EX_INPUT_SENS: AtomicI32 = AtomicI32::new(55);
static EX_MODAL_DIM: AtomicI32 = AtomicI32::new(75);
static EX_DIAG_LOG: AtomicI32 = AtomicI32::new(1);
static EX_AUTO_PLUGINS: AtomicI32 = AtomicI32::new(1);
static EX_STRICT_ISOLATE: AtomicI32 = AtomicI32::new(1);
static EX_TELEMETRY_BADGE: AtomicI32 = AtomicI32::new(0);
static EX_PK_HUD_LAYOUT: AtomicI32 = AtomicI32::new(1);
static EX_PK_COLOR_LUT: AtomicI32 = AtomicI32::new(0);
static EX_PK_DIAG_MODE: AtomicI32 = AtomicI32::new(2);
static EX_PK_CURVE: AtomicI32 = AtomicI32::new(1);
static EX_PK_FONT_FAM: AtomicI32 = AtomicI32::new(0);
static EX_PK_MY_SHOES: AtomicI32 = AtomicI32::new(0);

// Persistent state for Player Editor custom sub-category ("HOOK EXTENSIONS")
static PE_PROFILE_PRESET: AtomicI32 = AtomicI32::new(0);
static PE_HOOK_STATUS: AtomicI32 = AtomicI32::new(0);
static PE_SYNC_STRENGTH: AtomicI32 = AtomicI32::new(75);
static PE_LOCKED_HEALTH: AtomicI32 = AtomicI32::new(88);
static PE_OVERRIDE_FLAG: AtomicI32 = AtomicI32::new(1);
static PE_PK_MY_SHOES: AtomicI32 = AtomicI32::new(0);
static PE_PK_STYLE: AtomicI32 = AtomicI32::new(1);

unsafe fn register_intro_options() {
    let _ = win::scoreboard_log("menu_hook_core", "Registering HOOKS > UI EXTENSIONS & Player Editor tab");

    extern "C" fn on_get(_ctx: *mut c_void) -> i32 { 1 }
    extern "C" fn bool_get(ctx: *mut c_void) -> i32 {
        unsafe { (*(ctx as *const AtomicI32)).load(Ordering::Relaxed) }
    }
    extern "C" fn bool_set(ctx: *mut c_void, val: i32) {
        unsafe { (*(ctx as *const AtomicI32)).store(val, Ordering::Relaxed) }
    }
    extern "C" fn wizard_setter(_ctx: *mut c_void, val: i32) {
        let _ = win::scoreboard_log("menu_docs", &format!("Stacked Wizard trigger set to {}", val != 0));
        unsafe { hooks::show_stacked_modal_wizard(); }
    }
    extern "C" fn yesno_setter(_ctx: *mut c_void, _val: i32) {
        unsafe {
            let res = hooks::show_native_modal_dialog_ex(
                0x88880420,
                0x00F0C118 as *const hooks::ModalButtonDef,
            );
            let _ = win::scoreboard_log("menu_docs", &format!("YES/NO modal returned button_id={}", res));
        }
    }
    extern "C" fn custom_3btn_setter(_ctx: *mut c_void, _val: i32) {
        static BTNS: [hooks::ModalButtonDef; 4] = [
            hooks::ModalButtonDef { label_hash: 0x88880406, button_id: 1 },
            hooks::ModalButtonDef { label_hash: 0x88880407, button_id: 2 },
            hooks::ModalButtonDef { label_hash: 0x88880404, button_id: 0 },
            hooks::ModalButtonDef { label_hash: 0, button_id: 0 },
        ];
        unsafe {
            let res = hooks::show_native_modal_dialog_ex(0x88880421, BTNS.as_ptr());
            match res {
                1 => { hooks::show_native_modal_dialog(0x88880411); }
                2 => { hooks::show_native_modal_dialog(0x88880412); }
                _ => {}
            }
        }
    }
    extern "C" fn info_status_setter(_ctx: *mut c_void, _val: i32) {
        unsafe { hooks::show_native_modal_dialog(0x88880202); }
    }
    extern "C" fn doc1_setter(_ctx: *mut c_void, _val: i32) {
        unsafe { hooks::show_native_modal_dialog(0x88880203); }
    }
    extern "C" fn doc2_setter(_ctx: *mut c_void, _val: i32) {
        unsafe { hooks::show_native_modal_dialog(0x88880204); }
    }
    extern "C" fn doc3_setter(_ctx: *mut c_void, _val: i32) {
        unsafe { hooks::show_native_modal_dialog(0x88880205); }
    }

    // -------------------------------------------------------------------------
    // EXAMPLES Sub-Category 1: ALL CONTROLS (0x88881001)
    // -------------------------------------------------------------------------
    const SCR_ALL: u32 = 0x88881001;
    reg_toggle(SCR_ALL, 0x88882001, "STACKED WIZARD LAUNCHER", false, on_get, wizard_setter, std::ptr::null_mut());
    reg_choice(SCR_ALL, 0x88882002, "UI ACCENT PALETTE", &["CYAN PULSE", "EMERALD", "AMBER GOLD", "CRIMSON", "MONO SLATE"], false, &EX_ACCENT_PALETTE);
    reg_choice(SCR_ALL, 0x88882003, "CORE ENGINE BUILD (LOCKED)", &["RUST ASI V1"], true, &EX_ENGINE_BUILD);
    reg_slider(SCR_ALL, 0x88882004, "HOOK INTEGRITY (LOCKED)", 0, 100, 1, true, &EX_CORE_LOCKED);
    reg_slider(SCR_ALL, 0x88882005, "MENU FADE ANIMATION SPEED", 0, 100, 1, false, &EX_FADE_SPEED);
    reg_slider(SCR_ALL, 0x88882006, "PANEL BACKGROUND OPACITY", 0, 100, 1, false, &EX_PANEL_OPACITY);
    reg_slider(SCR_ALL, 0x88882007, "OVERLAY FONT SCALE", 0, 100, 1, false, &EX_FONT_SCALE);
    reg_choice(SCR_ALL, 0x88882008, "FLYOUT TRANSITION STYLE", &["INSTANT", "SLIDE", "FADE", "SPRING"], false, &EX_TRANSITION);
    reg_toggle(SCR_ALL, 0x88882009, "DIAGNOSTIC FILE LOGGING", false, bool_get, bool_set, &EX_DIAG_LOG as *const AtomicI32 as *mut c_void);
    reg_toggle(SCR_ALL, 0x8888200A, "AUTO-DISCOVER ASI PLUGINS", false, bool_get, bool_set, &EX_AUTO_PLUGINS as *const AtomicI32 as *mut c_void);
    const SHOE_CHOICES: &[(&str, &str)] = &[
        ("AIR BARWIN", "NIKE  |  Black/White low-top signature silhouette shown in My Shoes."),
        ("KOBE VIII SYSTEM", "NIKE  |  Engineered mesh low-profile speed court shoe."),
        ("LEBRON XI", "NIKE  |  Hyperposite armor shell with full-length Lunarlon + Zoom."),
        ("KD VI", "NIKE  |  Low-cut precision tongue build with forefoot Zoom Air."),
        ("HYPERDUNK 2013", "NIKE  |  Dynamic Flywire lockdown with high-collar team support."),
        ("AIR FOAMPOSITE ONE", "NIKE  |  Molded Foamposite shell with translucent ice outsole."),
        ("AIR JORDAN XX8 SE", "JORDAN  |  Flight Plate Zoom responsiveness with camo mesh upper."),
        ("JORDAN MELO M10", "JORDAN  |  Premium nubuck heel counter with unlocked Flight Plate."),
        ("D ROSE 4", "ADIDAS  |  SprintFrame stability chassis with Crazyquick traction."),
    ];

    reg_picker(
        SCR_ALL,
        0x8888200B,
        "HUD LAYOUT PICKER (PRESS ENTER)",
        &[
            ("NONE / STOCK", "Disable custom HUD layout overrides and restore vanilla defaults."),
            ("NEON CYBERGRID", "High-contrast cyan grid panels with crisp edge highlights."),
            ("CARBON TELEMETRY", "Compact dark carbon cards with compact data readouts."),
            ("BROADCAST STUDIO", "Broadcast-inspired lower-third spacing and typography."),
            ("RETRO ARCADE", "High-saturation classic sports ticker arrangement."),
            ("MINIMAL STEALTH", "Low-opacity unobtrusive overlay widgets."),
        ],
        false,
        registry::PickerStyle::List,
        &EX_PK_HUD_LAYOUT,
    );
    reg_picker(
        SCR_ALL,
        0x8888200C,
        "MY SHOES PICKER",
        SHOE_CHOICES,
        false,
        registry::PickerStyle::RealShoe,
        &EX_PK_MY_SHOES,
    );
    reg_picker(
        SCR_ALL,
        0x8888200D,
        "SPLIT PANE MODULE PICKER",
        &[
            ("NONE", "Disable all custom UI hook extension modules."),
            ("DYNAMIC TENDENCY BOOST", "Apply runtime hook modulation during live menu updates and transitions."),
            ("TELEMETRY OVERLAY PROBE", "Stream active VCUI screen descriptors and control bounds to the logger."),
            ("SHADER LUT BRIDGE", "Forward custom color grading preset indices into post-process hooks."),
            ("CUSTOM ANIMATION CURVE", "Override default ease-out easing timing for modal and flyout transitions."),
            ("ASYNC ASSET WATCHER", "Monitor IFF archive reads for dynamic menu texture hot-swapping."),
        ],
        false,
        registry::PickerStyle::SplitPane,
        &EX_PK_COLOR_LUT,
    );

    // -------------------------------------------------------------------------
    // EXAMPLES Sub-Category 2: PROGRESS BARS & METERS (0x88881002)
    // Original engine / UI extension meters (zero stock slider reuse)
    // -------------------------------------------------------------------------
    const SCR_METERS: u32 = 0x88881002;
    reg_slider(SCR_METERS, 0x88882101, "CORE INTEGRITY LEVEL (LOCKED)", 0, 100, 1, true, &EX_CORE_LOCKED);
    reg_slider(SCR_METERS, 0x88882102, "MENU FADE ANIMATION SPEED", 0, 100, 1, false, &EX_FADE_SPEED);
    reg_slider(SCR_METERS, 0x88882103, "PANEL BACKGROUND OPACITY", 0, 100, 1, false, &EX_PANEL_OPACITY);
    reg_slider(SCR_METERS, 0x88882104, "OVERLAY FONT SCALE", 0, 100, 1, false, &EX_FONT_SCALE);
    reg_slider(SCR_METERS, 0x88882105, "BORDER GLOW INTENSITY", 0, 100, 1, false, &EX_GLOW_INTENSITY);
    reg_slider(SCR_METERS, 0x88882106, "ROW VERTICAL SPACING", 0, 100, 1, false, &EX_ROW_PADDING);
    reg_slider(SCR_METERS, 0x88882107, "SCROLLBAR DAMPING FACTOR", 0, 100, 1, false, &EX_SCROLL_DAMPING);
    reg_slider(SCR_METERS, 0x88882108, "TARGET FRAME PACING", 0, 100, 1, false, &EX_FRAME_PACING);
    reg_slider(SCR_METERS, 0x88882109, "RING BUFFER RETENTION", 0, 100, 1, false, &EX_LOG_RETENTION);
    reg_slider(SCR_METERS, 0x8888210A, "THUNK CACHE SATURATION", 0, 100, 1, false, &EX_THUNK_CACHE);
    reg_slider(SCR_METERS, 0x8888210B, "INPUT REPEAT SENSITIVITY", 0, 100, 1, false, &EX_INPUT_SENS);
    reg_slider(SCR_METERS, 0x8888210C, "MODAL BACKDROP DIMMING", 0, 100, 1, false, &EX_MODAL_DIM);

    // -------------------------------------------------------------------------
    // EXAMPLES Sub-Category 3: SELECTORS & TOGGLES (0x88881003)
    // Original left/right choice pickers & toggles
    // -------------------------------------------------------------------------
    const SCR_SELECTORS: u32 = 0x88881003;
    reg_choice(SCR_SELECTORS, 0x88882201, "UI ACCENT PALETTE", &["CYAN PULSE", "EMERALD", "AMBER GOLD", "CRIMSON", "MONO SLATE"], false, &EX_ACCENT_PALETTE);
    reg_choice(SCR_SELECTORS, 0x88882202, "CORE ENGINE BUILD (LOCKED)", &["RUST ASI V1"], true, &EX_ENGINE_BUILD);
    reg_choice(SCR_SELECTORS, 0x88882203, "FLYOUT TRANSITION STYLE", &["INSTANT", "SLIDE", "FADE", "SPRING"], false, &EX_TRANSITION);
    reg_choice(SCR_SELECTORS, 0x88882204, "INPUT REPEAT PROFILE", &["STANDARD", "SNAPPY", "TURBO"], false, &EX_REPEAT_PROFILE);
    reg_choice(SCR_SELECTORS, 0x88882205, "LABEL WEIGHT STYLE", &["REGULAR", "MEDIUM", "BOLD"], false, &EX_FONT_WEIGHT);
    reg_choice(SCR_SELECTORS, 0x88882206, "MODAL ANCHOR POSITION", &["CENTERED", "TOP-THIRD", "COMPACT"], false, &EX_MODAL_ANCHOR);
    reg_toggle(SCR_SELECTORS, 0x88882207, "DIAGNOSTIC FILE LOGGING", false, bool_get, bool_set, &EX_DIAG_LOG as *const AtomicI32 as *mut c_void);
    reg_toggle(SCR_SELECTORS, 0x88882208, "AUTO-DISCOVER ASI PLUGINS", false, bool_get, bool_set, &EX_AUTO_PLUGINS as *const AtomicI32 as *mut c_void);
    reg_toggle(SCR_SELECTORS, 0x88882209, "STRICT SCREEN ISOLATION", false, bool_get, bool_set, &EX_STRICT_ISOLATE as *const AtomicI32 as *mut c_void);
    reg_toggle(SCR_SELECTORS, 0x8888220A, "TELEMETRY OVERLAY BADGE", false, bool_get, bool_set, &EX_TELEMETRY_BADGE as *const AtomicI32 as *mut c_void);

    // -------------------------------------------------------------------------
    // EXAMPLES Sub-Category 5: OPTION PICKERS (0x88881005)
    // Clickable 2-line picker buttons (row_type = 5) opening native choice lists
    // -------------------------------------------------------------------------
    const SCR_PICKERS: u32 = 0x88881005;
    reg_picker(
        SCR_PICKERS,
        0x88882400,
        "MY SHOES PICKER",
        SHOE_CHOICES,
        false,
        registry::PickerStyle::RealShoe,
        &EX_PK_MY_SHOES,
    );
    reg_picker(
        SCR_PICKERS,
        0x88882401,
        "HUD LAYOUT PRESET",
        &[
            ("NONE / STOCK", "Disable custom HUD layout overrides and restore vanilla defaults."),
            ("NEON CYBERGRID", "High-contrast cyan grid panels with crisp edge highlights."),
            ("CARBON TELEMETRY", "Compact dark carbon cards with dense telemetry readouts."),
            ("BROADCAST STUDIO", "Television-style lower-third spacing and clean headers."),
            ("RETRO ARCADE", "High-saturation classic sports ticker arrangement."),
            ("MINIMAL STEALTH", "Low-opacity unobtrusive overlay widgets."),
            ("ESPORTS ARENA", "Centered wide-frame scoreboard & timer layout."),
        ],
        false,
        registry::PickerStyle::List,
        &EX_PK_HUD_LAYOUT,
    );
    reg_picker(
        SCR_PICKERS,
        0x88882402,
        "COLOR GRADING LUT",
        &[
            ("NEUTRAL STUDIO", "Balanced unclipped luminance and natural hardwood tones matching default broadcast cameras."),
            ("COOL ARENA TEAL", "Cool arena lighting bias with crisp key highlights and lowered midtone warmth."),
            ("WARM HARDWOOD", "Golden hardwood saturation and warm rim-light roll-off across court reflections."),
            ("CRISP MONOCHROME", "High-clarity low-saturation editorial palette ideal for clean screenshots."),
            ("VIVID HDR BOOST", "Punchy contrast curve engineered for high-brightness stadium displays."),
            ("NIGHT EXHIBITION", "Deep ambient shadows with accentuated arena spotlight rim contrast."),
            ("VINTAGE 90S TAPE", "Soft highlight compression and classic television broadcast phosphor balance."),
        ],
        false,
        registry::PickerStyle::SplitPane,
        &EX_PK_COLOR_LUT,
    );
    reg_picker(
        SCR_PICKERS,
        0x88882403,
        "DIAGNOSTIC PROFILE",
        &[
            ("SILENT (ERRORS ONLY)", "Write only fatal initialization or detour failures to menu_hook_core.log."),
            ("STANDARD INFO", "Log active detours, injected category counts, and loaded ASI extension modules."),
            ("VERBOSE UI TRACE", "Trace every VCUI screen transition, focus change, and custom callback dispatch."),
            ("BENCHMARK TIMING", "Record microsecond frame & trampoline thunk execution timings per tick."),
            ("MEMORY AUDIT", "Log RWX page allocations, thunk tables, and cloned native screen descriptors."),
        ],
        false,
        registry::PickerStyle::SplitPane,
        &EX_PK_DIAG_MODE,
    );
    reg_picker(
        SCR_PICKERS,
        0x88882404,
        "TRANSITION CURVE PICKER",
        &[
            ("LINEAR STEP", "Constant-velocity interpolation without easing."),
            ("CUBIC EASE OUT", "Fast responsive start with smooth deceleration settle."),
            ("QUINTIC SNAP", "Crisp mechanical UI snap ideal for rapid navigation."),
            ("BACK OVERSHOOT", "Subtle spring overshoot when entering nested panels."),
            ("INSTANT CUT", "Zero-frame transition with immediate element focus."),
        ],
        false,
        registry::PickerStyle::List,
        &EX_PK_CURVE,
    );
    reg_picker(
        SCR_PICKERS,
        0x88882405,
        "TYPOGRAPHY STYLE (LOCKED)",
        &[
            ("SANS CONDENSED", "Read-only picker option demonstrating locked clickable row styling."),
        ],
        true,
        registry::PickerStyle::List,
        &EX_PK_FONT_FAM,
    );

    // -------------------------------------------------------------------------
    // EXAMPLES Sub-Category 4: MODALS & WIZARDS (0x88881004)
    // -------------------------------------------------------------------------
    const SCR_MODALS: u32 = 0x88881004;
    reg_toggle(SCR_MODALS, 0x88882301, "STACKED WIZARD MODAL (MULTI-PAGE)", false, on_get, wizard_setter, std::ptr::null_mut());
    reg_toggle(SCR_MODALS, 0x88882302, "CONFIRMATION DIALOG (YES / NO)", false, on_get, yesno_setter, std::ptr::null_mut());
    reg_toggle(SCR_MODALS, 0x88882303, "CUSTOM 3-BUTTON MODAL (0x00579F80)", false, on_get, custom_3btn_setter, std::ptr::null_mut());
    reg_toggle(SCR_MODALS, 0x88882304, "HOOK STATUS INFO MODAL ([Spc] OK)", false, on_get, info_status_setter, std::ptr::null_mut());
    reg_toggle(SCR_MODALS, 0x88882305, "DOC 1: OVERVIEW & MENU TREE", false, on_get, doc1_setter, std::ptr::null_mut());
    reg_toggle(SCR_MODALS, 0x88882306, "DOC 2: ARCHITECTURE & ADDRESSES", false, on_get, doc2_setter, std::ptr::null_mut());
    static CUSTOM_TEXT_MAX_LEN: AtomicI32 = AtomicI32::new(64);
    extern "C" fn keyboard_setter(_ud: *mut c_void, _val: i32) {
        let max_len = CUSTOM_TEXT_MAX_LEN.load(Ordering::Relaxed).clamp(0, 9999) as usize;
        let mut buf = vec![0u16; max_len + 2];
        {
            if let Ok(reg) = registry::registry().lock() {
                if let Some(cur) = reg.labels.get(&0x88880FF9) {
                    let n = cur.len().min(max_len);
                    buf[..n].copy_from_slice(&cur[..n]);
                    buf[n] = 0;
                }
            }
        }
        unsafe {
            if hooks::show_native_keyboard_input(0x88880FFA, &mut buf, max_len as u32, false) {
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let mut v = buf[..len].to_vec();
                if v.is_empty() {
                    v = "EMPTY".encode_utf16().collect();
                }
                v.push(0);
                if let Ok(mut reg) = registry::registry().lock() {
                    reg.labels.insert(0x88880FF9, v);
                }
            }
        }
    }
    extern "C" fn keyboard_limit_setter(_ud: *mut c_void, _val: i32) {
        let cur_limit = CUSTOM_TEXT_MAX_LEN.load(Ordering::Relaxed).clamp(0, 9999);
        let mut buf = [0u16; 16];
        let cur_str = cur_limit.to_string();
        for (i, ch) in cur_str.encode_utf16().enumerate().take(15) {
            buf[i] = ch;
        }
        unsafe {
            if hooks::show_native_keyboard_input(0x88880FFC, &mut buf, 4, true) {
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let s = String::from_utf16_lossy(&buf[..len]);
                if let Ok(parsed) = s.trim().parse::<i32>() {
                    let clamped = parsed.clamp(0, 9999);
                    CUSTOM_TEXT_MAX_LEN.store(clamped, Ordering::Relaxed);
                    let mut v: Vec<u16> = clamped.to_string().encode_utf16().collect();
                    v.push(0);
                    if let Ok(mut reg) = registry::registry().lock() {
                        reg.labels.insert(0x88880FFB, v);
                    }
                }
            }
        }
    }
    reg_toggle(SCR_MODALS, 0x88882307, "DOC 3: PLUGIN SDK & FFI LIBRARY", false, on_get, doc3_setter, std::ptr::null_mut());
    {
        let label = "CUSTOM TEXT INPUT (ALL SYMBOLS)";
        for &(scr, opt_id) in &[(SCR_MODALS, 0x88882308u32), (SCR_ALL, 0x8888200Eu32), (0x88883000u32, 0x88883009u32)] {
            let mut reg = registry::registry().lock().unwrap();
            reg.labels.insert(opt_id, win::wide(std::ffi::OsStr::new(label)));
            let mut data = registry::CustomPickerData {
                screen_id: scr,
                option_id: opt_id,
                label: win::wide(std::ffi::OsStr::new(label)),
                choice_hashes: vec![0x88880FF9],
                choice_desc_hashes: vec![0],
                read_only: false,
                style: registry::PickerStyle::Action,
                user_data: std::ptr::null_mut(),
                getter: on_get,
                setter: keyboard_setter,
                native_instance: Box::new(native::NativeToggleOption {
                    vptr: native::VTABLE_TOGGLE,
                    on_change: 0,
                    getter: 0,
                    setter: 0,
                }),
                flyout_desc: 0,
            };
            hooks::prepare_native_picker_format(&mut data);
            reg.pickers.push(data);
        }
        let lim_label = "TEXT INPUT MAX LENGTH (NUMBERS ONLY)";
        for &(scr, opt_id) in &[(SCR_MODALS, 0x88882309u32), (SCR_ALL, 0x8888200Fu32), (0x88883000u32, 0x8888300Au32)] {
            let mut reg = registry::registry().lock().unwrap();
            reg.labels.insert(opt_id, win::wide(std::ffi::OsStr::new(lim_label)));
            let mut data = registry::CustomPickerData {
                screen_id: scr,
                option_id: opt_id,
                label: win::wide(std::ffi::OsStr::new(lim_label)),
                choice_hashes: vec![0x88880FFB],
                choice_desc_hashes: vec![0],
                read_only: false,
                style: registry::PickerStyle::Action,
                user_data: std::ptr::null_mut(),
                getter: on_get,
                setter: keyboard_limit_setter,
                native_instance: Box::new(native::NativeToggleOption {
                    vptr: native::VTABLE_TOGGLE,
                    on_change: 0,
                    getter: 0,
                    setter: 0,
                }),
                flyout_desc: 0,
            };
            hooks::prepare_native_picker_format(&mut data);
            reg.pickers.push(data);
        }
    }

    // -------------------------------------------------------------------------
    // UI EXTENSIONS -> CONFIG (0x88881006) - Persisted to menu_hook_core.ini
    // -------------------------------------------------------------------------
    const SCR_CONFIG: u32 = 0x88881006;
    {
        let mut reg = registry::registry().lock().unwrap();
        reg.labels.insert(
            0x88882502,
            win::wide(std::ffi::OsStr::new(
                "Save configuration changes and apply immediately?",
            )),
        );
        reg.labels.insert(0x88882503, win::wide(std::ffi::OsStr::new("YES")));
        reg.labels.insert(0x88882504, win::wide(std::ffi::OsStr::new("NO")));
    }
    extern "C" fn pe_ext_get(_ud: *mut c_void) -> i32 {
        if config::pe_hook_extensions_pending() { 1 } else { 0 }
    }
    extern "C" fn pe_ext_set(_ud: *mut c_void, val: i32) {
        config::set_pe_hook_extensions_pending(val != 0);
    }
    reg_toggle(
        SCR_CONFIG,
        0x88882501,
        "PLAYER EDITOR HOOK EXTENSIONS",
        false,
        pe_ext_get,
        pe_ext_set,
        std::ptr::null_mut(),
    );

    // -------------------------------------------------------------------------
    // PLAYER EDITOR CUSTOM SUB-CATEGORY: "HOOK EXTENSIONS" (0x88883000)
    // Appears right inside Player Editor (< VITALS ... HOT ZONES >)
    // -------------------------------------------------------------------------
    const SCR_PLAYER_EDITOR: u32 = 0x88883000;
    reg_choice(SCR_PLAYER_EDITOR, 0x88883001, "PLAYER HOOK PROFILE", &["DEFAULT", "STUDIO", "BENCHMARK", "CUSTOM"], false, &PE_PROFILE_PRESET);
    reg_choice(SCR_PLAYER_EDITOR, 0x88883002, "EDITOR EXTENSION STATE (LOCKED)", &["ACTIVE"], true, &PE_HOOK_STATUS);
    reg_slider(SCR_PLAYER_EDITOR, 0x88883003, "CUSTOM EXTENSION METER", 0, 100, 1, false, &PE_SYNC_STRENGTH);
    reg_slider(SCR_PLAYER_EDITOR, 0x88883004, "HOOK HEALTH METER (LOCKED)", 0, 100, 1, true, &PE_LOCKED_HEALTH);
    reg_toggle(SCR_PLAYER_EDITOR, 0x88883005, "PER-PLAYER OVERRIDE FLAG", false, bool_get, bool_set, &PE_OVERRIDE_FLAG as *const AtomicI32 as *mut c_void);
    reg_toggle(SCR_PLAYER_EDITOR, 0x88883006, "LAUNCH PLAYER EDITOR MODAL", false, on_get, wizard_setter, std::ptr::null_mut());
    reg_picker(
        SCR_PLAYER_EDITOR,
        0x88883007,
        "MY SHOES PICKER",
        SHOE_CHOICES,
        false,
        registry::PickerStyle::RealShoe,
        &PE_PK_MY_SHOES,
    );
    reg_picker(
        SCR_PLAYER_EDITOR,
        0x88883008,
        "SIGNATURE HOOK MODULE",
        &[
            ("NONE", "No custom Player Editor hook module attached to this slot."),
            ("DYNAMIC TENDENCY BOOST", "Apply runtime hook modulation during simulated possessions and live substitution checks."),
            ("PER-QUARTER CALIBRATION", "Scale custom extension sliders automatically at the start of every quarter break."),
            ("CLUTCH TRIGGER OVERRIDE", "Activate custom telemetry highlights and focus cues during the final 2 minutes."),
            ("SHOT ARC TELEMETRY", "Capture release angle, entry arc, and rim contact timing into menu_hook_core.log."),
            ("FATIGUE DECAY CURVE", "Adjust turbo stamina depletion and recovery scaling across consecutive quarters."),
            ("SPACING HEATMAP OVERLAY", "Compute offensive floor spacing zones dynamically from active player coordinates."),
            ("DEFENSIVE ROTATION PING", "Emit silent event markers when help-defense weakside rotations trigger."),
            ("TRANSITION PACE ENGINE", "Evaluate fastbreak lane acceleration multipliers during live outlet passes."),
        ],
        false,
        registry::PickerStyle::SplitPane,
        &PE_PK_STYLE,
    );

    // -------------------------------------------------------------------------
    // Register localization strings, bottom help bar descriptions, and modals
    // -------------------------------------------------------------------------
    {
        let mut reg = registry::registry().lock().unwrap();
        let mut insert_str = |id: u32, text: &str| {
            let w = win::wide(std::ffi::OsStr::new(text));
            reg.labels.insert(id, w);
        };

        insert_str(0x88880FF0, "OFF");
        insert_str(0x88880FF1, "ON");
        insert_str(0x88880FF2, "|YELLOW|SELECTED|RESTORE_COLOR|");
        insert_str(0x88880FF3, " ");
        insert_str(0x88880FF8, "AIR BARWIN");
        insert_str(0x88880FF9, "NBA 2K14! @#$");
        insert_str(0x88880FFA, "Enter Custom Text (All Symbols)");
        insert_str(0x88880FFB, "64");
        insert_str(0x88880FFC, "Enter Max Characters (0-9999, Numbers Only)");
        insert_str(0x88892308, "OPEN THE NATIVE ON-SCREEN KEYBOARD WITH ALL LETTERS, NUMBERS & SYMBOLS ENABLED.");
        insert_str(0x8889200E, "OPEN THE NATIVE ON-SCREEN KEYBOARD WITH ALL LETTERS, NUMBERS & SYMBOLS ENABLED.");
        insert_str(0x88892309, "SET MAXIMUM CHARACTER LIMIT (0-9999) FOR CUSTOM TEXT INPUT USING A NUMBERS-ONLY KEYBOARD.");
        insert_str(0x8889200F, "SET MAXIMUM CHARACTER LIMIT (0-9999) FOR CUSTOM TEXT INPUT USING A NUMBERS-ONLY KEYBOARD.");

        // Flyout & Screen Hierarchy Labels + Bottom Help Descriptions
        insert_str(0x88880010, "HOOKS");
        insert_str(0x88880110, "INSTALLED RUST & NATIVE ASI HOOKS FOR NBA 2K14.");
        insert_str(0x88880020, "UI EXTENSIONS");
        insert_str(0x88880120, "ANTIGRAVITY NATIVE MENU HOOK CORE: ABOUT, CONTROL EXAMPLES, AND DOCUMENTATION.");
        insert_str(0x88880021, "ABOUT");
        insert_str(0x88880121, "OPEN AN OVERVIEW MODAL DESCRIBING THE ANTIGRAVITY NATIVE UI HOOK CORE.");
        insert_str(0x88880030, "EXAMPLES");
        insert_str(0x88880130, "INTERACTIVE SUB-CATEGORIES SHOWCASING METERS, LEFT/RIGHT SELECTORS, TOGGLES & STACKED MODALS.");
        insert_str(0x88880006, "DOCUMENTATION");
        insert_str(0x88880007, "CONFIG");
        insert_str(0x88880107, "Configure UI Extensions and save settings to menu_hook_core.ini.");
        insert_str(0x88880106, "ISOLATED 2-COLUMN REFERENCE COVERING MENU HOOKS, NATIVE CONTROLS, AND THE PLUGIN SDK.");
        insert_str(0x88883000, "HOOK EXTENSIONS");

        // EXAMPLES Sub-Category Flyout Labels & Screen Titles
        insert_str(0x88881001, "ALL CONTROLS");
        insert_str(0x88881101, "COMBINED SHOWCASE OF LEFT/RIGHT SELECTORS, PROGRESS-BAR METERS, TOGGLES, READ-ONLY ROWS & MODALS.");
        insert_str(0x88881002, "PROGRESS BARS & METERS");
        insert_str(0x88881102, "12 CUSTOM 0-100 ENGINE METERS (VTABLE_SLIDER 0x00F0D49C) INCLUDING READ-ONLY STATUS BARS.");
        insert_str(0x88881003, "SELECTORS & TOGGLES");
        insert_str(0x88881103, "10 CUSTOM LEFT/RIGHT CHOICE PICKERS, ON/OFF TOGGLES & READ-ONLY LABELS (VTABLE_TOGGLE 0x00F0D454).");
        insert_str(0x88881005, "OPTION PICKERS");
        insert_str(0x88881105, "2-LINE CLICKABLE PICKER BUTTONS (ROW_TYPE 5) OPENING SCROLLABLE LIST PICKERS WITH DESCRIPTIONS.");
        insert_str(0x88881004, "MODALS & WIZARDS");
        insert_str(0x88881104, "INTERACTIVE TRIGGERS FOR STACKED WIZARDS, YES/NO PROMPTS, CUSTOM MULTI-BUTTON MODALS & DOC POPUPS.");

        insert_str(0x8889200B, "PRESS ENTER OR CLICK TO OPEN THE FULL-SCREEN OPTION PICKER LIST FOR HUD LAYOUTS.");
        insert_str(0x8889200C, "PRESS ENTER OR CLICK TO OPEN MY SHOES AND PICK A REAL SHOE MODEL.");
        insert_str(0x8889200D, "PRESS ENTER OR CLICK TO OPEN THE CUSTOM 2-PANE SPLIT OPTION PICKER.");
        insert_str(0x88892400, "PRESS ENTER OR CLICK TO PICK A SHOE (E.G. AIR BARWIN) AND DISPLAY THE EQUIPPED SHOE NAME.");
        insert_str(0x88892401, "PRESS ENTER OR CLICK TO CHOOSE FROM 7 HUD LAYOUT PRESETS WITH LIVE DESCRIPTIONS.");
        insert_str(0x88892402, "PRESS ENTER OR CLICK TO PICK A COLOR GRADING PROFILE FROM THE OPTION LIST.");
        insert_str(0x88892403, "PRESS ENTER OR CLICK TO PICK A RUNTIME LOGGING VERBOSITY PROFILE.");
        insert_str(0x88892404, "PRESS ENTER OR CLICK TO SELECT AN EASING CURVE FOR MENU TRANSITIONS.");
        insert_str(0x88892405, "READ-ONLY PICKER ROW (FLAGS |= 2) DEMONSTRATING NON-INTERACTIVE SELECTION CARDS.");

        // Bottom help descriptions (option_id ^ 0x0001_0000 -> 0x8889xxxx)
        insert_str(0x88892001, "TOGGLE LEFT OR RIGHT TO LAUNCH THE MULTI-PAGE STACKED MODAL WIZARD.");
        insert_str(0x88892002, "CYCLE CUSTOM UI ACCENT COLOR PRESETS USING LEFT OR RIGHT.");
        insert_str(0x88892003, "READ-ONLY LOCKED SELECTOR DEMONSTRATING DISABLED ROW STYLING (FLAGS |= 2).");
        insert_str(0x88892004, "READ-ONLY LOCKED 0-100 METER BAR DEMONSTRATING NON-EDITABLE PROGRESS DISPLAY.");
        insert_str(0x88892005, "ADJUST MENU FADE TRANSITION SPEED PERCENTAGE (LEFT = DECREASE, RIGHT = INCREASE).");
        insert_str(0x88892006, "ADJUST NATIVE FLYOUT PANEL BACKGROUND OPACITY PERCENTAGE (0 TO 100).");
        insert_str(0x88892007, "ADJUST CUSTOM OVERLAY TEXT RENDERING SCALE PERCENTAGE (0 TO 100).");
        insert_str(0x88892008, "SELECT ANIMATION CURVE USED WHEN OPENING SUB-FLYOUT PANELS.");
        insert_str(0x88892009, "ENABLE OR DISABLE REAL-TIME DIAGNOSTIC OUTPUT TO MENU_HOOK_CORE.LOG.");
        insert_str(0x8889200A, "ALLOW EXTERNAL RUST OR C++ ASI PLUGINS TO REGISTER MENUS VIA FFI EXPORTS.");

        insert_str(0x88892101, "READ-ONLY PROGRESS BAR LOCKED AT 100% USING VISIBILITY CALLBACK FLAGS |= 2.");
        insert_str(0x88892102, "CONTROL MENU FADE ANIMATION TIMING (0 = INSTANT, 100 = SMOOTHEST).");
        insert_str(0x88892103, "CONTROL PANEL BACKGROUND ALPHA OPACITY (0 TO 100%).");
        insert_str(0x88892104, "SCALE CUSTOM LOCALIZED OVERLAY STRING DIMENSIONS (0 TO 100%).");
        insert_str(0x88892105, "SET FOCUS BORDER HIGHLIGHT GLOW INTENSITY ON ACTIVE ROWS.");
        insert_str(0x88892106, "ADJUST VERTICAL SPACING RATIO BETWEEN CUSTOM SETTINGS ROWS.");
        insert_str(0x88892107, "CONTROL LIST SCROLLBAR INERTIA DAMPING PERCENTAGE.");
        insert_str(0x88892108, "CONFIGURE HOOK TICK THREAD FRAME PACING TARGET.");
        insert_str(0x88892109, "CONFIGURE SHARED LOG RING BUFFER RETENTION THRESHOLD.");
        insert_str(0x8889210A, "DISPLAY CURRENT RWX TRAMPOLINE THUNK PAGE UTILIZATION PERCENTAGE.");
        insert_str(0x8889210B, "SET LEFT/RIGHT HOLD-TO-REPEAT SENSITIVITY FOR CUSTOM METERS.");
        insert_str(0x8889210C, "CONTROL BACKGROUND DIMMING STRENGTH BEHIND MODAL DIALOGS.");

        insert_str(0x88892201, "CYCLE CUSTOM UI ACCENT COLOR PRESETS WITH LEFT AND RIGHT ARROWS.");
        insert_str(0x88892202, "READ-ONLY TEXT VALUE SHOWING ACTIVE RUST ASI BUILD TARGET.");
        insert_str(0x88892203, "CHOOSE SUBMENU TRANSITION ANIMATION PRESET.");
        insert_str(0x88892204, "CHOOSE CONTROLLER / KEYBOARD NAVIGATION REPEAT CADENCE.");
        insert_str(0x88892205, "SELECT CUSTOM LOCALIZATION LABEL TYPOGRAPHY WEIGHT.");
        insert_str(0x88892206, "SELECT VERTICAL ANCHOR ALIGNMENT FOR NATIVE DIALOGMANAGER POPUPS.");
        insert_str(0x88892207, "TOGGLE RUNTIME DIAGNOSTIC LOGGING TO MENU_HOOK_CORE.LOG.");
        insert_str(0x88892208, "TOGGLE AUTOMATIC EXTERNAL ASI HOOK DISCOVERY AT STARTUP.");
        insert_str(0x88892209, "ISOLATE HOOK SCREENS SO STOCK MENUS NEVER RECEIVE CUSTOM ROWS.");
        insert_str(0x8889220A, "TOGGLE LIVE TELEMETRY STATUS BADGE VISIBILITY.");

        insert_str(0x88892301, "LAUNCH INTERACTIVE 3-PAGE STACKED MODAL WITH NEXT, BACK, SUB-MENU & CLOSE.");
        insert_str(0x88892302, "LAUNCH NATIVE YES / NO CONFIRMATION PROMPT USING STOCK TABLE 0x00F0C118.");
        insert_str(0x88892303, "LAUNCH CUSTOM 3-BUTTON MODAL THAT CHAINS SUB-MODALS BY BUTTON ID.");
        insert_str(0x88892304, "OPEN RUNTIME STATUS SUMMARY DIALOG ([Spc] OK).");
        insert_str(0x88892305, "OPEN OVERVIEW MODAL FOR OPTIONS > HOOKS > UI EXTENSIONS.");
        insert_str(0x88892306, "OPEN ARCHITECTURE MODAL LISTING LIVE MEMORY HOOK ADDRESSES.");
        insert_str(0x88892307, "OPEN PLUGIN SDK MODAL COVERING RUST / C++ FFI EXPORTS.");

        // Player Editor Custom Sub-Category descriptions
        insert_str(0x88893001, "CYCLE CUSTOM PLAYER EDITOR HOOK PRESETS REGISTERED INSIDE THIS TAB.");
        insert_str(0x88893002, "READ-ONLY STATUS SHOWING PLAYER EDITOR HOOK TAB (0x010A96C0) IS ACTIVE.");
        insert_str(0x88893003, "INTERACTIVE 0-100 PROGRESS BAR INJECTED DIRECTLY INTO PLAYER EDITOR.");
        insert_str(0x88893004, "READ-ONLY PROGRESS BAR LOCKED AT 88% INSIDE PLAYER EDITOR.");
        insert_str(0x88893005, "TOGGLE PER-PLAYER CUSTOM EXTENSION OVERRIDE FLAG (ON / OFF).");
        insert_str(0x88893006, "OPEN THE STACKED NATIVE MODAL WIZARD DIRECTLY FROM PLAYER EDITOR.");
        insert_str(0x88893007, "PRESS ENTER OR CLICK TO PICK A SHOE (AIR BARWIN, ETC.) AND DISPLAY ITS NAME HERE.");
        insert_str(0x88893008, "PRESS ENTER OR CLICK TO PICK A CUSTOM SIGNATURE HOOK MODULE FOR THIS PLAYER.");

        // ABOUT Modal, Changelog Modal & Hook Status Modal
        insert_str(
            0x88880200,
            "UI EXTENSIONS\n\nCore menu framework that lets NBA 2K14 mods add native in-game menus, settings, and dialogs seamlessly.\n\nVersion 1.2.0",
        );
        insert_str(
            0x88880201,
            "UI EXTENSIONS - CHANGELOG (v1.2.0)\n\n- Runtime Gooey menu injection API (add_gooey_menu_item / 0x00B36C80 lookup detour & 0x00B36B50 return)\n- Full XInput (Start/A/B) & DirectInput (joyGetPosEx) controller support on custom & hook config screens\n- Bypassed Main Menu flyout when pressing 1/Num1/Esc from Gooey-launched & pre-game config screens",
        );
        insert_str(
            0x88880202,
            "HOOK STATUS: ACTIVE & OPERATIONAL\nLoaded via dinput8.dll ASI loader into nba2k14.exe.\nDetours: 0x0065FEC0 (Localization), 0x00571B90 (Settings Rows), 0x00FB06D0 (OPTIONS Flyout), 0x004FB640 (Player Editor Category), and 0x00F6A5E0 (DOCUMENTATION).",
        );
        insert_str(
            0x88880203,
            "DOC 1: OVERVIEW & MENU HIERARCHY\nMenu tree: OPTIONS > HOOKS > UI EXTENSIONS > {ABOUT, EXAMPLES, DOCUMENTATION}.\nAlso injects a custom HOOK EXTENSIONS sub-category inside the Player Editor (< >).",
        );
        insert_str(
            0x88880204,
            "DOC 2: ARCHITECTURE & ADDRESSES\n- 0x00FB06D0: OPTIONS flyout & nested type=4 sub-flyouts\n- 0x010A96C0 / 0x004FB640: Player Editor sub-category table\n- 0x00571B90: Native Settings Row builder\n- 0x0065FEC0 / 0x00DC09D0: UTF-16 Localization & dynamic format resolver\n- 0x00579F80: Multi-Button & Stacked Modal DialogManager (0x010D3080)",
        );
        insert_str(
            0x88880205,
            "DOC 3: PLUGIN SDK & FFI LIBRARY\nOther Rust or C/C++ ASI hooks link against menu_hook_core.asi (or nba-menu-hook-sdk) and call nba2k14_menu_register_toggle, _slider, _choice, and _show_modal.",
        );

        // Stacked modal wizard button labels & bodies
        insert_str(0x88880401, "NEXT >>");
        insert_str(0x88880402, "<< BACK");
        insert_str(0x88880403, "SUB-MENU (SDK)");
        insert_str(0x88880404, "CLOSE");
        insert_str(0x88880405, "RESTART (PAGE 1)");
        insert_str(0x88880406, "CONTROLS & METERS");
        insert_str(0x88880407, "MODAL API");
        insert_str(0x88880408, "Changelog");
        insert_str(0x88880409, "Done");
        insert_str(
            0x88880410,
            "SDK SUB-MENU\nChoose a sub-topic below to test nested stacked modals with Back / Close navigation.",
        );
        insert_str(
            0x88880411,
            "TOGGLES, METERS & SELECTORS\n- VTABLE_SLIDER (0x00F0D49C, row_type=0): 0-100 progress bars (+0x08 Right, +0x0C Left)\n- VTABLE_TOGGLE (0x00F0D454, row_type=1): Left/Right choice selectors & ON/OFF toggles via 0x00DC09D0",
        );
        insert_str(
            0x88880412,
            "MODAL API (0x00579F80)\nPass any null-terminated array of (label_hash, button_id) pairs to DialogManager 0x010D3080 to build multi-button stacked wizard modals natively.",
        );
        insert_str(
            0x88880420,
            "CONFIRMATION MODAL DEMO\nThis prompt uses NBA 2K14's built-in YES / NO button table (0x00F0C118) via DialogManager::ShowModalDialog (0x00579F80).\nChoose YES or NO below.",
        );
        insert_str(
            0x88880421,
            "CUSTOM MULTI-BUTTON MODAL\nEach button dispatches a distinct integer button_id back to Rust so you can chain sub-modals or run actions natively.",
        );

        // Isolated 3-Page 2-Column DOCUMENTATION (updated to latest!)
        insert_str(0x88880301, "OPTIONS > HOOKS > UI EXTENSIONS");
        insert_str(0x88880311, "Nested flyout (ABOUT, EXAMPLES, CONFIG, DOCUMENTATION); loaded from scripts/<hook_name>/");
        insert_str(0x88880302, "Player Editor Category (0x010A96C0)");
        insert_str(0x88880312, "Live-toggled HOOK EXTENSIONS tab in Player Editor with picker category + row restore");
        insert_str(0x88880303, "EXAMPLES Sub-Categories");
        insert_str(0x88880313, "5 screens: ALL CONTROLS, METERS, SELECTORS & TOGGLES, OPTION PICKERS, MODALS");
        insert_str(0x88880304, "Localization (0x0065FEC0 / 0x00DC09D0)");
        insert_str(0x88880314, "Resolves UTF-16 labels, bottom help descriptions & 16-byte FmtDesc choices");
        insert_str(0x88880305, "Settings Rows (0x00571B90)");
        insert_str(0x88880315, "Builds isolated 32-byte SettingsRowEntry tables per screen without leaks");
        insert_str(0x88880306, "Screen Isolation (0x00F6A5E0)");
        insert_str(0x88880316, "Separate 2-column DOCUMENTATION pages; ADVANCED CONTROLS auto-restores stock");

        insert_str(0x88880300, "NATIVE UI CONTROLS");
        insert_str(0x88880341, "Progress Bar Meter");
        insert_str(0x88880351, "row_type=0, VTABLE_SLIDER 0x00F0D49C: +0x08 Right, +0x0C Left, f32 x87 ST0 getters");
        insert_str(0x88880342, "Left / Right Selector");
        insert_str(0x88880352, "row_type=1, VTABLE_TOGGLE 0x00F0D454 + 0x00DC09D0: cycles choices via RWX thunk");
        insert_str(0x88880343, "Boolean Toggle (ON / OFF)");
        insert_str(0x88880353, "row_type=1, VTABLE_TOGGLE: OnRight (+0x08), OnLeft (+0x0C) & formatter (+0x04)");
        insert_str(0x88880344, "Read-Only / Disabled Row");
        insert_str(0x88880354, "vis_cb sets flags |= 2 (row+0x1C) to lock & grey out bars or labels");
        insert_str(0x88880345, "Nested Flyout Submenu");
        insert_str(0x88880355, "type=4 node cloned from 0x00FB11E8 supports unlimited submenu depth");
        insert_str(0x88880346, "Option Picker (row_type=5)");
        insert_str(0x88880356, "2-line clickable button pushing scrollable flyout picker via 0x0057F8F0");

        insert_str(0x88880340, "PLUGIN SDK & MODALS");
        insert_str(0x88880321, "Register Toggle");
        insert_str(0x88880331, "nba2k14_menu_register_toggle(screen, id, get, set, data)");
        insert_str(0x88880322, "Register Meter / Slider");
        insert_str(0x88880332, "nba2k14_menu_register_slider(screen, id, min, max, step, get, set)");
        insert_str(0x88880323, "Register Selector (Choice)");
        insert_str(0x88880333, "nba2k14_menu_register_choice(screen, id, labels, count, get, set)");
        insert_str(0x88880324, "Stacked & Image Modals");
        insert_str(0x88880334, "0x00579F80 DialogManager + nba2k14_menu_show_image_modal (PNG/JPG)");
        insert_str(0x88880325, "Runtime VCUI Injection");
        insert_str(0x88880335, "0x9BB3A52E scene + 0x0055DFA0 FindWidget + tex+0x94 D3D9 swap (no .iff)");
        insert_str(0x88880326, "Live FFI Exports (SDK v2)");
        insert_str(0x88880336, "Rust & C/C++ DLLs share menu_hook_core.asi registry & VCUI helpers");
    }
}

win::declare_slam_mod!("menu_hook_core", "1.2.0", "Jiebeh");

fn init_menu_hook_core(module: win::Handle) {
    win::slam::log_msg("Initializing UI Extensions (menu_hook_core) v1.2.0");
    unsafe {
        start(module);
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(module: win::Handle, reason: u32, _: win::Handle) -> i32 {
    if reason == 1 {
        SELF.store(module as usize, Ordering::Release);
        win::slam::on_dll_attach(module, init_menu_hook_core);
    }
    1
}
