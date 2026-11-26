# Example Rust Plugin

Add `nba-menu-hook-sdk` to your plugin's `Cargo.toml`:

```toml
[dependencies]
nba-menu-hook-sdk = { path = "../../sdk/rust" }
```

Then register your menu from a background thread (or SLAM's `on_game_ready`):

```rust
use nba_menu_hook_sdk::{MenuHook, ScreenId};

pub fn init_menu() {
    let Ok(menu) = MenuHook::get() else { return };
    let cfg = menu.alloc_screen_id("example_mod", "config").unwrap_or(ScreenId::Custom(0x9000_0001));

    let scr = menu.screen(cfg);
    let _ = scr.add_header("EXAMPLE SETTINGS");
    let _ = scr.add_toggle("Enable Example", true, |_on| {});
    let _ = scr.add_slider("Intensity", 50, 0, 100, 5, |_val| {});
    let _ = scr.add_choice("Preset", &["Low", "Medium", "High"], 1, |_idx| {});

    menu.register_hook_menu_with_changelog(
        "EXAMPLE MOD",
        "Minimal example plugin built with UI Extensions SDK.",
        "EXAMPLE MOD\n\nA minimal plugin showing how to add native menus to NBA 2K14.",
        "1.0.0",
        "EXAMPLE MOD - CHANGELOG (v1.0.0)\n\n- Initial release.",
        cfg,
    );
}
```
