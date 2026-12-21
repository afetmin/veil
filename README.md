# Veil

**English** | [简体中文](./README_zh.md)

An ultra-lightweight, cross-platform (macOS & Windows) native screen blackout and stealth privacy veil built for **AI Agent Computer Use, automated testing, and remote-control privacy**.

Bystanders see a **pure black screen or a custom wallpaper/clock**, while AI Agents can still capture screenshots, click, and type normally. Meanwhile, only **physical keyboard presses from a human** wake the screen—completely filtering out synthetic keystrokes injected by Agents.

---

## Download

Download prebuilt binaries from [GitHub Releases](https://github.com/afetmin/veil/releases/latest):

* **macOS (Apple Silicon / M-series)**: `Veil-macOS-Apple-Silicon.dmg` — open and drag `Veil.app` into `Applications`.
* **macOS (Intel)**: `Veil-macOS-Intel.dmg` — open and drag `Veil.app` into `Applications`.
* **Windows (64-bit portable)**: `Veil-Windows-x64.exe` — run directly, no installation required.

---

## Core Features

1. **One-Key Blackout / Restore**
   * Global customizable hotkey (macOS default: `⌃⌥⌘B`, Windows default: `Ctrl+Alt+Shift+B`).
2. **Per-Display Selection**
   * Automatically detects all connected displays and their relative layout; shield all screens or pick any individual display(s) independently.
3. **Keyboard-Only Wake (Ignores Mouse) + Filters Agent-Injected Keys**
   * **Wake by Hotkey Only**: Zero extra permissions; restore using the toggle hotkey or a dedicated wake hotkey.
   * **Wake on Any Physical Key**:
     * **macOS** listens directly to physical keyboard hardware via `IOHIDManager`, naturally ignoring virtual keystrokes injected by Agents via `CGEventPost`.
     * **Windows** uses a `WH_KEYBOARD_LL` low-level hook that strictly filters out `LLKHF_INJECTED` and `LLKHF_LOWER_IL_INJECTED`, naturally ignoring keystrokes injected via `SendInput`.
   * **Anti-Lockout Safeguards**: Regardless of configuration, pressing the physical `Esc` key 3 times in a row forces an immediate restore; hardware Gamma/DDC state is persisted to `recovery.json` and automatically restored if the process exits unexpectedly.
4. **Dual Modes & Tiny Footprint**
   * Shared zero-dependency Rust core (`veil-core`) + 100% native UI on both platforms (no Electron, no WebView, no Chromium):
     * **macOS**: Swift + AppKit + SwiftUI + `libveil_core.a` — bundled `.app` is only **~1–2 MB**.
     * **Windows**: Pure Rust + Win32 / GDI+ / DWM / DXVA2 — single `.exe` is only **~0.5–1 MB**.

---

## How It Works Under the Hood

| Platform | Mode | Mechanism | Agent Capture & Input Pass-Through |
|---|---|---|---|
| **macOS** | **Pure Black Mode** | Zeroes out the display hardware Gamma LUT via `CGSetDisplayTransferByTable` (optionally also sets built-in display backlight to 0 via `DisplayServices`), without creating any overlay window | **100% zero-config transparent** (operates at the hardware scanout stage after all screen-capture / VNC APIs; the physical screen—including the cursor—is completely black while the framebuffer and Agent control remain untouched) |
| **macOS** | **Stealth Mode (Wallpaper / Clock / Solid Color)** | Borderless click-through `NSPanel` (`.nonactivatingPanel` + `ignoresMouseEvents = true` + `sharingType = .none`) | 100% mouse & keyboard pass-through; note that `ScreenCaptureKit` on macOS 15+ ignores `sharingType = .none`, so use **Pure Black Mode** when automated screenshots are needed |
| **Windows** | **Pure Black / Stealth Mode** | Borderless topmost click-through window (`WS_EX_LAYERED \| WS_EX_TRANSPARENT \| WS_EX_NOACTIVATE \| WS_EX_TOPMOST`) + `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` + GDI+ rendering + optional DXVA2 DDC backlight zeroing | **Both Pure Black and custom wallpaper modes are 100% invisible** to screen capture / remote desktop, with full `SendInput` mouse & keyboard pass-through |

---

## Project Structure

```text
veil/
├── Cargo.toml                  # Rust Workspace (opt-level="z", LTO, strip)
├── README.md                   # English README
├── README_zh.md                # Simplified Chinese README
├── crates/
│   ├── veil-core/              # Shared Rust core (config, state machine, crash recovery, C-ABI)
│   └── veil-win/               # Native Windows client (pure Rust + Win32 / GDI+ / DWM / DXVA2)
├── macos/                      # Native macOS client (SwiftPM + AppKit + SwiftUI)
├── scripts/
│   └── build-macos.sh          # One-command build & packaging for macOS arm64 / x64 .dmg
└── .github/workflows/build.yml # CI/CD for building & releasing macOS (arm64/x64 .dmg) & Windows (.exe)
```

---

## Building from Source

### macOS (requires Rust + Xcode / Swift toolchain, macOS 14+)

```bash
chmod +x scripts/build-macos.sh
./scripts/build-macos.sh
open dist/Veil.app
```

### Windows (requires Rust MSVC toolchain, Windows 10 2004+ / Windows 11)

```powershell
cargo build -p veil-win --release
.\target\release\veil.exe
```

### Run Unit Tests

```bash
cargo test --workspace
```

---

## Usage Tips

* **macOS**: When using Veil with AI Agents / Computer Use or automated screenshot testing, use the default **Pure Black Mode** (hardware Gamma zeroing with no overlay window—all screen-capture APIs and remote desktop tools see the real desktop directly). On macOS 15+, **Stealth Mode (Wallpaper / Clock)** still passes mouse and keyboard events through, but `ScreenCaptureKit` will capture the wallpaper layer.
* **Windows**: Both **Pure Black Mode** and **Stealth Mode** use `WDA_EXCLUDEFROMCAPTURE` to stay natively invisible to screen capture and remote desktop—either mode works out of the box with Agent screenshots with no extra configuration.
