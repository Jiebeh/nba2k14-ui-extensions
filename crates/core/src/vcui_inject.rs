use crate::hooks;
use crate::registry;
use nba_win32_ffi as win;

const VCUI_SCENE_MAGIC: u32 = 0x9BB3_A52E;
const DIALOG_MANAGER_ADDR: usize = 0x010D_3080;
const DIALOG_HANDLER_ADDR: usize = 0x010D_2F88;
const RES_MANAGER_ADDR: usize = 0x020E_3760;
const FN_RES_LOAD: usize = 0x00D9_4400;
const FN_INIT_VCUI_SCENE: usize = 0x0057_CC00;
const GLOBAL_IFF_KEY: u32 = 0x18FD_4C05;
const MODAL_MSG_HASH: u32 = 0x8888_2315;
const TL_MESH2_STREAM_OFF: usize = 0x1A450;
const TL_MESH2_VCOUNT: u32 = 1786;
const TL_MESH2_STRIDE: u32 = 28;
const TL_MAT3_START: usize = 0x15910;
const TL_MAT3_END: usize = 0x15C60;
const TL_MAT3_TEX_HASH: u32 = 0x0D2B_03EB;

#[repr(C)]
struct D3dVertexBufferDesc {
    format: u32,
    res_type: u32,
    usage: u32,
    pool: u32,
    size: u32,
    fvf: u32,
}

extern "system" {
    fn GetModuleHandleA(name: *const u8) -> usize;
    fn IsBadReadPtr(lp: *const std::ffi::c_void, ucb: usize) -> i32;
}

unsafe fn d3d9_module_range() -> Option<(usize, usize)> {
    let base = GetModuleHandleA(b"d3d9.dll\0".as_ptr());
    if base == 0 {
        return None;
    }
    let e_lfanew = *((base + 0x3C) as *const u32) as usize;
    if e_lfanew > 0x1000 {
        return None;
    }
    let size_of_image = *((base + e_lfanew + 0x50) as *const u32) as usize;
    if size_of_image < 0x10000 {
        return None;
    }
    Some((base, base + size_of_image))
}

unsafe fn is_matching_d3d9_vb(ptr: usize, d3d9_start: usize, d3d9_end: usize, expected_bytes: u32) -> bool {
    if ptr < 0x0010_0000 || ptr >= 0x7FFF_0000 || (ptr & 3) != 0 {
        return false;
    }
    if IsBadReadPtr(ptr as *const std::ffi::c_void, 4) != 0 {
        return false;
    }
    let vt = *(ptr as *const usize);
    if vt < d3d9_start || vt >= d3d9_end || (vt & 3) != 0 {
        return false;
    }
    if IsBadReadPtr(vt as *const std::ffi::c_void, 14 * 4) != 0 {
        return false;
    }
    let lock_fn = *((vt + 11 * 4) as *const usize);
    let unlock_fn = *((vt + 12 * 4) as *const usize);
    let get_desc_fn = *((vt + 13 * 4) as *const usize);
    if lock_fn < d3d9_start || lock_fn >= d3d9_end
        || unlock_fn < d3d9_start || unlock_fn >= d3d9_end
        || get_desc_fn < d3d9_start || get_desc_fn >= d3d9_end
    {
        return false;
    }
    type GetDescFn = unsafe extern "system" fn(usize, *mut D3dVertexBufferDesc) -> i32;
    let get_desc: GetDescFn = std::mem::transmute(get_desc_fn);
    let mut desc = D3dVertexBufferDesc {
        format: 0,
        res_type: 0,
        usage: 0,
        pool: 0,
        size: 0,
        fvf: 0,
    };
    // D3DRTYPE_VERTEXBUFFER == 6; accept desc.size >= expected_bytes (VC engine may pad/share VBs)
    get_desc(ptr, &mut desc) == 0 && desc.res_type == 6 && desc.size >= expected_bytes
}

