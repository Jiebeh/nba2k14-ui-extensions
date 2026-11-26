# NBA 2K14 UI Extensions (`menu_hook_core.asi`)

A native x86 Rust `.asi` menu framework that extends NBA 2K14's built-in Visual Concepts UI (`VCUI`) menus so mods can add native settings screens, flyouts, Player Editor tabs, and modal dialogs without editing `.iff` files.

> Building a plugin that integrates with UI Extensions? See [SDK.md](SDK.md).  
> Release history: [CHANGELOG.md](CHANGELOG.md).

## Features

- **Native `OPTIONS → HOOKS` Hub:** Automatically groups UI Extensions and every registered `.asi` plugin under a single native flyout (`CONFIG` on top, `ABOUT` with version & `Changelog` button at the bottom).
- **Full Native Control Suite:** Supports ON/OFF toggles, 0–100 progress-bar sliders, left/right choice selectors, section headers, 2-line clickable option pickers, read-only rows, on-screen keyboard input, and stacked multi-button modals.
- **Player Editor Integration:** Lets hooks inject custom tabs directly inside Player Editor (`< VITALS ... >`), with live 3D preview refresh and automatic category/row restoration when returning from pickers.
- **Zero `.iff` Localization Edits:** Intercepts `VCLOCALIZE` (`0x0065FEC0`) at runtime to serve custom UTF-16 strings for labels, choices, descriptions, and modals.
- **Collision-Free ID System (ABI v4):** Centralizes screen, option, choice, modal, and hook-menu IDs in non-overlapping namespaces (`0x9000_0000+`..`0xD000_0000+`) so multiple `.asi` plugins never overwrite each other.
- **Live Configuration Persistence:** Saves UI Extensions settings to `menu_hook_core.ini` with a native YES/NO save prompt.

## Installation

Works with both **[SLAM](https://github.com/Dokitooo/SLAM)** and standalone `dinput8.dll` ASI loaders.

### Option A — SLAM (Recommended)

```text
NBA 2K14/
├── nba2k14.exe
├── dinput8.dll                  (SLAM)
└── SLAM/
    └── menu_hook_core/
        ├── menu_hook_core.asi
        └── menu_hook_core.ini   (created/updated automatically)
```

### Option B — Standalone ASI Loader (`scripts/`)

```text
NBA 2K14/
├── nba2k14.exe
├── dinput8.dll
└── scripts/
    └── menu_hook_core/
        ├── menu_hook_core.asi
        └── menu_hook_core.ini   (created/updated automatically)
```

## In-Game Navigation

Open **`OPTIONS → HOOKS → UI EXTENSIONS`**:

- **`CONFIG`** — Toggle Player Editor `HOOK EXTENSIONS` and save to `menu_hook_core.ini`.
- **`EXAMPLES`** — Interactive showcase of native controls (`ALL CONTROLS`, `PROGRESS BARS & METERS`, `SELECTORS & TOGGLES`, `OPTION PICKERS`, `MODALS & WIZARDS`).
- **`DOCUMENTATION`** — Built-in 3-page 2-column reference screen.
- **`ABOUT`** — Displays the plugin overview, current version (`1.0.0`), and a **`Changelog`** button.

## Configuration (`menu_hook_core.ini`)

```ini
[UIExtensions]
EnablePlayerEditorHookExtensions=false
```

Changes made in **`UI EXTENSIONS → CONFIG`** are staged in memory and written immediately on confirmation.

## Logs

Runtime diagnostics are written to `menu_hook_core.log` inside the mod's own folder (`SLAM/menu_hook_core/menu_hook_core.log` or `scripts/menu_hook_core/menu_hook_core.log`).

## Repository Layout

```text
nba2k14-ui-extensions/
├── crates/
│   ├── core/          # menu_hook_core.asi (VCUI hooks, registry, modals, Player Editor)
│   └── win32-ffi/     # Minimal Win32 + SLAM SDK v1 FFI bridge (zero crates.io deps)
├── sdk/
│   ├── rust/          # Zero-dependency Rust plugin SDK (nba-menu-hook-sdk)
│   └── c/             # Single-header C/C++ SDK (ui_extensions.h)
├── examples/          # Minimal Rust and C/C++ plugin templates
├── scripts/           # PowerShell build & release packaging scripts
└── third_party/       # Third-party ABI attributions (SLAM BSD-2-Clause)
```

## Building from Source

Requires Rust (`i686-pc-windows-msvc` target) and Visual Studio Build Tools (x86 C++ toolset). Zero external crates.io dependencies — builds offline out of the box.

```powershell
# Add the 32-bit Windows target once:
rustup target add i686-pc-windows-msvc

# Build menu_hook_core.asi:
.\scripts\build.ps1
```

To package a release ZIP into `dist/`:

```powershell
.\scripts\package_release.ps1
```

## License

Released under the [MIT License](LICENSE).
