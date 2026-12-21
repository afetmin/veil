# Veil

极轻量、跨平台（macOS & Windows）的原生屏幕隐身与一键黑屏工具，专为 **AI Agent Computer Use / 自动化测试 / 远程操控防窥** 设计。

旁人看到的是**纯黑屏或自定义壁纸/时钟**，而 AI Agent 依然可以正常截屏、点击和输入；同时仅响应**真人物理按键**亮屏，彻底过滤 Agent 的模拟打字事件。

---

## 核心特性

1. **一键黑屏 / 恢复**
   * 全局自定义快捷键（macOS 默认 `⌃⌥⌘B`，Windows 默认 `Ctrl+Alt+Shift+B`）。
2. **多显示器精准选择**
   * 自动识别所有连接的显示器与相对拓扑位置，支持「全部屏幕」或点选任意单个/多个屏幕独立遮挡。
3. **仅键盘亮屏（不响应鼠标）+ 过滤 Agent 注入按键**
   * **仅指定快捷键亮屏**：零额外权限，按开关快捷键或专用亮屏快捷键恢复。
   * **按任意物理键亮屏**：
     * macOS 使用 `IOHIDManager` 直接监听物理键盘硬件设备，天然忽略 Agent 通过 `CGEventPost` 注入的虚拟按键。
     * Windows 使用 `WH_KEYBOARD_LL` 低级钩子严格过滤 `LLKHF_INJECTED` / `LLKHF_LOWER_IL_INJECTED`，天然忽略 Agent 通过 `SendInput` 注入的按键。
   * **防锁死兜底**：无论如何配置，连续按 3 次物理 `Esc` 强制恢复；硬件 Gamma/DDC 状态写入 `recovery.json`，进程异常退出重启自动恢复。
4. **双模式与极小包体**
   * 共享零依赖 Rust 核心（`veil-core`）+ 双端 100% 原生界面（零 Electron / 零 WebView / 零 Chromium）：
     * **macOS**：Swift + AppKit + SwiftUI + `libveil_core.a`，打包后 `.app` 仅约 **1~2 MB**。
     * **Windows**：纯 Rust + Win32 / GDI+ / DWM / DXVA2，单文件 `.exe` 仅约 **0.5~1 MB**。

---

## 双平台底层原理

| 平台 | 模式 | 实现机制 | Agent 截图 & 鼠键穿透 |
|---|---|---|---|
| **macOS** | **纯黑模式（Umbra 原理）** | `CGSetDisplayTransferByTable` 硬件 Gamma LUT 归零 + 可选内建背光归零 | **100% 零改造透明**（Scanout 阶段生效，位于所有截图/VNC API 之后，光标一并变黑） |
| **macOS** | **隐身模式（壁纸/时钟/纯色）** | 无边框穿透 `NSPanel`（`.nonactivatingPanel` + `ignoresMouseEvents = true` + `sharingType = .none`） | 鼠键 100% 穿透；实时写入 `CGWindowID` 至 `~/.config/veil/runtime.json` 供 macOS 15+ `ScreenCaptureKit` 排除 |
| **Windows** | **纯黑模式 / 隐身模式** | 无边框穿透置顶窗（`WS_EX_LAYERED \| WS_EX_TRANSPARENT \| WS_EX_NOACTIVATE \| WS_EX_TOPMOST`）+ `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` + GDI+ 渲染 + 可选 DXVA2 DDC 背光归零 | **纯黑与自定义壁纸均 100% 对截屏/远程隐身**，且 `SendInput` 鼠键穿透 |

---

## 目录结构

```text
veil/
├── Cargo.toml                  # Rust Workspace (opt-level="z", LTO, strip)
├── crates/
│   ├── veil-core/              # 共享 Rust 核心（配置、状态机、崩溃恢复、runtime.json、C-ABI）
│   └── veil-win/               # Windows 原生客户端（纯 Rust + Win32 / GDI+ / DWM / DXVA2）
├── macos/                      # macOS 原生客户端（SwiftPM + AppKit + SwiftUI）
├── scripts/
│   └── build-macos.sh          # 一键编译并打包 macOS arm64 / x64 .dmg
└── .github/workflows/build.yml # 自动构建并发布 macOS (arm64/x64 .dmg) 与 Windows (.exe)
```

---

## 构建方式

### macOS（需 Rust + Xcode / Swift 工具链，macOS 14+）

```bash
chmod +x scripts/build-macos.sh
./scripts/build-macos.sh
open dist/Veil.app
```

### Windows（需 Rust MSVC 工具链，Windows 10 2004+ / Windows 11）

```powershell
cargo build -p veil-win --release
.\target\release\veil.exe
```

### 运行单元测试

```bash
cargo test --workspace
```

---

## Agent 集成指南（macOS 15+ 隐身壁纸模式）

在 macOS 上：
* 使用 **纯黑模式** 时，任何 Agent 与远程软件都无需任何额外配置即可直接截取真实桌面。
* 使用 **隐身模式（自定义壁纸）** 时，因为 macOS 15+ 的 `ScreenCaptureKit` 会忽略旧的 `NSWindow.sharingType = .none`，Veil 会实时把当前遮罩窗口的 `CGWindowID` 导出到 `~/.config/veil/runtime.json`：

```json
{
  "active": true,
  "mode": "stealth",
  "overlay_window_ids": [4091, 4092],
  "pid": 12345,
  "updated_at_ms": 1766323200000,
  "veiled_display_ids": [1]
}
```

你的 Agent 截图模块只需在构造 `SCContentFilter` 时排除这些窗口 ID 即可穿透壁纸看到真实桌面：

```swift
// Swift ScreenCaptureKit 示例
let state = try JSONDecoder().decode(VeilRuntime.self, from: Data(contentsOf: runtimeURL))
let excluded = shareableContent.windows.filter { state.overlay_window_ids.contains($0.windowID) }
let filter = SCContentFilter(display: display, excludingWindows: excluded)
```
