import Foundation
import CVeilCore

enum VeilMode: String, Codable, CaseIterable, Identifiable {
    case pureBlack = "pure_black"
    case stealth = "stealth"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .pureBlack: return L10n.tr("全黑息屏", "Pure Black")
        case .stealth: return L10n.tr("伪装屏保", "Stealth Screensaver")
        }
    }

    var shortDescription: String {
        switch self {
        case .pureBlack:
            return L10n.tr(
                "屏幕像关机一样全黑，AI 和远程软件照常看清并操作。",
                "Display looks completely off while AI Agents and remote tools keep seeing and controlling your desktop."
            )
        case .stealth:
            return L10n.tr(
                "显示壁纸、时钟或纯色待机画面，鼠键穿透不干扰后台任务（macOS 15+ 需自动截图请用全黑息屏）。",
                "Shows a wallpaper, clock, or solid color with click/key pass-through (on macOS 15+, use Pure Black for automated screenshots)."
            )
        }
    }

    var subtitle: String {
        shortDescription
    }

    var systemImage: String {
        switch self {
        case .pureBlack: return "moon.fill"
        case .stealth: return "photo.on.rectangle.angled"
        }
    }
}

enum StealthStyle: String, Codable, CaseIterable, Identifiable {
    case wallpaper = "wallpaper"
    case clock = "clock"
    case solidColor = "solid_color"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .wallpaper: return L10n.tr("自定义壁纸", "Wallpaper")
        case .clock: return L10n.tr("极简时钟", "Minimal Clock")
        case .solidColor: return L10n.tr("纯色背景", "Solid Color")
        }
    }
}

enum WallpaperFit: String, Codable, CaseIterable, Identifiable {
    case fill = "fill"
    case fit = "fit"
    case center = "center"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .fill: return L10n.tr("铺满屏幕", "Fill Screen")
        case .fit: return L10n.tr("完整显示", "Fit")
        case .center: return L10n.tr("原始大小", "Original Size")
        }
    }
}

enum WakeMode: String, Codable, CaseIterable, Identifiable {
    case specificKey = "specific_key"
    case anyPhysicalKey = "any_physical_key"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .specificKey: return L10n.tr("仅按快捷键亮屏", "Hotkey Only")
        case .anyPhysicalKey: return L10n.tr("敲任意键亮屏", "Any Physical Key")
        }
    }

    var subtitle: String {
        switch self {
        case .specificKey:
            return L10n.tr(
                "最省心且无需额外权限。AI 自动打字或旁人误碰键盘都不会亮屏，只有按快捷键才会恢复。",
                "Zero extra permissions required. Neither AI typing nor accidental bumps wake the screen—only your shortcut does."
            )
        case .anyPhysicalKey:
            return L10n.tr(
                "敲一下键盘就能立刻亮屏；自动识别真人和 AI，不会因 AI 自动输入而误亮屏。",
                "Press any physical key to wake instantly. Automatically filters out synthetic keystrokes injected by AI Agents."
            )
        }
    }

    var systemImage: String {
        switch self {
        case .specificKey: return "command"
        case .anyPhysicalKey: return "keyboard"
        }
    }
}

enum DisplayScope: String, Codable, CaseIterable, Identifiable {
    case all = "all"
    case selected = "selected"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .all: return L10n.tr("全部屏幕", "All Displays")
        case .selected: return L10n.tr("仅选中的屏幕", "Selected Displays")
        }
    }
}

struct HotkeySpec: Codable, Equatable {
    var keyCode: UInt32
    var modifiers: UInt32
    var label: String

    static let modMeta: UInt32  = 1 << 0
    static let modAlt: UInt32   = 1 << 1
    static let modCtrl: UInt32  = 1 << 2
    static let modShift: UInt32 = 1 << 3

    enum CodingKeys: String, CodingKey {
        case keyCode = "key_code"
        case modifiers
        case label
    }

    static let defaultToggle = HotkeySpec(
        keyCode: 11, // kVK_ANSI_B
        modifiers: modCtrl | modAlt | modMeta,
        label: "⌃⌥⌘B"
    )

    static let defaultWake = HotkeySpec(
        keyCode: 53, // kVK_Escape
        modifiers: modCtrl | modAlt | modMeta,
        label: "⌃⌥⌘⎋"
    )
}

