use nba_win32_ffi as win;
use std::ffi::c_void;

pub const VTABLE_TOGGLE: usize = 0x00F0D454;
pub const VTABLE_SLIDER: usize = 0x00F0D49C;
pub const VTABLE_SELECT: usize = 0x00F0D4E4;
pub const VTABLE_STRING: usize = 0x00F0D52C;
pub const VTABLE_BASE_OPTION: usize = 0x00F0D40C;

pub const VTABLE_LOCALIZE_HANDLER: usize = 0x00EDB338;
pub const GLOBAL_OPTION_TABLE_START: usize = 0x010917C0;

#[repr(C)]
pub struct NativeBaseOption {
    pub vptr: usize, // +0x00 (VTABLE_BASE_OPTION 0x00F0D40C)
}

#[repr(C)]
pub struct NativeToggleOption {
    pub vptr: usize,       // +0x00 (VTABLE_TOGGLE 0x00F0D454)
    pub on_change: usize,  // +0x04 formatter thunk(ecx=out_str_obj, edx=item_ptr)
    pub getter: usize,     // +0x08 OnLeft(ecx=item_ptr) -> i32
    pub setter: usize,     // +0x0C OnRight(ecx=item_ptr) -> i32
}

#[repr(C)]
pub struct NativeSliderOption {
    pub vptr: usize,       // +0x00 (VTABLE_SLIDER 0x00F0D49C)
    pub on_change: usize,  // +0x04 = 0
    pub on_right: usize,   // +0x08 OnRight(ecx=item_ptr) -> i32  (vt[1] = 0x0055FA10 = increment)
    pub on_left: usize,    // +0x0C OnLeft(ecx=item_ptr) -> i32   (vt[2] = 0x0055FA20 = decrement)
    pub max_getter: usize, // +0x10 thunk() -> f32 in ST(0) [vt[11] = MAX]
    pub min_getter: usize, // +0x14 thunk() -> f32 in ST(0) [vt[12] = MIN]
    pub val_getter: usize, // +0x18 thunk() -> f32 in ST(0) [vt[13] = VALUE]
}

#[repr(C)]
pub struct NativeSelectOption {
    pub vptr: usize,
    pub on_change: usize,
    pub getter: usize,
    pub choice_count_getter: usize,
}

#[repr(C)]
pub struct FmtDesc {
    pub zero0: u32,          // +0x00 = 0
    pub count: u32,          // +0x04 = 1
    pub arg_ptr: *const u32, // +0x08 = &hash
    pub resolver: usize,     // +0x0C = 0x00660180
}

/// Allocates a 10-byte executable thunk (`mov reg, imm32; jmp target`) out of a
/// single RWX page so native callbacks that clobber `ecx` (slider getters and
/// text formatters) still receive the originating item pointer.
pub unsafe fn alloc_imm_jmp_thunk(mov_opcode: u8, imm: u32, target: usize) -> usize {
    use std::sync::Mutex;
    struct Page {
        base: usize,
        offset: usize,
    }
    static THUNK_PAGE: Mutex<Page> = Mutex::new(Page { base: 0, offset: 0 });
    let mut guard = THUNK_PAGE.lock().unwrap();
    if guard.base == 0 || guard.offset + 16 > 4096 {
        let p = win::VirtualAlloc(
            std::ptr::null_mut(),
            4096,
            0x3000, // MEM_COMMIT | MEM_RESERVE
            win::PAGE_EXECUTE_READWRITE,
        );
        if p.is_null() {
            return 0;
        }
        guard.base = p as usize;
        guard.offset = 0;
    }
    let addr = guard.base + guard.offset;
    guard.offset += 16;

    let bytes = std::slice::from_raw_parts_mut(addr as *mut u8, 10);
    bytes[0] = mov_opcode; // 0xB9 = mov ecx, imm32; 0xBA = mov edx, imm32
    bytes[1..5].copy_from_slice(&imm.to_le_bytes());
    bytes[5] = 0xE9; // jmp rel32
    let rel = (target as isize - (addr + 10) as isize) as i32;
    bytes[6..10].copy_from_slice(&rel.to_le_bytes());
    win::FlushInstructionCache(win::GetCurrentProcess(), addr as *const c_void, 10);
    addr
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct NativeTableEntry {
    pub screen_hash: u32,
    pub item_ptr: *mut c_void,
    pub field_08: u32,
    pub field_0c: u32,
    pub field_10: u32,
    pub field_14: u32,
    pub is_enabled: u32,
    pub option_hash: u32,
}

/// Helper to write memory with PAGE_EXECUTE_READWRITE protection (or SLAM api->patch when active).
pub unsafe fn patch_memory<T: Copy>(address: *mut c_void, value: &T) -> bool {
    let size = std::mem::size_of::<T>();
    let bytes = std::slice::from_raw_parts(value as *const T as *const u8, size);
    if let Some(rc) = win::slam::patch(address, bytes) {
        return rc == win::slam::SLAM_OK;
    }
    let mut old_protect = 0u32;
    if win::VirtualProtect(address, size, 0x40 /* PAGE_EXECUTE_READWRITE */, &mut old_protect) == 0 {
        return false;
    }
    std::ptr::copy_nonoverlapping(value as *const T as *const u8, address as *mut u8, size);
    let mut dummy = 0u32;
    win::VirtualProtect(address, size, old_protect, &mut dummy);
    win::FlushInstructionCache(win::GetCurrentProcess(), address, size);
    true
}

/// Helper to read memory safely.
pub unsafe fn read_memory<T: Copy>(address: *const c_void) -> Option<T> {
    if address.is_null() { return None; }
    let mut val = std::mem::MaybeUninit::<T>::uninit();
    std::ptr::copy_nonoverlapping(address as *const u8, val.as_mut_ptr() as *mut u8, std::mem::size_of::<T>());
    Some(val.assume_init())
}
