use crate::native::*;
use nba_win32_ffi as win;
use std::ffi::c_void;

pub const SEC_VIDEO_SETTINGS: u32 = 0x8FD68AA9;
pub const CLS_MENU_BUTTON: u32 = 0x526257DF;
pub const ID_CUSTOM_HOOK_MENU: u32 = 0x88880000;
pub const SEC_CUSTOM_HOOK_MENU: u32 = 0x88880000;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VcuiElementNode {
    pub id: u32,            // 0x00
    pub sec: u32,           // 0x04
    pub cls: u32,           // 0x08
    pub field_0c: u32,      // 0x0C
    pub flags: u32,         // 0x10
    pub payload_ptr: usize, // 0x14
    pub field_18: u32,      // 0x18
    pub child: usize,       // 0x1C
    pub next: usize,        // 0x20
    pub prev: usize,        // 0x24
    pub parent: usize,      // 0x28
    pub field_2c: u32,      // 0x2C
}

pub unsafe fn scan_and_inject_flyout() -> usize {
    let mut injected_count = 0;
    let mut mbi = win::MemoryBasicInformation::default();
    let mut current_addr = 0x01000000 as *const c_void;
    let process = win::GetCurrentProcess();
    let mut buf: Vec<u8> = Vec::new();

    while win::VirtualQuery(current_addr, &mut mbi, std::mem::size_of::<win::MemoryBasicInformation>()) != 0 {
        let region_start = mbi.base_address as usize;
        let region_size = mbi.region_size;

        if region_start >= 0x30000000 {
            break;
        }

        if mbi.state == win::MEM_COMMIT
            && (mbi.protect & (win::PAGE_READWRITE | win::PAGE_EXECUTE_READWRITE)) != 0
            && region_size >= 64
            && region_size <= 32 * 1024 * 1024
        {
            buf.resize(region_size, 0);
            let mut bytes_read = 0usize;
            if win::ReadProcessMemory(
                process,
                region_start as *const c_void,
                buf.as_mut_ptr() as *mut c_void,
                region_size,
                &mut bytes_read,
            ) != 0
                && bytes_read >= 64
            {
                let num_dwords = bytes_read / 4;
                let dwords = std::slice::from_raw_parts(buf.as_ptr() as *const u32, num_dwords);

                let mut i = 1;
                while i + 11 < num_dwords {
                    if dwords[i] == SEC_VIDEO_SETTINGS {
                        let cls = dwords[i + 1];
                        let next = dwords[i + 7];

                        if cls == CLS_MENU_BUTTON && next == 0 {
                            let node_ptr = (region_start + (i - 1) * 4) as *mut VcuiElementNode;
                            if inject_child_10(node_ptr) {
                                injected_count += 1;
                            }
                        }
                    }
                    i += 1;
                }
            }
        }

        if region_size == 0 {
            break;
        }
        current_addr = (region_start + region_size) as *const c_void;
    }

    injected_count
}

pub unsafe fn inject_child_10(c9: *mut VcuiElementNode) -> bool {
    let c9_ref = &*c9;
    let payload_src = c9_ref.payload_ptr;
    if payload_src < 0x00400000 || payload_src >= 0x7FFF0000 {
        return false;
    }

    // Allocate 128 bytes for Child 10 node + payload
    let c10_buf = Box::leak(vec![0u8; 128].into_boxed_slice());
    let c10_ptr = c10_buf.as_mut_ptr() as *mut VcuiElementNode;
    let c10_payload = c10_buf.as_mut_ptr().add(64);

    // Copy payload from Child 9 (64 bytes) safely via ReadProcessMemory
    let mut bytes_read = 0usize;
    if win::ReadProcessMemory(
        win::GetCurrentProcess(),
        payload_src as *const c_void,
        c10_payload as *mut c_void,
        64,
        &mut bytes_read,
    ) == 0
        || bytes_read < 64
    {
        return false;
    }

    // Initialize Child 10 node header
    *c10_ptr = VcuiElementNode {
        id: ID_CUSTOM_HOOK_MENU,
        sec: SEC_CUSTOM_HOOK_MENU, // 0x88880000 -> resolves to L"ANTIGRAVITY HOOK"
        cls: CLS_MENU_BUTTON,
        field_0c: c9_ref.field_0c,
        flags: c9_ref.flags,
        payload_ptr: c10_payload as usize,
        field_18: 0,
        child: 0,
        next: 0,
        prev: c9 as usize,
        parent: c9_ref.parent,
        field_2c: 0,
    };

    // Link Child 9.next -> Child 10
    let next_ptr = (&raw mut (*c9).next) as *mut usize;
    if !patch_memory(next_ptr as *mut c_void, &(c10_ptr as usize)) {
        return false;
    }

    let _ = win::scoreboard_log("menu_hook_core", &format!("Attached ANTIGRAVITY HOOK (Child 10) at {:p} to Video Settings at {:p}", c10_ptr, c9));
    true
}

pub unsafe extern "system" fn flyout_worker_thread(_: *mut c_void) -> u32 {
    // Wait until startup/D3D9/asset loading finishes before scanning
    win::Sleep(15_000);
    let _ = win::scoreboard_log("menu_hook_core", "Safe flyout menu injector thread active");

    loop {
        let count = scan_and_inject_flyout();
        if count > 0 {
            let _ = win::scoreboard_log(
                "menu_hook_core",
                &format!("Flyout injector attached {} ANTIGRAVITY HOOK node(s)", count),
            );
        }
        win::Sleep(5_000);
    }
}
