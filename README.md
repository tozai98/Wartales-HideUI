# Wartales-HideUI

Runtime UI hide/show toggle for Wartales.

This project provides a single `dinput8.dll` drop-in for Wartales that adds an
in-game hotkey to hide the normal UI.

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

This is intended for local, offline single-player experimentation. It does not
modify `hlboot.dat` or permanently patch the game files.

## Hotkey

```text
F10
```

The first run creates `hideui.toml` next to `dinput8.dll`. Edit that file if
you want a different key.

Example:

```toml
hotkey = "F10"
```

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

MIT
