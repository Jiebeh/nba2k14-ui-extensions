use crate::native::*;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::sync::OnceLock;

/// Centralized non-overlapping 32-bit ID namespaces owned by `menu_hook_core.asi` (ABI v4).
pub const NS_LOCAL_MASK: u32 = 0x0FFF_FFFF;
pub const NS_CORE_INTERNAL: u32 = 0x8888_0000;
pub const NS_CUSTOM_SCREENS: u32 = 0x9000_0000;
pub const NS_CUSTOM_OPTIONS: u32 = 0xA000_0000;
pub const NS_CHOICE_LABELS: u32 = 0xB000_0000;
pub const NS_EPHEMERAL_MODALS: u32 = 0xC000_0000;
pub const NS_HOOK_MENUS: u32 = 0xD000_0000;

static NEXT_SCREEN_ID: AtomicU32 = AtomicU32::new(NS_CUSTOM_SCREENS | 1);
static NEXT_OPTION_ID: AtomicU32 = AtomicU32::new(NS_CUSTOM_OPTIONS | 1);
static NEXT_CHOICE_HASH: AtomicU32 = AtomicU32::new(NS_CHOICE_LABELS | 1);
static NEXT_MODAL_HASH: AtomicU32 = AtomicU32::new(NS_EPHEMERAL_MODALS | 1);

pub fn alloc_option_id() -> u32 {
    let id = NEXT_OPTION_ID.fetch_add(1, Ordering::Relaxed);
    NS_CUSTOM_OPTIONS | (id & NS_LOCAL_MASK)
}

pub fn alloc_choice_hash() -> u32 {
    let id = NEXT_CHOICE_HASH.fetch_add(1, Ordering::Relaxed);
    NS_CHOICE_LABELS | (id & NS_LOCAL_MASK)
}

pub fn alloc_modal_hash() -> u32 {
    let id = NEXT_MODAL_HASH.fetch_add(1, Ordering::Relaxed);
    NS_EPHEMERAL_MODALS | (id & NS_LOCAL_MASK)
}

pub fn alloc_screen_id(plugin_name: &str, screen_name: &str) -> u32 {
    let key = format!("{}::{}", plugin_name.trim(), screen_name.trim());
    let mut reg = registry().lock().unwrap();
    if let Some(&existing) = reg.screen_ids.get(&key) {
        return existing;
    }
    loop {
        let cand = NS_CUSTOM_SCREENS | (NEXT_SCREEN_ID.fetch_add(1, Ordering::Relaxed) & NS_LOCAL_MASK);
        if !reg.allocated_screens.contains(&cand) {
            reg.allocated_screens.insert(cand);
            reg.screen_ids.insert(key, cand);
            return cand;
        }
    }
}

pub struct SliderBounds {
    pub min: i32,
    pub max: i32,
    pub step: i32,
}

pub struct CustomToggleData {
    pub screen_id: u32,
    pub option_id: u32,
    pub label: Vec<u16>,
    pub read_only: bool,
    pub user_data: *mut c_void,
    pub getter: extern "C" fn(*mut c_void) -> i32,
    pub setter: extern "C" fn(*mut c_void, i32),
    pub native_instance: Box<NativeToggleOption>,
}

unsafe impl Send for CustomToggleData {}
unsafe impl Sync for CustomToggleData {}

pub struct CustomSliderData {
    pub screen_id: u32,
    pub option_id: u32,
    pub label: Vec<u16>,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub read_only: bool,
    pub user_data: *mut c_void,
    pub getter: extern "C" fn(*mut c_void) -> i32,
    pub setter: extern "C" fn(*mut c_void, i32),
    pub native_instance: Box<NativeSliderOption>,
}

unsafe impl Send for CustomSliderData {}
unsafe impl Sync for CustomSliderData {}

pub struct CustomChoiceData {
    pub screen_id: u32,
    pub option_id: u32,
    pub label: Vec<u16>,
    pub choices: Vec<Vec<u16>>,
    pub choice_hashes: Vec<u32>,
    pub read_only: bool,
    pub user_data: *mut c_void,
    pub getter: extern "C" fn(*mut c_void) -> i32,
    pub setter: extern "C" fn(*mut c_void, i32),
    pub native_instance: Box<NativeToggleOption>,
}

unsafe impl Send for CustomChoiceData {}
unsafe impl Sync for CustomChoiceData {}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickerStyle {
    List,
    SplitPane,
    RealShoe,
    Action,
}

pub struct CustomPickerData {
    pub screen_id: u32,
    pub option_id: u32,
    pub label: Vec<u16>,
    pub choice_hashes: Vec<u32>,
    pub choice_desc_hashes: Vec<u32>,
    pub read_only: bool,
    pub style: PickerStyle,
    pub user_data: *mut c_void,
    pub getter: extern "C" fn(*mut c_void) -> i32,
    pub setter: extern "C" fn(*mut c_void, i32),
    pub native_instance: Box<NativeToggleOption>,
    pub flyout_desc: usize,
}

unsafe impl Send for CustomPickerData {}
unsafe impl Sync for CustomPickerData {}

pub struct CustomHeaderData {
    pub screen_id: u32,
    pub option_id: u32,
    pub label: Vec<u16>,
    pub native_instance: Box<NativeBaseOption>,
}

unsafe impl Send for CustomHeaderData {}
unsafe impl Sync for CustomHeaderData {}

pub struct ScreenOpenCallback {
    pub screen_id: u32,
    pub user_data: *mut c_void,
    pub callback: extern "C" fn(*mut c_void),
}

unsafe impl Send for ScreenOpenCallback {}
unsafe impl Sync for ScreenOpenCallback {}

pub struct MenuRegistry {
    pub toggles: Vec<CustomToggleData>,
    pub sliders: Vec<CustomSliderData>,
    pub choices: Vec<CustomChoiceData>,
    pub pickers: Vec<CustomPickerData>,
    pub headers: Vec<CustomHeaderData>,
    pub screen_open_callbacks: Vec<ScreenOpenCallback>,
    pub labels: HashMap<u32, Vec<u16>>,
    pub visibility: HashMap<u32, bool>,
    pub slider_overrides: HashMap<u32, SliderBounds>,
    pub screen_ids: HashMap<String, u32>,
    pub allocated_screens: HashSet<u32>,
}

impl MenuRegistry {
    pub fn is_option_id_taken(&self, option_id: u32) -> bool {
        self.toggles.iter().any(|t| t.option_id == option_id)
            || self.sliders.iter().any(|s| s.option_id == option_id)
            || self.choices.iter().any(|c| c.option_id == option_id)
            || self.pickers.iter().any(|p| p.option_id == option_id)
            || self.headers.iter().any(|h| h.option_id == option_id)
    }
}

static REGISTRY: OnceLock<Mutex<MenuRegistry>> = OnceLock::new();

pub fn registry() -> &'static Mutex<MenuRegistry> {
    REGISTRY.get_or_init(|| {
        Mutex::new(MenuRegistry {
            toggles: Vec::new(),
            sliders: Vec::new(),
            choices: Vec::new(),
            pickers: Vec::new(),
            headers: Vec::new(),
            screen_open_callbacks: Vec::new(),
            labels: HashMap::new(),
            visibility: HashMap::new(),
            slider_overrides: HashMap::new(),
            screen_ids: HashMap::new(),
            allocated_screens: HashSet::new(),
        })
    })
}
