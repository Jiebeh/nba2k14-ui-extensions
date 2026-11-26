# NBA 2K14 UI Extensions — Plugin SDK (`ABI v4`)

This guide covers how to integrate your own Rust or C/C++ `.asi` plugin with `menu_hook_core.asi` using the **`nba-menu-hook-sdk`** Rust crate or raw C-ABI exports.

---

## Quick Start (Rust)

Add `nba-menu-hook-sdk` to your plugin's `Cargo.toml`:

```toml
[dependencies]
nba-menu-hook-sdk = { path = "../sdk/rust" }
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

For C and C++ plugins, drop [`sdk/c/ui_extensions.h`](sdk/c/ui_extensions.h) into your project and call `uiext_load(&api)` at runtime — no `.lib` import library required.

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
```
