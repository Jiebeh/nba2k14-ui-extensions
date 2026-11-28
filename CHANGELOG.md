# Changelog

All notable changes to **UI Extensions (`menu_hook_core.asi`)** will be documented in this file.

## [1.2.0] - 2026-11-28

### Added
- Runtime Gooey menu injection API (`nba2k14_menu_register_gooey_menu_item` FFI export & `MenuHook::add_gooey_menu_item` SDK method) for injecting custom buttons into native Gooey scenes (e.g. Blacktop landing `0x16DC10C6`) without modifying `.iff` files.
- Full controller/joystick support on custom and hook config screens via dynamic XInput (`XInputGetState` across slots 0–3: Start/A confirm, B cancel) with automatic `winmm.dll` `joyGetPosEx` fallback for DirectInput/USB joysticks.

### Fixed
- Pressing `1` / `Num1` / `Esc` inside Gooey-launched `CONFIG` screens now transitions cleanly back to the originating Gooey menu (`0x00B36B50`) instead of opening the Main Menu flyout.
- Cancelling custom config screens (`open_config_screen_on`) now calls `pop_one` (`0x0056C2E0`) directly instead of invoking settings-screen rebuild `0x0057F9C0(screen, 2)` on non-settings parent screens.

## [1.1.2] - 2026-11-28

### Fixed
- Hardened inline hook chaining at `0x00571B90` (settings rows) and `0x0065FEC0` (localization) to write minimal 5-byte `JMP` patches without trailing NOPs, preventing stack corruption when chaining with any third-party 5-byte inline hook whose trampoline resumes at `+5`.

## [1.1.1] - 2026-11-27

### Fixed
- Cooperative inline hook chaining at `0x0065FEC0` (localization) and `0x00571B90` (settings rows) so third-party UI mods (such as `FootlockerExt`) never get overwritten regardless of load order.
- Live-sync of stock Player Editor category descriptors (`0x010A95A8`) and preservation of existing `OPTIONS` (`0x00FB06D0`) / Player Editor (`0x010A96C0`) entries so third-party UI rows (such as `FootlockerExt`'s 7 Gear & Shoes rows) stay visible and intact.

## [1.1.0] - 2026-11-27

### Added
- `nba2k14_menu_update_choice_items` FFI export (and `MenuHook::update_choice_items` SDK method) for updating choice selector items dynamically at runtime.
- `nba2k14_menu_register_screen_open_callback` FFI export (and `MenuHook::on_screen_open` SDK method) to notify hooks whenever a custom or hook settings screen opens.

## [1.0.0] - 2026-11-27

### Added
- Native `OPTIONS → HOOKS` flyout hub with `CONFIG` on top and `ABOUT` at the bottom.
- In-game `ABOUT` modal with version footer and `Changelog` / `Done` buttons.
- Native VCUI controls: toggles, progress-bar sliders, left/right choice selectors, section headers, clickable option pickers, on-screen keyboard input, and stacked multi-button modals.
- Player Editor custom sub-category injection with live enable/disable and INI persistence (`menu_hook_core.ini`).
- Centralized collision-free ID allocator (`ABI v4`) for screens, options, choice items, modals, and hook menus.
- Rust client library (`nba-menu-hook-sdk`) and C-ABI exports for third-party `.asi` plugins.
