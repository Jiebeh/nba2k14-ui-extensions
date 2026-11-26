use nba_win32_ffi as win;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

static IMAGE_VISIBLE: AtomicBool = AtomicBool::new(false);
static HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);
static ORIG_ENDSCENE_RESUME: AtomicUsize = AtomicUsize::new(0);
static IMAGE_PATH: Mutex<Option<Vec<u16>>> = Mutex::new(None);
static TEXTURE_STATE: Mutex<Option<TexCache>> = Mutex::new(None);
static VCUI_TEX_REQUESTED: AtomicBool = AtomicBool::new(false);
static VCUI_CUSTOM_D3D_TEX: AtomicUsize = AtomicUsize::new(0);
static VCUI_LIVE_TEX_SLOT: AtomicUsize = AtomicUsize::new(0);
static VCUI_VB_TARGET: AtomicUsize = AtomicUsize::new(0);
static VCUI_VB_ACTION: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0); // 0=none, 1=apply teamlogos quad, 2=restore
static VCUI_TL_VB_BACKUP: Mutex<Option<Vec<u8>>> = Mutex::new(None);
static VCUI_TEX_PATH: Mutex<Option<Vec<u16>>> = Mutex::new(None);

struct TexCache {
    device: usize,
    texture: usize,
    path: Vec<u16>,
}

#[repr(C)]
struct GdiplusStartupInput {
    version: u32,
    debug_event_callback: usize,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[repr(C)]
struct GdipRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[repr(C)]
struct BitmapData {
    width: u32,
    height: u32,
    stride: i32,
    pixel_format: i32,
    scan0: *mut u8,
    reserved: usize,
}

#[repr(C)]
struct D3dViewport9 {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    min_z: f32,
    max_z: f32,
}

#[repr(C)]
struct D3dLockedRect {
    pitch: i32,
    p_bits: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct QuadVertex {
    x: f32,
    y: f32,
    z: f32,
    rhw: f32,
    u: f32,
    v: f32,
}

#[repr(C)]
struct D3dPresentParameters {
    back_buffer_width: u32,
    back_buffer_height: u32,
    back_buffer_format: u32,
    back_buffer_count: u32,
    multi_sample_type: u32,
    multi_sample_quality: u32,
    swap_effect: u32,
    h_device_window: usize,
    windowed: i32,
    enable_auto_depth_stencil: i32,
    auto_depth_stencil_format: u32,
    flags: u32,
    full_screen_refresh_rate_in_hz: u32,
    presentation_interval: u32,
}

extern "system" {
    fn LoadLibraryA(name: *const u8) -> usize;
    fn GetProcAddress(module: usize, name: *const u8) -> usize;
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> usize;
    fn GetDesktopWindow() -> usize;
}

unsafe fn decode_image_argb(path_w: &[u16]) -> Option<(u32, u32, Vec<u8>)> {
    let gdiplus = LoadLibraryA(b"gdiplus.dll\0".as_ptr());
    if gdiplus == 0 {
        return None;
    }
    type StartupFn = unsafe extern "system" fn(*mut usize, *const GdiplusStartupInput, *mut c_void) -> i32;
    type CreateBmpFn = unsafe extern "system" fn(*const u16, *mut usize) -> i32;
    type GetDimFn = unsafe extern "system" fn(usize, *mut u32) -> i32;
    type LockBitsFn = unsafe extern "system" fn(usize, *const GdipRect, u32, i32, *mut BitmapData) -> i32;
    type UnlockBitsFn = unsafe extern "system" fn(usize, *mut BitmapData) -> i32;
    type DisposeFn = unsafe extern "system" fn(usize) -> i32;

    let startup: StartupFn = std::mem::transmute(GetProcAddress(gdiplus, b"GdiplusStartup\0".as_ptr()));
    let create_bmp: CreateBmpFn = std::mem::transmute(GetProcAddress(gdiplus, b"GdipCreateBitmapFromFile\0".as_ptr()));
    let get_w: GetDimFn = std::mem::transmute(GetProcAddress(gdiplus, b"GdipGetImageWidth\0".as_ptr()));
    let get_h: GetDimFn = std::mem::transmute(GetProcAddress(gdiplus, b"GdipGetImageHeight\0".as_ptr()));
    let lock_bits: LockBitsFn = std::mem::transmute(GetProcAddress(gdiplus, b"GdipBitmapLockBits\0".as_ptr()));
    let unlock_bits: UnlockBitsFn = std::mem::transmute(GetProcAddress(gdiplus, b"GdipBitmapUnlockBits\0".as_ptr()));
    let dispose: DisposeFn = std::mem::transmute(GetProcAddress(gdiplus, b"GdipDisposeImage\0".as_ptr()));

    static GDIP_INIT: AtomicBool = AtomicBool::new(false);
    if !GDIP_INIT.swap(true, Ordering::SeqCst) {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let _ = startup(&mut token, &input, std::ptr::null_mut());
    }

    let mut bmp: usize = 0;
    if create_bmp(path_w.as_ptr(), &mut bmp) != 0 || bmp == 0 {
        return None;
    }
    let mut w: u32 = 0;
    let mut h: u32 = 0;
    let _ = get_w(bmp, &mut w);
    let _ = get_h(bmp, &mut h);
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        let _ = dispose(bmp);
        return None;
    }

