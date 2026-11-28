# NBA 2K14 UI Extensions — Plugin SDK (`ABI v4`)

This guide covers how to integrate your own Rust or C/C++ `.asi` plugin with `menu_hook_core.asi` using the **`nba-menu-hook-sdk`** Rust crate or raw C-ABI exports.

---

## Quick Start (Rust)

Add `nba-menu-hook-sdk` to your plugin's `Cargo.toml`:

```toml
[dependencies]
nba-menu-hook-sdk = { path = "../menu-hook-sdk" }
```

Connect to `menu_hook_core.asi` on a background thread (so load order never matters), allocate a collision-free screen ID, register controls, and register your entry under **`OPTIONS → HOOKS`**:

```rust
use nba_menu_hook_sdk::{MenuHook, ScreenId};

fn init_menu() {
    let Ok(menu) = MenuHook::get() else { return };

    // 1. Allocate a globally unique ScreenId (ABI v4)
    let cfg_screen = menu
        .alloc_screen_id("my_mod", "config")
        .unwrap_or(ScreenId::Custom(0x8888_7000));

    // 2. Populate the config screen with native controls
    let scr = menu.screen(cfg_screen);
    let _ = scr.add_header("MY MOD SETTINGS");
    let _ = scr.add_toggle("Enable Feature", true, |enabled| {
        // Called on the game thread when toggled
    });
    let _ = scr.add_slider("Intensity", 50, 0, 100, 5, |val| {
        // Called on the game thread when adjusted
    });
    let _ = scr.add_choice("Mode", &["Classic", "Arcade", "Pro"], 0, |idx| {
        // Called on the game thread when changed
    });

    // 3. Register under OPTIONS -> HOOKS (CONFIG on top, ABOUT with Changelog/Done at bottom)
    menu.register_hook_menu_with_changelog(
        "MY MOD",
        "Short help-bar description shown in OPTIONS > HOOKS.",
        "MY MOD\n\nA short plain-language introduction for your mod.",
        "1.0.0",
        "MY MOD - CHANGELOG (v1.0.0)\n\n- Initial release.",
        cfg_screen,
    );
}
```

---

## Centralized ID & Collision System (ABI v4)

NBA 2K14 identifies every menu screen, option row, choice label, and modal text string by a single 32-bit integer ID (`VCLOCALIZE` / menu tables). To guarantee that multiple `.asi` plugins never overwrite each other's IDs, `menu_hook_core.asi` divides that 32-bit space into non-overlapping **ID namespaces** (exposed as named constants in `nba_menu_hook_sdk::id_namespace`):

| Rust Constant (`id_namespace::*`) | C Constant | Purpose |
| :--- | :--- | :--- |
| `CORE_INTERNAL` | `UIEXT_NS_CORE_INTERNAL` | Built-in `menu_hook_core.asi` menus & labels |
| `CUSTOM_SCREENS` | `UIEXT_NS_CUSTOM_SCREENS` | Custom `ScreenId`s allocated via `alloc_screen_id(plugin, screen)` |
| `CUSTOM_OPTIONS` | `UIEXT_NS_CUSTOM_OPTIONS` | Globally unique `OptionId`s allocated via `nba2k14_menu_alloc_option_id()` |
| `CHOICE_LABELS` | `UIEXT_NS_CHOICE_LABELS` | Choice item label hashes (unlimited choices per selector) |
| `EPHEMERAL_MODALS` | `UIEXT_NS_EPHEMERAL_MODALS` | Ephemeral modal body hashes (cleaned up on close; supports nested modals) |
| `HOOK_MENUS` | `UIEXT_NS_HOOK_MENUS` | External `OPTIONS → HOOKS` flyout & modal hashes |

- You rarely need to touch these constants directly — calling `menu.alloc_screen_id(plugin, screen)` and `ScreenScope::add_*` allocates from `CUSTOM_SCREENS` and `CUSTOM_OPTIONS` automatically.
- Calling `menu.alloc_screen_id(plugin, screen)` twice with the same pair returns the same `ScreenId`.
- If a legacy plugin passes `option_id == 0` or a colliding `option_id`, `menu_hook_core.asi` automatically remaps it to a fresh ID in `CUSTOM_OPTIONS` and logs a warning to `menu_hook_core.log`.

---

## Rust SDK Reference (`nba-menu-hook-sdk`)

### `MenuHook`