/// Safely locates a live `IDirect3DVertexBuffer9*` COM pointer from `drw + stream_off`
/// (direct or 1-level wrapper), verified via `d3d9.dll` vtable range and `IDirect3DVertexBuffer9::GetDesc`.
unsafe fn find_mesh_vb(drw: usize, stream_off: usize, expected_vcount: u32, expected_stride: u32) -> usize {
    let Some((d3d9_start, d3d9_end)) = d3d9_module_range() else {
        return 0;
    };
    let expected_bytes = expected_vcount * expected_stride;
    let stream = drw + stream_off;
    if IsBadReadPtr(stream as *const std::ffi::c_void, 0x80) != 0 {
        return 0;
    }
    let vcount = *((stream + 0x0C) as *const u32);
    let stride = *((stream + 0x28) as *const u32);
    let vb_bytes = *((stream + 0x2C) as *const u32);
    if vcount != expected_vcount || stride != expected_stride || vb_bytes != expected_bytes {
        let _ = win::scoreboard_log(
            "vcui_inject",
            &format!(
                "mesh stream mismatch at 0x{:08X}: vcount={} (exp {}) stride={} (exp {}) bytes=0x{:X}",
                stream, vcount, expected_vcount, stride, expected_stride, vb_bytes
            ),
        );
        return 0;
    }
    for off in (0..0x80usize).step_by(4) {
        let cand = *((stream + off) as *const usize);
        if is_matching_d3d9_vb(cand, d3d9_start, d3d9_end, expected_bytes) {
            let _ = win::scoreboard_log(
                "vcui_inject",
                &format!("Resolved mesh VB=0x{:08X} directly at stream+0x{:02X}", cand, off),
            );
            return cand;
        }
        if cand > 0x0010_0000
            && cand < 0x7FFF_0000
            && (cand & 3) == 0
            && IsBadReadPtr(cand as *const std::ffi::c_void, 0x40) == 0
        {
            for inner in (0..0x40usize).step_by(4) {
                let inner_cand = *((cand + inner) as *const usize);
                if is_matching_d3d9_vb(inner_cand, d3d9_start, d3d9_end, expected_bytes) {
                    let _ = win::scoreboard_log(
                        "vcui_inject",
                        &format!(
                            "Resolved mesh VB=0x{:08X} via wrapper at stream+0x{:02X} -> +0x{:02X}",
                            inner_cand, off, inner
                        ),
                    );
                    return inner_cand;
                }
            }
        }
    }
    let _ = win::scoreboard_log(
        "vcui_inject",
        &format!("Could not resolve IDirect3DVertexBuffer9* from stream=0x{:08X}", stream),
    );
    0
}

unsafe fn load_vcui_scene_by_key(res_key: u32) -> usize {
    type ResLoadFn = unsafe extern "fastcall" fn(
        usize, // ecx = 0x020E3760
        u32,   // edx = 0xBB05A9C1 (global.iff)
        u32,   // 0
        u32,   // res_key
        u32,   // 0x86A1AC9E (VCUI scene)
        u32,   // 0
        u32,   // 0
        u32,   // 0
    ) -> usize;

    let res_load: ResLoadFn = std::mem::transmute(FN_RES_LOAD);
    let mut scene = res_load(
        RES_MANAGER_ADDR,
        0xBB05_A9C1,
        GLOBAL_IFF_KEY,
        res_key,
        0x86A1_AC9E,
        0,
        0,
        0,
    );
    if scene == 0 {
        scene = res_load(
            RES_MANAGER_ADDR,
            0xBB05_A9C1,
            0,
            res_key,
            0x86A1_AC9E,
            0,
            0,
            0,
        );
    }
    let magic = if scene != 0 && IsBadReadPtr(scene as *const std::ffi::c_void, 4) == 0 {
        *(scene as *const u32)
    } else {
        0
    };
    const VCUI_RES_MAGIC: u32 = 0x99F8_22C1;
    let first_node = if scene != 0 && IsBadReadPtr((scene + 0x44) as *const std::ffi::c_void, 4) == 0 {
        *((scene + 0x44) as *const usize)
    } else {
        0
    };
    let _ = win::scoreboard_log(
        "vcui_inject",
        &format!(
            "load_vcui_scene_by_key(0x{:08X}) -> ptr=0x{:08X} magic=0x{:08X} first_node=0x{:08X}",
            res_key, scene, magic, first_node
        ),
    );
    if scene != 0 && (magic == VCUI_SCENE_MAGIC || magic == VCUI_RES_MAGIC) && first_node > 0x0040_0000 {
        scene
    } else {
        0
    }
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct VcuiTexResource {
    raw: [u32; 56], // 0xE0 bytes (tex+0x94 = IDirect3DTexture9*, tex+0x98 = self)
}

static mut PERSISTENT_CLONED_TEX: VcuiTexResource = VcuiTexResource { raw: [0; 56] };

unsafe fn resolve_modal_vcui_scene() -> usize {
    let existing = *((DIALOG_MANAGER_ADDR + 0xA8) as *const usize);
    if existing != 0 && *(existing as *const u32) == VCUI_SCENE_MAGIC {
        return existing;
    }

    type ResLoadFn = unsafe extern "fastcall" fn(
        usize, // ecx = 0x020E3760
        u32,   // edx = 0xBB05A9C1
        u32,   // 0
        u32,   // 0xD60B0EB4
        u32,   // 0x86A1AC9E
        u32,   // 0
        u32,   // 0
        u32,   // 0
    ) -> usize;

    let res_load: ResLoadFn = std::mem::transmute(FN_RES_LOAD);
    let scene = res_load(
        RES_MANAGER_ADDR,
        0xBB05_A9C1,
        0,
        0xD60B_0EB4,
        0x86A1_AC9E,
        0,
        0,
        0,
    );
    if scene != 0 && *(scene as *const u32) == VCUI_SCENE_MAGIC {
        scene
    } else {
        0
    }
}

fn set_modal_label(text: &str) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    if let Ok(mut reg) = registry::registry().lock() {
        reg.labels.insert(MODAL_MSG_HASH, wide);
    }
}

