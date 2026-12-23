# Veil

[English](./README.md) | **简体中文** | [在线互动演示](https://afetmin.github.io/veil/)

极轻量、跨平台（macOS & Windows）的原生屏幕隐身与一键黑屏工具，专为 **AI Agent Computer Use / 自动化测试 / 远程操控防窥** 设计。

旁人看到的是**纯黑屏或自定义壁纸/时钟**，而 AI Agent 依然可以正常截屏、点击和输入；同时仅响应**真人物理按键**亮屏，彻底过滤 Agent 的模拟打字事件。

---

## 下载安装

前往 [GitHub Releases](https://github.com/afetmin/veil/releases/latest) 下载对应系统的预编译安装包：

* **macOS（苹果芯片 / M 系列）**：下载 `Veil-macOS-Apple-Silicon.dmg`，双击打开并将 `Veil.app` 拖入 `Applications` 即可。
* **macOS（英特尔芯片 / Intel）**：下载 `Veil-macOS-Intel.dmg`，双击打开并将 `Veil.app` 拖入 `Applications` 即可。
* **Windows（64 位绿色版）**：下载 `Veil-Windows-x64.exe`，双击直接运行，无需安装。

### 首次运行提示（未公证 / 未签名开源版本）

当前预编译安装包尚未购买商业代码签名与 Apple 公证，首次打开可能触发系统安全拦截：

* **macOS（Gatekeeper 拦截）**：若提示“已损坏，无法打开”或“无法验证开发者”，将 `Veil.app` 拖入 `Applications` 后，在终端执行一次：
  ```bash
  xattr -cr /Applications/Veil.app
  ```
  （或在 **系统设置 → 隐私与安全性** 中点击 **仍要打开**。）
* **Windows（SmartScreen 提示）**：首次双击若出现“Windows 已保护你的电脑”，点击 **更多信息 → 仍要运行** 即可。

---

## 核心特性

1. **一键黑屏 / 恢复**
   * 全局自定义快捷键（macOS 默认 `⌃⌥⌘B`，Windows 默认 `Ctrl+Alt+Shift+B`），若快捷键被其他软件占用会自动提示。
2. **多显示器精准选择**
   * 自动识别所有连接的显示器与相对拓扑位置，支持「全部屏幕」或点选任意单个/多个屏幕独立遮挡。
3. **仅键盘亮屏（不响应鼠标）+ 过滤 Agent 注入按键**
   * **仅指定快捷键亮屏**：零额外权限，按开关快捷键或专用亮屏快捷键恢复。
   * **按任意物理键亮屏**：
     * macOS 使用 `IOHIDManager` 直接监听物理键盘硬件设备，天然忽略 Agent 通过 `CGEventPost` 注入的虚拟按键。
     * Windows 使用 `WH_KEYBOARD_LL` 低级钩子严格过滤 `LLKHF_INJECTED` / `LLKHF_LOWER_IL_INJECTED`，天然忽略 Agent 通过 `SendInput` 注入的按键。
   * **防锁死兜底**：
     * **macOS**：遮屏期间始终启用零权限紧急组合键 `⌃⌥⌘⎋` 强制亮屏（开启「输入监控」后同时支持连按 3 次物理 `Esc`）；系统锁屏、休眠或切换用户时自动亮屏；异常退出重启自动恢复硬件 Gamma 与背光亮度。
     * **Windows**：随时连按 3 次物理 `Esc` 强制恢复；系统休眠前自动亮屏；异常退出重启自动恢复 DDC/CI 显示器亮度。
4. **双模式、中英自适应与极小包体**
   * 共享零依赖 Rust 核心（`veil-core`）+ 双端 100% 原生界面（零 Electron / 零 WebView / 零 Chromium），随系统语言自动切换简体中文 / English：
     * **macOS**：Swift + AppKit + SwiftUI + `libveil_core.a`，打包后 `.app` 仅约 **1~2 MB**。
     * **Windows**：纯 Rust + Win32 / GDI+ / DWM / DXVA2，单文件 `.exe` 仅约 **0.5~1 MB**。

---

## 双平台底层原理

| 平台 | 模式 | 实现机制 | Agent 截图 & 鼠键穿透 |
|---|---|---|---|
| **macOS** | **纯黑模式** | 通过 `CGSetDisplayTransferByTable` 将显示器硬件 Gamma LUT 归零（可选同时通过 `DisplayServices` 将内建屏背光调至 0），不创建遮罩窗口 | **100% 零改造透明**（作用于硬件输出 Scanout 阶段，位于所有截图/VNC API 之后；物理屏幕含光标全黑，系统帧缓冲与 Agent 操控完全不受影响） |
| **macOS** | **隐身模式（壁纸/时钟/纯色）** | 无边框穿透 `NSPanel`（`.nonactivatingPanel` + `ignoresMouseEvents = true` + `sharingType = .none`） | 鼠键 100% 穿透；注意 macOS 15+ 的 `ScreenCaptureKit` 会忽略 `sharingType = .none`，需自动截屏请使用**纯黑模式** |
| **Windows** | **纯黑模式 / 隐身模式** | 无边框穿透置顶窗（`WS_EX_LAYERED \| WS_EX_TRANSPARENT \| WS_EX_NOACTIVATE \| WS_EX_TOPMOST`）+ `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` + GDI+ 渲染 + 可选 DXVA2 DDC 背光归零 | **纯黑与自定义壁纸均 100% 对截屏/远程隐身**（需 Windows 10 2004+ / Windows 11），且 `SendInput` 鼠键穿透 |

---

## 目录结构

```text
veil/
├── Cargo.toml                  # Rust Workspace (opt-level="z", LTO, strip)
├── LICENSE                     # MIT 开源协议
├── README.md                   # 英文 README
├── README_zh.md                # 简体中文 README
├── docs/                       # 交互式官网与在线黑屏模拟器（GitHub Pages）
├── crates/
│   ├── veil-core/              # 共享 Rust 核心（配置、状态机、崩溃恢复、C-ABI）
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

### 运行单元测试与代码检查

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

---

## 使用提示

* **macOS**：配合 AI Agent / Computer Use 或自动化截图测试时，请使用默认的**纯黑模式**（硬件 Gamma 归零，不创建遮罩窗口，所有截图与远程软件均可直接看到真实桌面）。在 macOS 15+ 上，**隐身模式（壁纸/时钟）**虽然支持鼠键穿透，但系统的 `ScreenCaptureKit` 会截到壁纸层。
* **Windows**：**纯黑模式**与**隐身模式**均通过 `WDA_EXCLUDEFROMCAPTURE` 对截屏和远程桌面原生隐身，两种模式都可直接配合 Agent 截图使用，无需任何额外配置。

---

## 开源协议

本项目基于 [MIT License](./LICENSE) 开源。