    let rect = GdipRect { x: 0, y: 0, w: w as i32, h: h as i32 };
    let mut bd = BitmapData {
        width: 0,
        height: 0,
        stride: 0,
        pixel_format: 0,
        scan0: std::ptr::null_mut(),
        reserved: 0,
    };
    // ImageLockModeRead = 1, PixelFormat32bppARGB = 0x26200A
    if lock_bits(bmp, &rect, 1, 0x26200A, &mut bd) != 0 || bd.scan0.is_null() {
        let _ = dispose(bmp);
        return None;
    }

    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h as usize {
        let src = bd.scan0.offset((y as isize) * (bd.stride as isize));
        let dst = out.as_mut_ptr().add(y * (w as usize) * 4);
        std::ptr::copy_nonoverlapping(src, dst, (w as usize) * 4);
    }
    let _ = unlock_bits(bmp, &mut bd);
    let _ = dispose(bmp);
    Some((w, h, out))
}

unsafe fn create_d3d9_texture(device: usize, w: u32, h: u32, argb: &[u8]) -> usize {
    let vt = *(device as *const *const usize);
    // IDirect3DDevice9::CreateTexture = vtable[23]
    type CreateTexFn = unsafe extern "system" fn(usize, u32, u32, u32, u32, u32, u32, *mut usize, *mut c_void) -> i32;
    let create_tex: CreateTexFn = std::mem::transmute(*vt.add(23));
    let mut tex: usize = 0;
    // D3DFMT_A8R8G8B8 = 21, D3DPOOL_MANAGED = 1
    if create_tex(device, w, h, 1, 0, 21, 1, &mut tex, std::ptr::null_mut()) != 0 || tex == 0 {
        return 0;
    }
    let tvt = *(tex as *const *const usize);
    // IDirect3DTexture9::LockRect = vtable[19], UnlockRect = vtable[20]
    type LockRectFn = unsafe extern "system" fn(usize, u32, *mut D3dLockedRect, *const c_void, u32) -> i32;
    type UnlockRectFn = unsafe extern "system" fn(usize, u32) -> i32;
    let lock_rect: LockRectFn = std::mem::transmute(*tvt.add(19));
    let unlock_rect: UnlockRectFn = std::mem::transmute(*tvt.add(20));

    let mut lr = D3dLockedRect { pitch: 0, p_bits: std::ptr::null_mut() };
    if lock_rect(tex, 0, &mut lr, std::ptr::null(), 0) == 0 && !lr.p_bits.is_null() {
        for y in 0..h as usize {
            let src = argb.as_ptr().add(y * (w as usize) * 4);
            let dst = lr.p_bits.offset((y as isize) * (lr.pitch as isize));
            std::ptr::copy_nonoverlapping(src, dst, (w as usize) * 4);
        }
        let _ = unlock_rect(tex, 0);
        return tex;
    }
    type ReleaseFn = unsafe extern "system" fn(usize) -> u32;
    let rel: ReleaseFn = std::mem::transmute(*tvt.add(2));
    let _ = rel(tex);
    0
}

#[inline]
fn pack_vcui_vert(x: i16, y: i16, z: i16, color: u32, u: f32, v: f32, bone_idx: u32) -> [u32; 7] {
    let xy = ((y as u16 as u32) << 16) | (x as u16 as u32);
    let zw = 0x7FFF_0000u32 | (z as u16 as u32);
    [xy, zw, color, u.to_bits(), v.to_bits(), 0x0000_00FF, bone_idx]
}

#[no_mangle]
pub unsafe extern "C" fn on_d3d9_endscene_c(device: usize) {
    let vb_act = VCUI_VB_ACTION.swap(0, Ordering::AcqRel);
    let vb_ptr = VCUI_VB_TARGET.load(Ordering::Acquire);
    if vb_act != 0 && vb_ptr > 0x0040_0000 {
        let vt = *(vb_ptr as *const *const usize);
        type LockFn = unsafe extern "system" fn(usize, u32, u32, *mut *mut u8, u32) -> i32;
        type UnlockFn = unsafe extern "system" fn(usize) -> i32;
        let lock_vb: LockFn = std::mem::transmute(*vt.add(11));
        let unlock_vb: UnlockFn = std::mem::transmute(*vt.add(12));
        // dialogue_box_teamlogos mesh[2]: 1786 verts * 28 bytes = 0xC358
        // - DC[0] border:       0x000..0x057 (leave untouched)
        // - DC[1] mat[3] image: 0x058..0x082 (write clean quad into 0x058..0x05B, collapse 0x05C..0x082)
        // - DC[2..6] logos:     0x083..0x159 (collapse)
        // - DC[7..8] clip mask: 0x15A..0x161 (leave untouched! native top & bottom unfold clip masks at z=+762)
        // - DC[9..17] extras:   0x162..0x4C1 (collapse)
        const TL_VCOUNT: usize = 1786;
        const TL_BYTES: usize = TL_VCOUNT * 28;
        let mut ptr: *mut u8 = std::ptr::null_mut();
        if lock_vb(vb_ptr, 0, TL_BYTES as u32, &mut ptr, 0) == 0 && !ptr.is_null() {
            if vb_act == 1 {
                if let Ok(mut guard) = VCUI_TL_VB_BACKUP.try_lock() {
                    if guard.is_none() {
                        let mut bak = vec![0u8; TL_BYTES];
                        std::ptr::copy_nonoverlapping(ptr, bak.as_mut_ptr(), TL_BYTES);
                        *guard = Some(bak);
                    }
                }
                // Collapse DC[1] tail (0x05C..0x082), DC[2..6] (0x083..0x159), and DC[9..17] (0x162..0x4C1)
                let zero_v: [u32; 7] = [0; 7];
                for vi in 0x05C..=0x159usize {
                    std::ptr::copy_nonoverlapping(zero_v.as_ptr() as *const u8, ptr.add(vi * 28), 28);
                }
                for vi in 0x162..=0x4C1usize {
                    std::ptr::copy_nonoverlapping(zero_v.as_ptr() as *const u8, ptr.add(vi * 28), 28);
                }
                // Write a clean double-sided quad into DC[1]'s first 8 vertices (0x058..0x05F),
                // anchored to bone 1 (same visible upper-box bone as DC[0] border) at z = -762
                // (strictly behind DC[7..8] clip masks at z = +762 so it clips natively during open/close!)
                let x_l: i16 = -19200;
                let x_r: i16 = 19200;
                let y_b: i16 = -11000;
                let y_t: i16 = 2200;
                let z: i16 = -762;
                let v_tl = pack_vcui_vert(x_l, y_t, z, 0xFFFF_FFFF, 0.0, 0.0, 1);
                let v_bl = pack_vcui_vert(x_l, y_b, z, 0xFFFF_FFFF, 0.0, 1.0, 1);
                let v_tr = pack_vcui_vert(x_r, y_t, z, 0xFFFF_FFFF, 1.0, 0.0, 1);
                let v_br = pack_vcui_vert(x_r, y_b, z, 0xFFFF_FFFF, 1.0, 1.0, 1);
                // DC[1] strip indices: (88,89,90,91,92,92,93,93,93,94,95,96...)
                // Emit both windings (TL, BL, TR, BR) at 0x058..0x05B and (BL, TL, BR, TR) at 0x05E..0x061
                let quad_a: [[u32; 7]; 4] = [v_tl, v_bl, v_tr, v_br];
                let quad_b: [[u32; 7]; 4] = [v_bl, v_tl, v_br, v_tr];
                std::ptr::copy_nonoverlapping(quad_a.as_ptr() as *const u8, ptr.add(0x058 * 28), 4 * 28);
                std::ptr::copy_nonoverlapping(quad_b.as_ptr() as *const u8, ptr.add(0x05E * 28), 4 * 28);
            } else if vb_act == 2 {
                if let Ok(guard) = VCUI_TL_VB_BACKUP.try_lock() {
                    if let Some(bak) = guard.as_ref() {
                        if bak.len() == TL_BYTES {
                            std::ptr::copy_nonoverlapping(bak.as_ptr(), ptr, TL_BYTES);
                        }
                    }
                }
            }
            let _ = unlock_vb(vb_ptr);
        }
    }

    if device >= 0x00010000
        && VCUI_TEX_REQUESTED.load(Ordering::Acquire)
        && VCUI_CUSTOM_D3D_TEX.load(Ordering::Acquire) == 0
    {
        let decoded = VCUI_TEX_PATH
            .try_lock()
            .ok()
            .and_then(|g| g.clone())
            .and_then(|p| decode_image_argb(&p));
        let (w, h, argb) = match decoded {
            Some(img) => img,
            None => {
                // Fallback procedural 256x256 royal-navy & gold-border ARGB texture
                let (w, h) = (256u32, 256u32);
                let mut buf = vec![0u8; (w * h * 4) as usize];
                for y in 0..h {
                    for x in 0..w {
                        let border = x < 8 || x >= w - 8 || y < 8 || y >= h - 8;
                        let stripe = ((x + y) / 16) % 2 == 0;
                        let (b, g, r, a) = if border {
                            (0x28u8, 0xC8u8, 0xFFu8, 0xFFu8) // bright gold
                        } else if stripe {
                            (0x6Bu8, 0x3Bu8, 0x24u8, 0xFFu8) // royal blue
                        } else {
                            (0x42u8, 0x23u8, 0x15u8, 0xFFu8) // deep navy
                        };
                        let idx = ((y * w + x) * 4) as usize;
                        buf[idx] = b;
                        buf[idx + 1] = g;
                        buf[idx + 2] = r;
                        buf[idx + 3] = a;
                    }
                }
                (w, h, buf)
            }
        };
        let t = create_d3d9_texture(device, w, h, &argb);
        let _ = win::scoreboard_log(
            "vcui_tex",
            &format!(
                "Created VCUI D3D9 texture: ptr=0x{:08X} ({}x{}) live_slot=0x{:08X}",
                t,
                w,
                h,
                VCUI_LIVE_TEX_SLOT.load(Ordering::Acquire)
            ),
        );
        if t != 0 {
            VCUI_CUSTOM_D3D_TEX.store(t, Ordering::Release);
            VCUI_TEX_REQUESTED.store(false, Ordering::Release);
            let live_slot = VCUI_LIVE_TEX_SLOT.load(Ordering::Acquire);
            if live_slot != 0 {
                *(live_slot as *mut usize) = t;
            }
        }
    }

    if !IMAGE_VISIBLE.load(Ordering::Acquire) || device < 0x00010000 {
        return;
    }
    let path = {
        let g = match IMAGE_PATH.try_lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        match g.as_ref() {
            Some(p) => p.clone(),
            None => return,
        }
    };

    let tex = {
        let mut cache = match TEXTURE_STATE.try_lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let need_reload = match cache.as_ref() {
            Some(c) => c.device != device || c.path != path || c.texture == 0,
            None => true,
        };
        if need_reload {
            if let Some(old) = cache.take() {
                if old.texture != 0 && old.device == device {
                    let tvt = *(old.texture as *const *const usize);
                    type ReleaseFn = unsafe extern "system" fn(usize) -> u32;
                    let rel: ReleaseFn = std::mem::transmute(*tvt.add(2));
                    let _ = rel(old.texture);
                }
            }
            if let Some((w, h, argb)) = decode_image_argb(&path) {
                let t = create_d3d9_texture(device, w, h, &argb);
                if t != 0 {
                    *cache = Some(TexCache { device, texture: t, path: path.clone() });
                }
            }
        }
        cache.as_ref().map(|c| c.texture).unwrap_or(0)
    };

    if tex == 0 {
        return;
    }

    let vt = *(device as *const *const usize);
    type GetVpFn = unsafe extern "system" fn(usize, *mut D3dViewport9) -> i32;
    type CreateSbFn = unsafe extern "system" fn(usize, u32, *mut usize) -> i32;
    type SetRsFn = unsafe extern "system" fn(usize, u32, u32) -> i32;
    type SetTssFn = unsafe extern "system" fn(usize, u32, u32, u32) -> i32;
    type SetSampFn = unsafe extern "system" fn(usize, u32, u32, u32) -> i32;
    type SetTexFn = unsafe extern "system" fn(usize, u32, usize) -> i32;
    type SetFvfFn = unsafe extern "system" fn(usize, u32) -> i32;
    type SetShaderFn = unsafe extern "system" fn(usize, usize) -> i32;
    type DrawUpFn = unsafe extern "system" fn(usize, u32, u32, *const c_void, u32) -> i32;

    let get_vp: GetVpFn = std::mem::transmute(*vt.add(48));
    let mut vp = D3dViewport9 { x: 0, y: 0, width: 1280, height: 720, min_z: 0.0, max_z: 1.0 };
    if get_vp(device, &mut vp) != 0 || vp.width == 0 || vp.height == 0 {
        return;
    }

    let create_sb: CreateSbFn = std::mem::transmute(*vt.add(59));
    let mut sb: usize = 0;
    let _ = create_sb(device, 1, &mut sb); // D3DSBT_ALL = 1
    if sb != 0 {
        let sbvt = *(sb as *const *const usize);
        type SbFn = unsafe extern "system" fn(usize) -> i32;
        let capture: SbFn = std::mem::transmute(*sbvt.add(4));
        let _ = capture(sb);
    }

    let set_rs: SetRsFn = std::mem::transmute(*vt.add(57));
    let set_tex: SetTexFn = std::mem::transmute(*vt.add(65));
    let set_tss: SetTssFn = std::mem::transmute(*vt.add(67));
    let set_samp: SetSampFn = std::mem::transmute(*vt.add(69));
    let set_fvf: SetFvfFn = std::mem::transmute(*vt.add(89));
    let set_vs: SetShaderFn = std::mem::transmute(*vt.add(92));
    let set_ps: SetShaderFn = std::mem::transmute(*vt.add(107));
    let draw_up: DrawUpFn = std::mem::transmute(*vt.add(83));

    let _ = set_vs(device, 0);
    let _ = set_ps(device, 0);
    let _ = set_rs(device, 7, 0);   // ZENABLE = FALSE
    let _ = set_rs(device, 22, 1);  // CULLMODE = NONE
    let _ = set_rs(device, 137, 0); // LIGHTING = FALSE
    let _ = set_rs(device, 27, 1);  // ALPHABLENDENABLE = TRUE
    let _ = set_rs(device, 19, 5);  // SRCBLEND = SRCALPHA
    let _ = set_rs(device, 20, 6);  // DESTBLEND = INVSRCALPHA
    let _ = set_rs(device, 174, 0); // SCISSORTESTENABLE = FALSE
    let _ = set_tss(device, 0, 1, 2); // COLOROP = SELECTARG1
    let _ = set_tss(device, 0, 2, 2); // COLORARG1 = TEXTURE
    let _ = set_tss(device, 0, 4, 2); // ALPHAOP = SELECTARG1
    let _ = set_tss(device, 0, 5, 2); // ALPHAARG1 = TEXTURE
    let _ = set_samp(device, 0, 5, 2); // MAGFILTER = LINEAR
    let _ = set_samp(device, 0, 6, 2); // MINFILTER = LINEAR
    let _ = set_tex(device, 0, tex);
    let _ = set_fvf(device, 0x0104); // D3DFVF_XYZRHW | D3DFVF_TEX1

    let fw = vp.width as f32;
    let fh = vp.height as f32;
    let quad_w = fw * 0.48;
    let quad_h = fh * 0.29;
    let x0 = (fw - quad_w) * 0.5 - 0.5;
    let y0 = fh * 0.23 - 0.5;
    let x1 = x0 + quad_w;
    let y1 = y0 + quad_h;

    let verts = [
        QuadVertex { x: x0, y: y0, z: 0.0, rhw: 1.0, u: 0.0, v: 0.0 },
        QuadVertex { x: x1, y: y0, z: 0.0, rhw: 1.0, u: 1.0, v: 0.0 },
        QuadVertex { x: x0, y: y1, z: 0.0, rhw: 1.0, u: 0.0, v: 1.0 },
        QuadVertex { x: x1, y: y1, z: 0.0, rhw: 1.0, u: 1.0, v: 1.0 },
    ];
    let _ = draw_up(device, 5, 2, verts.as_ptr() as *const c_void, std::mem::size_of::<QuadVertex>() as u32);

    if sb != 0 {
        let sbvt = *(sb as *const *const usize);
        type SbFn = unsafe extern "system" fn(usize) -> i32;
        type RelFn = unsafe extern "system" fn(usize) -> u32;
        let apply: SbFn = std::mem::transmute(*sbvt.add(5));
        let rel: RelFn = std::mem::transmute(*sbvt.add(2));
        let _ = apply(sb);
        let _ = rel(sb);
    }
}

#[unsafe(naked)]
unsafe extern "C" fn detour_endscene() {
    std::arch::naked_asm!(
        "pushad",
        "pushfd",
        "mov eax, [esp + 40]",
        "push eax",
        "call {handler}",
        "add esp, 4",
        "popfd",
        "popad",
        "jmp dword ptr [{resume}]",
        handler = sym on_d3d9_endscene_c,
        resume = sym ORIG_ENDSCENE_RESUME,
    );
}

pub unsafe fn ensure_d3d9_endscene_hook() -> bool {
    if HOOK_INSTALLED.load(Ordering::Acquire) {
        return true;
    }
    let d3d9 = LoadLibraryA(b"d3d9.dll\0".as_ptr());
    if d3d9 == 0 {
        return false;
    }
    type Create9Fn = unsafe extern "system" fn(u32) -> usize;
    let create9_addr = GetProcAddress(d3d9, b"Direct3DCreate9\0".as_ptr());
    if create9_addr == 0 {
        return false;
    }
    let create9: Create9Fn = std::mem::transmute(create9_addr);
    let d3d = create9(32); // D3D_SDK_VERSION = 32
    if d3d == 0 {
        return false;
    }
    let d3d_vt = *(d3d as *const *const usize);
    type CreateDevFn = unsafe extern "system" fn(usize, u32, u32, usize, u32, *mut D3dPresentParameters, *mut usize) -> i32;
    type RelFn = unsafe extern "system" fn(usize) -> u32;
    let create_dev: CreateDevFn = std::mem::transmute(*d3d_vt.add(16));
    let rel_d3d: RelFn = std::mem::transmute(*d3d_vt.add(2));

    let hwnd = {
        let fg = GetForegroundWindow();
        if fg != 0 { fg } else { GetDesktopWindow() }
    };
    let mut pp = D3dPresentParameters {
        back_buffer_width: 0,
        back_buffer_height: 0,
        back_buffer_format: 0,
        back_buffer_count: 0,
        multi_sample_type: 0,
        multi_sample_quality: 0,
        swap_effect: 1, // D3DSWAPEFFECT_DISCARD
        h_device_window: hwnd,
        windowed: 1,
        enable_auto_depth_stencil: 0,
        auto_depth_stencil_format: 0,
        flags: 0,
        full_screen_refresh_rate_in_hz: 0,
        presentation_interval: 0,
    };
    let mut dev: usize = 0;
    // D3DDEVTYPE_HAL = 1, D3DCREATE_SOFTWARE_VERTEXPROCESSING = 0x20
    let hr = create_dev(d3d, 0, 1, hwnd, 0x20, &mut pp, &mut dev);
    if hr != 0 || dev == 0 {
        let _ = rel_d3d(d3d);
        return false;
    }
    let dev_vt = *(dev as *const *const usize);
    let endscene_addr = *dev_vt.add(42);
    let rel_dev: RelFn = std::mem::transmute(*dev_vt.add(2));
    let _ = rel_dev(dev);
    let _ = rel_d3d(d3d);

    let b = std::slice::from_raw_parts(endscene_addr as *const u8, 7);
    let steal_len = if b[0] == 0x8B && b[1] == 0xFF && b[2] == 0x55 && b[3] == 0x8B && b[4] == 0xEC {
        5usize
    } else if b[0] == 0x6A && b[2] == 0xB8 {
        7usize
    } else {
        let _ = win::scoreboard_log("menu_hook_core", &format!("EndScene prologue unexpected: {:02X?}", b));
        return false;
    };

    // Allocate an executable trampoline: [stolen bytes] + JMP rel32 (endscene_addr + steal_len)
    let tramp = Box::leak(vec![0x90u8; 16].into_boxed_slice());
    let tramp_ptr = tramp.as_mut_ptr();
    std::ptr::copy_nonoverlapping(endscene_addr as *const u8, tramp_ptr, steal_len);
    let back_rel = ((endscene_addr + steal_len) as isize - (tramp_ptr as usize + steal_len + 5) as isize) as i32;
    *tramp_ptr.add(steal_len) = 0xE9;
    std::ptr::copy_nonoverlapping(back_rel.to_le_bytes().as_ptr(), tramp_ptr.add(steal_len + 1), 4);
    let mut tramp_old = 0u32;
    win::VirtualProtect(tramp_ptr as *mut c_void, 16, win::PAGE_EXECUTE_READWRITE, &mut tramp_old);
    win::FlushInstructionCache(win::GetCurrentProcess(), tramp_ptr as *const c_void, 16);

    ORIG_ENDSCENE_RESUME.store(tramp_ptr as usize, Ordering::Release);
    let dest = detour_endscene as *const () as usize;
    let rel = (dest as isize - (endscene_addr + 5) as isize) as i32;
    let mut patch = vec![0x90u8; steal_len];
    patch[0] = 0xE9;
    patch[1..5].copy_from_slice(&rel.to_le_bytes());
    let mut old = 0u32;
    if win::VirtualProtect(endscene_addr as *mut c_void, steal_len, win::PAGE_EXECUTE_READWRITE, &mut old) == 0 {
        return false;
    }
    std::ptr::copy_nonoverlapping(patch.as_ptr(), endscene_addr as *mut u8, steal_len);
    let mut dummy = 0u32;
    win::VirtualProtect(endscene_addr as *mut c_void, steal_len, old, &mut dummy);
    win::FlushInstructionCache(win::GetCurrentProcess(), endscene_addr as *const c_void, steal_len);
    HOOK_INSTALLED.store(true, Ordering::Release);
    let _ = win::scoreboard_log("menu_hook_core", &format!("Installed D3D9 EndScene image modal hook at 0x{:08X} (steal={})", endscene_addr, steal_len));
    true
}

pub fn set_vcui_live_tex_slot(slot_addr: usize) {
    VCUI_LIVE_TEX_SLOT.store(slot_addr, Ordering::Release);
}

pub fn set_vcui_vb_upper_quad(vb_com_ptr: usize, active: bool) {
    unsafe {
        let _ = ensure_d3d9_endscene_hook();
    }
    VCUI_VB_TARGET.store(vb_com_ptr, Ordering::Release);
    VCUI_VB_ACTION.store(if active { 1 } else { 2 }, Ordering::Release);
}

pub fn ensure_vcui_custom_texture(path: &str) -> usize {
    let existing = VCUI_CUSTOM_D3D_TEX.load(Ordering::Acquire);
    if existing != 0 {
        return existing;
    }
    unsafe {
        let _ = ensure_d3d9_endscene_hook();
    }
    let w = win::wide(std::ffi::OsStr::new(path));
    if let Ok(mut g) = VCUI_TEX_PATH.lock() {
        *g = Some(w);
    }
    VCUI_TEX_REQUESTED.store(true, Ordering::Release);
    VCUI_CUSTOM_D3D_TEX.load(Ordering::Acquire)
}

pub fn set_modal_image(path: &str, visible: bool) {
    if visible {
        unsafe {
            let _ = ensure_d3d9_endscene_hook();
        }
        let w = win::wide(std::ffi::OsStr::new(path));
        if let Ok(mut g) = IMAGE_PATH.lock() {
            *g = Some(w);
        }
        IMAGE_VISIBLE.store(true, Ordering::Release);
    } else {
        IMAGE_VISIBLE.store(false, Ordering::Release);
    }
}