/// Demonstrates runtime VCUI scene-graph node injection AND safe live D3D9 texture
/// pointer swap on NBA 2K14's modal VCUI scene (`0x9BB3A52E`) with zero `.iff` file edits.
pub unsafe fn show_vcui_injected_modal() {
    let scene = resolve_modal_vcui_scene();
    if scene == 0 {
        set_modal_label(
            "VCUI RUNTIME INJECTION\nCould not resolve ModalVCUIScene (0x9BB3A52E). Check Scoreboard.log.",
        );
        let _ = win::scoreboard_log(
            "vcui_inject",
            "Failed to resolve ModalVCUIScene from DialogManager + 0xA8 or 0x00D94400",
        );
        hooks::show_native_modal_dialog(MODAL_MSG_HASH);
        return;
    }

    let first_node_ptr = (scene + 0x44) as *mut usize;
    let orig_first = *first_node_ptr;

    // Walk singly-linked list at scene + 0x44 to locate `type0_node` (`dialogue_box_main`, 0x3CA2E9E0).
    let mut cur = orig_first;
    let mut type0_node: usize = 0;
    let mut node_count: usize = 0;
    while cur != 0 && node_count < 64 {
        let nxt = *(cur as *const usize);
        let ntype = *((cur + 4) as *const u32);
        if ntype == 0 && type0_node == 0 {
            type0_node = cur;
            break;
        }
        node_count += 1;
        cur = nxt;
    }

    if type0_node == 0 {
        set_modal_label(
            "VCUI RUNTIME INJECTION\nModalVCUIScene found, but no type=0 visual node was present.",
        );
        hooks::show_native_modal_dialog(MODAL_MSG_HASH);
        return;
    }

    // Load `dialogue_box_teamlogos` (0x84AAFFCA, kind=0x86A1AC9E) and initialize it via NBA 2K14's
    // native `VCUI::InitScene` (0x0057CC00) so its 86-bone skeleton, `drw` (+0x6C), button tray,
    // text nodes, and native unfold/clip masks (`DC[7..8]`) are all live!
    let tl_scene = load_vcui_scene_by_key(0x84AA_FFCA);
    let mut tl_type0_node: usize = 0;
    if tl_scene != 0 {
        if *(tl_scene as *const u32) != VCUI_SCENE_MAGIC {
            type InitVcuiSceneFn = unsafe extern "fastcall" fn(usize, usize, u32, u32);
            let init_scene: InitVcuiSceneFn = std::mem::transmute(FN_INIT_VCUI_SCENE);
            init_scene(tl_scene, DIALOG_HANDLER_ADDR, 1, 0);
            let _ = win::scoreboard_log(
                "vcui_inject",
                &format!(
                    "Initialized teamlogos scene=0x{:08X} via 0x0057CC00 -> magic=0x{:08X}",
                    tl_scene,
                    *(tl_scene as *const u32)
                ),
            );
        }
        let mut tcur = *((tl_scene + 0x44) as *const usize);
        let mut tcnt = 0;
        while tcur != 0 && tcnt < 64 {
            if *((tcur + 4) as *const u32) == 0 {
                tl_type0_node = tcur;
                break;
            }
            tcur = *(tcur as *const usize);
            tcnt += 1;
        }
    }

    // Read a valid native VCUI texture resource (`next_tex`) to clone for our custom D3D9 texture
    let orig_mat = *((type0_node + 0x60) as *const usize);
    let custom_d3d_tex = crate::image_modal::ensure_vcui_custom_texture("scripts\\menu_hook_core\\modal_image.png");
    let next_tex = if orig_mat > 0x0040_0000 {
        *((orig_mat + 0x68) as *const usize)
    } else {
        0
    };
    let cloned_tex_ptr = std::ptr::addr_of_mut!(PERSISTENT_CLONED_TEX);
    let mut target_tex_va: usize = next_tex;
    if next_tex > 0x0040_0000 {
        std::ptr::copy_nonoverlapping(
            next_tex as *const u32,
            (*cloned_tex_ptr).raw.as_mut_ptr(),
            56,
        );
        let c_va = (*cloned_tex_ptr).raw.as_ptr() as usize;
        (*cloned_tex_ptr).raw[0x50 / 4] = (c_va + 0x50) as u32;
        (*cloned_tex_ptr).raw[0x54 / 4] = (c_va + 0x50) as u32;
        (*cloned_tex_ptr).raw[0x98 / 4] = c_va as u32;
        if custom_d3d_tex != 0 {
            (*cloned_tex_ptr).raw[0x94 / 4] = custom_d3d_tex as u32;
        } else {
            crate::image_modal::set_vcui_live_tex_slot(c_va + 0x94);
        }
        target_tex_va = c_va;
    }

    let mut swapped_slots: Vec<(usize, usize)> = Vec::new();
    let mut tl_vb_ptr: usize = 0;
    let dm_scene_slot = (DIALOG_MANAGER_ADDR + 0xA8) as *mut usize;
    let orig_dm_scene = *dm_scene_slot;
    let mut swapped_dm_scene = false;

    if tl_scene != 0 && tl_type0_node != 0 && target_tex_va > 0x0040_0000 {
        let drw_tl = *((tl_type0_node + 0x6C) as *const usize);
        let _ = win::scoreboard_log(
            "vcui_inject",
            &format!(
                "Live teamlogos scene=0x{:08X} type0=0x{:08X} drw=0x{:08X}",
                tl_scene, tl_type0_node, drw_tl
            ),
        );
        if drw_tl > 0x0040_0000 {
            // Bind our custom VCUI texture into `dialogue_box_teamlogos` mat[3] (0x0D2B03EB)
            for off in (TL_MAT3_START..TL_MAT3_END).step_by(4) {
                let slot_addr = drw_tl + off;
                let ptr = *(slot_addr as *const usize);
                if ptr > 0x0100_0000
                    && ptr < 0x3F00_0000
                    && (ptr & 3) == 0
                    && IsBadReadPtr(ptr as *const std::ffi::c_void, 12) == 0
                {
                    let h = *(ptr as *const u32);
                    let fcc = *((ptr + 8) as *const u32);
                    if h == TL_MAT3_TEX_HASH && (fcc == 0x3554_5844 || fcc == 0x3154_5844 || fcc == 0x3354_5844) {
                        swapped_slots.push((slot_addr, ptr));
                        *(slot_addr as *mut usize) = target_tex_va;
                    }
                }
            }
            let _ = win::scoreboard_log(
                "vcui_inject",
                &format!("teamlogos mat[3] (0x{:08X}) slots bound: {}", TL_MAT3_TEX_HASH, swapped_slots.len()),
            );

            // Resolve mesh[2] VB (1786 verts * 28 = 0xC358) and reshape DC[1] into a clean quad
            // behind DC[7..8] native unfold clip masks (+762).
            tl_vb_ptr = find_mesh_vb(drw_tl, TL_MESH2_STREAM_OFF, TL_MESH2_VCOUNT, TL_MESH2_STRIDE);
            if tl_vb_ptr != 0 {
                crate::image_modal::set_vcui_vb_upper_quad(tl_vb_ptr, true);
            }

            // Point DialogManager + 0xA8 to `tl_scene` so ShowModal renders `dialogue_box_teamlogos` natively!
            *dm_scene_slot = tl_scene;
            swapped_dm_scene = true;
        }
    }

    set_modal_label(&format!(
        "\n\n\n\n\n\n\n\n\n\n\nVCUI NATIVE CONTENT-PANEL (dialogue_box_teamlogos)\nTL: 0x{:08X} | VB: 0x{:08X} | Slots: {}",
        tl_type0_node,
        tl_vb_ptr,
        swapped_slots.len()
    ));

    // Show the native modal with `dialogue_box_teamlogos` driving the upper box + unfold/clip animation
    hooks::show_native_modal_dialog(MODAL_MSG_HASH);

    // Clean teardown: restore DialogManager + 0xA8, VB, live texture slot, and mat[3] texture slots
    if swapped_dm_scene {
        *dm_scene_slot = orig_dm_scene;
    }
    if tl_vb_ptr != 0 {
        crate::image_modal::set_vcui_vb_upper_quad(tl_vb_ptr, false);
    }
    crate::image_modal::set_vcui_live_tex_slot(0);
    for (slot_addr, orig_ptr) in swapped_slots {
        *(slot_addr as *mut usize) = orig_ptr;
    }

    let _ = win::scoreboard_log(
        "vcui_inject",
        "Cleanly restored native VCUI D3D9 texture and unlinked injected node",
    );
}
