# Wartales-HideUI

Runtime UI hide/show toggle and screenshot camera controls for Wartales.

This is the extended fork maintained by [tozai98](https://github.com/tozai98), based on the original [Wartales-HideUI by toastr85](https://github.com/toastr85/Wartales-HideUI).

This project provides a single `dinput8.dll` drop-in for Wartales that adds an
hotkey to hide the normal UI in-game and on the title screen.

![HideUI in action](docs/hideui-demo.jpg)

## What It Does

- hooks `Game.update` on the game thread
- toggles the live prefs the game already uses:
  - `PREFS.noUi`
  - `PREFS.noHuds`
  - `PREFS.noUnitHuds`
- adds a narrow cleanup pass for leftovers that do not honor those prefs
- hides the current dialogue window when it is an active `ui.win.Dialog`
- hides known Camp/Tavern leftovers and scene `Exit` button remnants
- preserves normal interactable hover / `Left Alt` outlines while HideUI is active

## Controls

| Key | Action |
| --- | --- |
| F10 | Toggle UI in-game and on the title screen |
| F8 | Toggle Fog of War |
| Page Up / Down | Raise / lower camera |
| F2 | Toggle camera follow-player mode (freecam) |
| Numpad 1 / 3 | Rotate camera |
| Numpad 7 / 9 | Tilt camera |
| Numpad 2 / 4 / 6 / 8 | Move camera |
| Numpad + / - | Zoom |
| Numpad 0 | Stop camera travel without changing the current view |
| Numpad 5 | Restore the camera snapshot from when HideUI was enabled, including the original follow-player setting |

Camera controls are active while HideUI is enabled in the game world. Enable Num Lock if needed.

## Installation (Windows)

Download the extended ZIP from [Releases](https://github.com/tozai98/Wartales-HideUI/releases), close Wartales, back up any existing `dinput8.dll`, and extract the new DLL into the folder containing the game executable. Launch normally. Rust and Visual Studio are **not** required for players.

See [English installation instructions](Installation_EN.txt) or [Deutsche Installationsanleitung](Installation_DE.txt).

## Hotkey configuration

The first run creates `hideui.toml` next to `dinput8.dll`. Edit that file if
you want a different key.

Example:

```toml
hotkey = "F10"
```

**Important (Fardensa and later):** Rebind the game's Bug Report hotkey to a different key in the in-game controls settings to avoid a conflict with Photo Mode. Existing configurations are preserved; if you previously changed Photo Mode to F9, set `hotkey = "F10"` in `hideui.toml`.

Supported keys:

```text
F1-F24, A-Z, 0-9, Home, End, Insert, Delete, PageUp, PageDown, Space, Tab, Escape
```

## Workspace Layout

- `proxy-dinput8/`
  - single-DLL drop-in bootstrap with the runtime embedded
- `runtime/`
  - shared runtime logic
- `logs/`
  - runtime log output

## Build

```powershell
cargo build --release
```

Artifacts:

```text
target\release\dinput8.dll
```

## Usage

### Drop-In Route

Copy this file into the Wartales game folder:

```text
dinput8.dll
```

Then launch Wartales normally. The proxy `dinput8.dll` loads the real system
`dinput8.dll` and boots the embedded HideUI runtime from inside the same DLL.

Optional:

```text
hideui.toml
```

If `hideui.toml` is missing, it is created automatically next to `dinput8.dll`
on first run.

## Notes

- The drop-in route uses a `dinput8.dll` proxy bootstrap with the HideUI
  runtime embedded directly inside it.
- All HashLink access and visibility writes run from the real game thread.
- The previous `noUi` / `noHuds` / `noUnitHuds` values are restored when the
  UI is shown again.
- The cleanup pass is intentionally targeted. It does not try to recursively
  hide every live window or scene object, because that proved less stable.
- This is a work in progress, so not all UI is supported yet, especially DLC
  UI.

Logs:

```text
logs\wartales_hideui.log
```

## Development

Useful checks:

```powershell
cargo fmt --all
cargo clippy --release -- -D warnings
cargo build --release
```

## License

MIT. Original project copyright (c) 2026 toastr85. See [LICENSE](LICENSE). This fork is unofficial and not affiliated with Shiro Games.