| Method | Description |
| :--- | :--- |
| `MenuHook::get()` | Resolves `menu_hook_core.asi` exports in the current process. |
| `version()` | Returns core ABI version (currently `4`). |
| `alloc_screen_id(plugin, screen)` | Allocates a globally unique `ScreenId::Custom(id)`. |
| `screen(ScreenId)` | Returns a `ScreenScope` for adding controls to a stock or custom screen. |
| `register_hook_menu_with_changelog(name, desc, about, version, changelog, cfg)` | Registers a plugin under `OPTIONS → HOOKS` with `CONFIG` (top) and `ABOUT` (bottom, with `Version` footer + `Changelog` & `Done` buttons). |
| `register_hook_menu(name, desc, about, cfg)` | Legacy registration (defaults to version `1.0.0`). |
| `open_config_screen(screen, title, ud, on_confirm, on_cancel)` | Opens a custom VCUI config screen with Enter/Escape callbacks. |
| `open_config_screen_on(host, screen, title, ud, on_confirm, on_cancel)` | Opens a custom config screen on a specific native screen host pointer. |
| `register_player_editor_category(screen, title)` | Adds a custom tab to Player Editor (`< VITALS ... >`). |
| `add_gooey_menu_item(movie_id, insert_before_label_hash, label, target_screen)` | Injects a custom button into a native Gooey menu scene (e.g. Blacktop landing `0x16DC10C6`) directly above the item matching `insert_before_label_hash` (e.g. `EXIT = 0xCF347CC5`) and pushes `target_screen` when selected. |
| `update_choice_items(option_id, choices)` | Dynamically replaces the selectable choices of an existing custom choice option at runtime. |
| `on_screen_open(screen, callback)` | Registers a callback fired whenever a custom/hook settings screen opens (`msg == 1`). |
| `pe_player_ptr()` | Returns the active Player Editor player record pointer (or null). |
| `refresh_pe_preview()` | Triggers a live 3D player model preview refresh in Player Editor. |
| `show_modal(body_text)` | Shows a native modal dialog with the given UTF-8 body text. |
| `set_option_visible(hash, visible)` / `hide_option(StockOption)` | Shows or hides any stock or custom option row. |
| `override_slider_bounds(StockOption, min, max, step)` | Overrides min/max/step on an existing stock slider. |

### `ScreenScope`

| Method | Description |
| :--- | :--- |
| `add_header(label)` | Adds a non-interactive section header row (`row_type = 7`). |
| `add_toggle(label, initial, on_change)` | Adds an ON/OFF toggle with internal state. |
| `add_toggle_dynamic(label, getter, setter)` | Adds an ON/OFF toggle backed by external getter/setter closures. |
| `add_slider(label, initial, min, max, step, on_change)` | Adds a numeric progress-bar slider with internal state. |
| `add_slider_dynamic(label, min, max, step, getter, setter)` | Adds a slider backed by external getter/setter closures. |
| `add_choice(label, choices, initial_idx, on_change)` | Adds a left/right multi-choice selector with internal state. |
| `add_choice_dynamic(label, choices, getter, setter)` | Adds a multi-choice selector backed by external closures. |

---

## C / C++ Single-Header SDK (`ui_extensions.h`)

For C and C++ plugins, drop [`menu-hook-sdk/ui_extensions.h`](menu-hook-sdk/ui_extensions.h) into your project and call `uiext_load(&api)` at runtime — no `.lib` import library required.

All exports use `extern "C"` (`__cdecl`) calling convention and can also be loaded manually via `GetModuleHandleW(L"menu_hook_core.asi")` + `GetProcAddress`:

