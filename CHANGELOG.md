# Changelog

All notable changes to **UI Extensions (`menu_hook_core.asi`)** will be documented in this file.

## [1.0.0] - 2026-11-27

### Added
- Native `OPTIONS → HOOKS` flyout hub with `CONFIG` on top and `ABOUT` at the bottom.
- In-game `ABOUT` modal with version footer and `Changelog` / `Done` buttons.
- Native VCUI controls: toggles, progress-bar sliders, left/right choice selectors, section headers, clickable option pickers, on-screen keyboard input, and stacked multi-button modals.
- Player Editor custom sub-category injection with live enable/disable and INI persistence (`menu_hook_core.ini`).
- Centralized collision-free ID allocator (`ABI v4`) for screens, options, choice items, modals, and hook menus.
- Rust client library (`nba-menu-hook-sdk`) and C-ABI exports for third-party `.asi` plugins.