struct VeilConfig: Codable, Equatable {
    var version: UInt32 = 1
    var mode: VeilMode = .pureBlack
    var displayScope: DisplayScope = .all
    var selectedDisplayIds: [String] = []
    var toggleHotkey: HotkeySpec = .defaultToggle
    var wakeMode: WakeMode = .specificKey
    var useSeparateWakeHotkey: Bool = false
    var wakeHotkey: HotkeySpec = .defaultWake
    var ignoreInjectedInput: Bool = true
    var ddcDimBacklight: Bool = true
    var stealthStyle: StealthStyle = .wallpaper
    var stealthWallpaperPath: String = ""
    var stealthWallpaperFit: WallpaperFit = .fill
    var stealthSolidColor: String = "#090B10"
    var stealthDimOpacity: Double = 0.15
    var stealthShowClock: Bool = true
    var stealthCaption: String = ""
    var fadeDurationMs: UInt32 = 180

    enum CodingKeys: String, CodingKey {
        case version
        case mode
        case displayScope = "display_scope"
        case selectedDisplayIds = "selected_display_ids"
        case toggleHotkey = "toggle_hotkey"
        case wakeMode = "wake_mode"
        case useSeparateWakeHotkey = "use_separate_wake_hotkey"
        case wakeHotkey = "wake_hotkey"
        case ignoreInjectedInput = "ignore_injected_input"
        case ddcDimBacklight = "ddc_dim_backlight"
        case stealthStyle = "stealth_style"
        case stealthWallpaperPath = "stealth_wallpaper_path"
        case stealthWallpaperFit = "stealth_wallpaper_fit"
        case stealthSolidColor = "stealth_solid_color"
        case stealthDimOpacity = "stealth_dim_opacity"
        case stealthShowClock = "stealth_show_clock"
        case stealthCaption = "stealth_caption"
        case fadeDurationMs = "fade_duration_ms"
    }

    func shouldVeil(displayID: String) -> Bool {
        switch displayScope {
        case .all:
            return true
        case .selected:
            return selectedDisplayIds.contains(displayID)
        }
    }
}

final class CoreBridge {
    private let handle: OpaquePointer

    init() {
        guard let ptr = veil_create() else {
            fatalError("Failed to initialize veil_core")
        }
        self.handle = ptr
    }

    deinit {
        veil_destroy(handle)
    }

    var runtimePath: String {
        readOwnedString(veil_get_runtime_path(handle)) ?? ""
    }

    var configPath: String {
        readOwnedString(veil_get_config_path(handle)) ?? ""
    }

    var isActive: Bool {
        get { veil_is_active(handle) }
        set { veil_set_active(handle, newValue) }
    }

    var hasPendingRecovery: Bool {
        veil_has_pending_recovery(handle)
    }

    func loadConfig() -> VeilConfig {
        guard let json = readOwnedString(veil_get_config_json(handle)),
              let data = json.data(using: .utf8),
              let decoded = try? JSONDecoder().decode(VeilConfig.self, from: data)
        else {
            return VeilConfig()
        }
        return decoded
    }

    @discardableResult
    func saveConfig(_ config: VeilConfig) -> Bool {
        let encoder = JSONEncoder()
        guard let data = try? encoder.encode(config),
              let json = String(data: data, encoding: .utf8)
        else {
            return false
        }
        return json.withCString { cstr in
            veil_set_config_json(handle, cstr)
        }
    }

    @discardableResult
    func writeRuntimeState(
        active: Bool,
        mode: VeilMode,
        displayIDs: [UInt32],
        overlayWindowIDs: [UInt32]
    ) -> Bool {
        mode.rawValue.withCString { modeCStr in
            displayIDs.withUnsafeBufferPointer { dBuf in
                overlayWindowIDs.withUnsafeBufferPointer { wBuf in
                    veil_write_runtime_state(
                        handle,
                        active,
                        modeCStr,
                        dBuf.baseAddress,
                        dBuf.count,
                        wBuf.baseAddress,
                        wBuf.count
                    )
                }
            }
        }
    }

    @discardableResult
    func markRecoveryActive(displayIDs: [UInt32]) -> Bool {
        displayIDs.withUnsafeBufferPointer { buf in
            veil_mark_recovery_active(handle, buf.baseAddress, buf.count)
        }
    }

    @discardableResult
    func clearRecovery() -> Bool {
        veil_clear_recovery(handle)
    }

    func registerEscapePress(nowMs: UInt64) -> Bool {
        veil_register_escape_press(handle, nowMs)
    }

    func resetEscapeCounter() {
        veil_reset_escape_counter(handle)
    }

    private func readOwnedString(_ ptr: UnsafeMutablePointer<CChar>?) -> String? {
        guard let ptr else { return nil }
        defer { veil_string_free(ptr) }
        return String(cString: ptr)
    }
}