```c
uint32_t nba2k14_menu_get_version(void); // returns 4
uint32_t nba2k14_menu_alloc_option_id(void);
uint32_t nba2k14_menu_alloc_screen_id(const char* plugin_utf8, const char* screen_utf8);

bool nba2k14_menu_register_toggle(const NativeToggleDesc* desc);
bool nba2k14_menu_register_slider(const NativeSliderDesc* desc);
bool nba2k14_menu_register_choice(const NativeChoiceDesc* desc);
bool nba2k14_menu_register_header(const NativeHeaderDesc* desc);
bool nba2k14_menu_set_option_visible(uint32_t option_id, bool visible);
bool nba2k14_menu_override_slider_bounds(uint32_t option_id, int32_t min, int32_t max, int32_t step);

bool nba2k14_menu_show_modal(const uint16_t* message_utf16, size_t message_len);
bool nba2k14_menu_open_config_screen(uint32_t screen_id, const uint16_t* title_utf16, size_t title_len, void* user_data, void (*on_confirm)(void*), void (*on_cancel)(void*));
bool nba2k14_menu_open_config_screen_on(uintptr_t screen_host, uint32_t screen_id, const uint16_t* title_utf16, size_t title_len, void* user_data, void (*on_confirm)(void*), void (*on_cancel)(void*));

bool nba2k14_menu_register_hook_menu(
    const uint16_t* name_utf16, size_t name_len,
    const uint16_t* desc_utf16, size_t desc_len,
    const uint16_t* about_utf16, size_t about_len,
    uint32_t config_screen_id
);

bool nba2k14_menu_register_hook_menu_ex(
    const uint16_t* name_utf16, size_t name_len,
    const uint16_t* desc_utf16, size_t desc_len,
    const uint16_t* about_utf16, size_t about_len,
    const uint16_t* version_utf16, size_t version_len,
    const uint16_t* changelog_utf16, size_t changelog_len,
    uint32_t config_screen_id
);

bool nba2k14_menu_register_pe_category(uint32_t screen_id, const uint16_t* title_utf16, size_t title_len);
void* nba2k14_menu_get_pe_player_ptr(void);
bool nba2k14_menu_refresh_pe_preview(void);

bool nba2k14_menu_register_gooey_menu_item(
    uint32_t movie_id,
    uint32_t insert_before_label_hash,
    const uint16_t* label_utf16,
    size_t label_len,
    uint32_t target_screen_id
);
bool nba2k14_menu_update_choice_items(uint32_t option_id, size_t choice_count, const uint16_t* const* choices_utf16);
bool nba2k14_menu_register_screen_open_callback(uint32_t screen_id, void* user_data, void (*callback)(void*));
```

---

## Runtime Gooey Menu Injection & Back-Key Navigation Notes

NBA 2K14's Gooey menu scenes (stored in `gooeyfrontend.iff`, hosted by screen descriptor `0x00F92D78`) pre-allocate vertical button slots (`type_hash = 0xA87C0588`) inside an active menu container (`type_hash = 0x48E3CAD5`). Unused slots remain in the scene tree with `0xB50DD1C5 = 0` (hidden) and `0x6252FDFF = 0x42CDF2AF` (disabled).

### How `add_gooey_menu_item` Works (`menu-hook-core/src/gooey_menu.rs`)
1. **Scene Injection (`0x00F92AFC` → `0x00B36460` update slot)**: When the target Gooey `movie_id` (e.g. `0x16DC10C6` for Blacktop Landing) is active in `[0x01378138]` / `[0x0137813C]`, `menu_hook_core` walks the `0xA87C0588` button slots, finds the slot whose text child (`0xE212C83A`, property `0x429EE6D1`) matches `insert_before_label_hash` (e.g. `0xCF347CC5` for `EXIT`), activates the next hidden slot (`0xB50DD1C5 = 1`), shifts the target slot down into it, and writes the custom label hash and `target_screen_id` (`0x575D501F`) into the vacated slot.
2. **Screen Resolution (`0x00B36C80` `LookupScreenDesc` 6-byte detour)**: Gooey handles Space, Enter, gamepad, and mouse clicks natively and resolves the target screen hash via `0x00B36C80`. The detour resolves registered custom `target_screen_id` hashes to their native settings screen descriptors, forces `PushScreen` (`[0x01378168] = 0x00B366A0`), and ensures Blacktop's shifted `EXIT` (`0xC2EE8EFB`) sets `[0x0134D524] = 1` so `0x00F6B348` exits cleanly to the Main Menu.
3. **Bypassing the Main Menu Flyout on `1` / `Num1` / `Esc`**:
   - On PC, pressing `1` is intercepted by the outer Main Menu flyout shortcut before `0x00580EA0` sees `msg 0x0A`, and leaving `0x00F92D78` runs `msg 0x05` (`0x00B36610`) which unloads the Gooey movie.
   - To return cleanly without showing the Main Menu flyout, `on_examples_screen_msg_c` polls `VK_1` (`0x31`), `VK_NUMPAD1` (`0x61`), and `VK_ESCAPE` (`0x1B`) on edge trigger:
     - **Gooey-launched `CONFIG` screens** call `OpenGooeyMovie` (`0x00B36B50(screen, movie_id, 0, 0xD946357B, 0x148)`) to transition directly back to the originating Gooey menu (e.g. Blacktop `1v1..5v5 / CONFIG / EXIT`).
     - **Pre-game / custom config screens (`open_config_screen_on`)** invoke `on_cancel` and call `pop_picker_to_parent(screen)` (`0x0056C2E0`), returning directly to the underlying screen (e.g. Blacktop player selection, retaining all selected players).
