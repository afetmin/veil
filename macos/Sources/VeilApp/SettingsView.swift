import AppKit
import SwiftUI
import UniformTypeIdentifiers

// MARK: - Settings Tabs

enum SettingsSection: String, CaseIterable, Identifiable {
    case mode = "mode"
    case displays = "displays"
    case stealth = "stealth"
    case wake = "wake"

    var id: Self { self }

    var title: String {
        switch self {
        case .mode: return L10n.tr("遮屏方式", "Mode")
        case .displays: return L10n.tr("选择屏幕", "Displays")
        case .stealth: return L10n.tr("伪装画面", "Stealth Look")
        case .wake: return L10n.tr("恢复与安全", "Wake & Safety")
        }
    }

    var systemImage: String {
        switch self {
        case .mode: return "moon.stars"
        case .displays: return "display.2"
        case .stealth: return "photo.on.rectangle.angled"
        case .wake: return "lock.shield"
        }
    }
}

// MARK: - Shared Navigation State

@MainActor
final class SettingsNavigation: ObservableObject {
    static let shared = SettingsNavigation()

    @Published var selectedTab: SettingsSection? = .mode

    private init() {}
}

// MARK: - App Version Helper

private enum AppVersion {
    static let displayString: String = {
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0.1.2"
        return "Veil \(version)"
    }()
}

// MARK: - Root Settings View

struct SettingsView: View {
    @ObservedObject var controller: VeilController
    @ObservedObject var displayManager: DisplayManager
    @ObservedObject private var navigation = SettingsNavigation.shared

    @State private var navigationHistory: [SettingsSection] = [.mode]
    @State private var historyIndex = 0
    @State private var isHistoryNavigation = false

    private var activeTab: SettingsSection {
        navigation.selectedTab ?? .mode
    }

    var body: some View {
        NavigationSplitView(columnVisibility: .constant(.all)) {
            SettingsSidebarView(selectedTab: $navigation.selectedTab)
                .frame(width: 196)
                .navigationSplitViewColumnWidth(min: 196, ideal: 196, max: 196)
                .toolbar(removing: .sidebarToggle)
        } detail: {
            Group {
                switch activeTab {
                case .mode:
                    ModeSettingsPane(
                        controller: controller,
                        onOpenStealthAppearance: {
                            navigation.selectedTab = .stealth
                        }
                    )
                case .displays:
                    DisplaysSettingsPane(
                        controller: controller,
                        displayManager: displayManager
                    )
                case .stealth:
                    StealthAppearancePane(controller: controller)
                case .wake:
                    WakeAndSafetyPane(controller: controller)
                }
            }
            .navigationTitle(activeTab.title)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .navigationTitle(L10n.tr("Veil 设置", "Veil Settings"))
        .navigationSplitViewStyle(.balanced)
        .frame(minWidth: 660, minHeight: 500)
        .toolbar {
            ToolbarItemGroup(placement: .navigation) {
                Button {
                    goBack()
                } label: {
                    Image(systemName: "chevron.left")
                }
                .disabled(!canGoBack)
                .help(L10n.tr("返回上一页", "Back"))

                Button {
                    goForward()
                } label: {
                    Image(systemName: "chevron.right")
                }
                .disabled(!canGoForward)
                .help(L10n.tr("前进到下一页", "Forward"))
            }
        }
        .onChange(of: navigation.selectedTab) { _, _ in
            recordNavigation()
        }
        .onAppear {
            controller.refreshPermissions()
        }
    }

    // MARK: - Navigation History

    private var canGoBack: Bool {
        historyIndex > 0
    }

    private var canGoForward: Bool {
        historyIndex < navigationHistory.count - 1
    }

    private func goBack() {
        guard canGoBack else { return }
        isHistoryNavigation = true
        historyIndex -= 1
        navigation.selectedTab = navigationHistory[historyIndex]
        DispatchQueue.main.async { isHistoryNavigation = false }
    }

    private func goForward() {
        guard canGoForward else { return }
        isHistoryNavigation = true
        historyIndex += 1
        navigation.selectedTab = navigationHistory[historyIndex]
        DispatchQueue.main.async { isHistoryNavigation = false }
    }

    private func recordNavigation() {
        guard !isHistoryNavigation else { return }
        guard let tab = navigation.selectedTab else { return }
        if navigationHistory.last == tab { return }
        if historyIndex < navigationHistory.count - 1 {
            navigationHistory = Array(navigationHistory.prefix(historyIndex + 1))
        }
        navigationHistory.append(tab)
        historyIndex = navigationHistory.count - 1
    }
}

// MARK: - Sidebar

private struct SettingsSidebarView: View {
    @Binding var selectedTab: SettingsSection?

    var body: some View {
        List(selection: $selectedTab) {
            ForEach(SettingsSection.allCases) { tab in
                Label {
                    Text(tab.title)
                } icon: {
                    Image(systemName: tab.systemImage)
                }
                .foregroundStyle(.primary)
                .tag(tab)
            }

            Text(AppVersion.displayString)
                .font(.footnote)
                .foregroundStyle(.tertiary)
                .fontDesign(.monospaced)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 6)
                .padding(.vertical, 8)
                .listRowSeparator(.hidden)
                .listRowInsets(EdgeInsets(top: 12, leading: 0, bottom: 6, trailing: 0))
        }
        .listStyle(.sidebar)
        .scrollEdgeEffectStyleSoftIfAvailable()
        .navigationTitle(L10n.tr("Veil 设置", "Veil Settings"))
    }
}

// MARK: - Pane 1: 遮屏方式 (Mode & General)

private struct ModeSettingsPane: View {
    @ObservedObject var controller: VeilController
    let onOpenStealthAppearance: () -> Void

    var body: some View {
        Form {
            Section {
                VStack(spacing: 10) {
                    OptionCardRow(
                        icon: VeilMode.pureBlack.systemImage,
                        title: VeilMode.pureBlack.title,
                        badge: L10n.tr("推荐", "Recommended"),
                        description: VeilMode.pureBlack.shortDescription,
                        isSelected: controller.config.mode == .pureBlack
                    ) {
                        withAnimation(.easeInOut(duration: 0.16)) {
                            controller.updateConfig { $0.mode = .pureBlack }
                        }
                    }

                    OptionCardRow(
                        icon: VeilMode.stealth.systemImage,
                        title: VeilMode.stealth.title,
                        badge: nil,
                        description: VeilMode.stealth.shortDescription,
                        isSelected: controller.config.mode == .stealth
                    ) {
                        withAnimation(.easeInOut(duration: 0.16)) {
                            controller.updateConfig { $0.mode = .stealth }
                        }
                    }
                }
                .padding(.vertical, 2)

                if controller.config.mode == .pureBlack {
                    Toggle(isOn: Binding(
                        get: { controller.config.ddcDimBacklight },
                        set: { v in controller.updateConfig { $0.ddcDimBacklight = v } }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.tr("同步关闭内建屏背光", "Dim Built-in Backlight to Zero"))
                            Text(L10n.tr(
                                "防止内建屏发灰漏光，彻底纯黑；恢复亮屏时自动还原原本亮度（外接第三方屏通过 Gamma 归零实现纯黑）。",
                                "Eliminates LCD backlight glow on Apple built-in/Apple displays and restores prior brightness on wake."
                            ))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)
                } else {
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.tr("伪装画面样式", "Stealth Appearance"))
                            Text(stealthSummaryText)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button(L10n.tr("去自定义…", "Customize…")) {
                            onOpenStealthAppearance()
                        }
                        .controlSize(.small)
                    }
                }
            } header: {
                Text(L10n.tr("开启遮屏后的显示效果", "Blackout Appearance"))
            }

            Section {
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 10) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.tr("一键开启 / 恢复快捷键", "Toggle Shortcut"))
                            Text(L10n.tr("任何时候按下即可遮屏，再按一次立即恢复。", "Press anywhere to black out or restore."))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        if controller.config.toggleHotkey != .defaultToggle {
                            Button {
                                controller.updateConfig { $0.toggleHotkey = .defaultToggle }
                            } label: {
                                Image(systemName: "arrow.counterclockwise")
                                    .font(.system(size: 11, weight: .medium))
                            }
                            .buttonStyle(.borderless)
                            .foregroundStyle(.secondary)
                            .help(L10n.tr("恢复默认快捷键 \(HotkeySpec.defaultToggle.label)", "Reset to \(HotkeySpec.defaultToggle.label)"))
                        }
                        HotkeyRecorderView(
                            hotkey: controller.config.toggleHotkey,
                            onRecordingChange: { controller.setHotkeysSuspended($0) }
                        ) { next in
                            controller.updateConfig { $0.toggleHotkey = next }
                        }
                    }

                    if controller.toggleHotkeyConflict {
                        Label(
                            L10n.tr(
                                "快捷键 \(controller.config.toggleHotkey.label) 已被系统或其他应用占用，请更换一个组合键。",
                                "Shortcut \(controller.config.toggleHotkey.label) is already in use by macOS or another app. Please choose another."
                            ),
                            systemImage: "exclamationmark.triangle.fill"
                        )
                        .font(.caption)
                        .foregroundStyle(.orange)
                    }
                }
            } header: {
                Text(L10n.tr("快捷开关", "Global Shortcut"))
            }

            Section {
                Toggle(isOn: Binding(
                    get: { controller.launchAtLogin },
                    set: { controller.setLaunchAtLogin($0) }
                )) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(L10n.tr("开机自动启动", "Launch at Login"))
                        Text(L10n.tr("登录电脑后自动在顶部菜单栏待命，方便随时使用。", "Start Veil automatically in the menu bar when you sign in."))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                .toggleStyle(.switch)
            } header: {
                Text(L10n.tr("通用", "General"))
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .contentMargins(.top, 8, for: .scrollContent)
    }

    private var stealthSummaryText: String {
        let style = controller.config.stealthStyle.title
        let clockState = (controller.config.stealthStyle == .clock || controller.config.stealthShowClock)
            ? L10n.tr("显示时间", "Clock On")
            : L10n.tr("不显示时间", "Clock Off")
        return L10n.tr("当前：\(style) · \(clockState)", "Current: \(style) · \(clockState)")
    }
}

// MARK: - Pane 2: 选择屏幕 (Displays)

private struct DisplaysSettingsPane: View {
    @ObservedObject var controller: VeilController
    @ObservedObject var displayManager: DisplayManager

    private var targetCount: Int {
        displayManager.targetDisplays(for: controller.config).count
    }

    var body: some View {
        Form {
            Section {
                Picker(L10n.tr("遮挡范围", "Scope"), selection: Binding(
                    get: { controller.config.displayScope },
                    set: { scope in
                        controller.updateConfig { cfg in
                            cfg.displayScope = scope
                            if scope == .selected && cfg.selectedDisplayIds.isEmpty {
                                cfg.selectedDisplayIds = displayManager.displays.map { $0.id }
                            }
                        }
                    }
                )) {
                    ForEach(DisplayScope.allCases) { scope in
                        Text(scope.title).tag(scope)
                    }
                }
                .pickerStyle(.segmented)

                DisplayArrangementView(
                    displays: displayManager.displays,
                    config: controller.config,
                    compact: false,
                    onToggleDisplay: { id in
                        controller.toggleDisplaySelection(id)
                    }
                )
                .padding(.vertical, 4)

                HStack(spacing: 6) {
                    Image(systemName: "hand.tap")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    Text(arrangementHintText)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            } header: {
                HStack {
                    Text(L10n.tr("屏幕排布预览", "Display Arrangement"))
                    Spacer()
                    Text(L10n.tr(
                        "将遮挡 \(targetCount) / \(displayManager.displays.count) 块屏幕",
                        "Veiling \(targetCount) / \(displayManager.displays.count) display(s)"
                    ))
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .textCase(nil)
                }
            }

            Section {
                ForEach(displayManager.displays) { display in
                    let checked = controller.config.shouldVeil(displayID: display.id)
                    let isOnlyRemaining = checked && targetCount <= 1

                    HStack(spacing: 12) {
                        ZStack {
                            RoundedRectangle(cornerRadius: 7, style: .continuous)
                                .fill(checked ? Color.accentColor.opacity(0.14) : Color.primary.opacity(0.06))
                                .frame(width: 30, height: 30)
                            Image(systemName: display.isBuiltIn ? "laptopcomputer" : "display")
                                .font(.system(size: 13, weight: .medium))
                                .foregroundStyle(checked ? Color.accentColor : .secondary)
                        }

                        VStack(alignment: .leading, spacing: 2) {
                            HStack(spacing: 6) {
                                Text(display.name)
                                    .fontWeight(.medium)
                                if display.isMain {
                                    Text(L10n.tr("主屏", "Main"))
                                        .font(.caption2.weight(.medium))
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 1)
                                        .background(Capsule().fill(Color.accentColor.opacity(0.14)))
                                        .foregroundStyle(Color.accentColor)
                                }
                            }
                            Text(
                                "\(display.resolutionLabel) · "
                                    + (checked ? L10n.tr("开启时遮挡", "Veiled when active") : L10n.tr("保持正常显示", "Stays visible"))
                            )
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        }

                        Spacer()

                        Toggle("", isOn: Binding(
                            get: { checked },
                            set: { _ in controller.toggleDisplaySelection(display.id) }
                        ))
                        .labelsHidden()
                        .toggleStyle(.switch)
                        .disabled(isOnlyRemaining)
                        .help(
                            isOnlyRemaining
                                ? L10n.tr("至少需保留 1 块遮挡屏幕", "Keep at least 1 display selected")
                                : L10n.tr("切换是否遮挡此屏幕", "Toggle veiling for this display")
                        )
                    }
                    .padding(.vertical, 2)
                }
            } header: {
                Text(L10n.tr("已连接的显示器（\(displayManager.displays.count)）", "Connected Displays (\(displayManager.displays.count))"))
            } footer: {
                if displayManager.displays.count <= 1 {
                    Text(L10n.tr(
                        "当前仅连接 1 块屏幕；接入外接显示器后，可在这里自由选择只遮挡其中某几块。",
                        "Only 1 display is currently connected. Connect an external monitor to pick displays individually."
                    ))
                }
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .contentMargins(.top, 8, for: .scrollContent)
    }

    private var arrangementHintText: String {
        if displayManager.displays.count <= 1 {
            return L10n.tr("单屏状态下将默认遮挡当前屏幕。", "Single display will be veiled by default.")
        }
        return L10n.tr("直接点击上方示意图中的任意屏幕，即可切换是否遮挡。", "Click any display in the map above to toggle it.")
    }
}

// MARK: - Pane 3: 伪装画面 (Stealth Appearance)

private struct StealthAppearancePane: View {
    @ObservedObject var controller: VeilController

    @State private var cachedPreviewPath: String = ""
    @State private var cachedPreviewImage: NSImage?

    private let colorPresets: [(hex: String, name: String)] = [
        ("#090B10", L10n.tr("黑曜石", "Obsidian")),
        ("#000000", L10n.tr("纯黑", "Pure Black")),
        ("#101828", L10n.tr("午夜蓝", "Midnight Blue")),
        ("#161B22", L10n.tr("石墨灰", "Graphite")),
        ("#141D1B", L10n.tr("深松绿", "Deep Pine")),
        ("#1D1528", L10n.tr("暮光紫", "Twilight"))
    ]

    var body: some View {
        Form {
            if controller.config.mode != .stealth {
                Section {
                    HStack(spacing: 12) {
                        Image(systemName: "info.circle.fill")
                            .font(.system(size: 16))
                            .foregroundStyle(.orange)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.tr("当前使用的是「全黑息屏」", "Currently using Pure Black mode"))
                                .font(.callout.weight(.medium))
                            Text(L10n.tr("本页的画面设置仅在「伪装屏保」模式下生效。", "These appearance settings apply only in Stealth Screensaver mode."))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button(L10n.tr("切换为伪装屏保", "Switch to Stealth")) {
                            withAnimation(.easeInOut(duration: 0.16)) {
                                controller.updateConfig { $0.mode = .stealth }
                            }
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.small)
                    }
                    .padding(.vertical, 2)
                }
            }

            Section {
                ZStack(alignment: .bottomTrailing) {
                    GeometryReader { geo in
                        let virtualWidth: CGFloat = 1280
                        let scale = max(0.1, geo.size.width / virtualWidth)
                        let virtualHeight = geo.size.height / scale

                        StealthCanvasView(
                            config: controller.config,
                            wallpaperImage: cachedPreviewImage
                        )
                        .frame(width: virtualWidth, height: virtualHeight)
                        .scaleEffect(scale, anchor: .topLeading)
                        .frame(width: geo.size.width, height: geo.size.height, alignment: .topLeading)
                        .clipped()
                    }
                    .frame(maxWidth: .infinity)
                    .frame(height: 176)
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .strokeBorder(Color.primary.opacity(0.14), lineWidth: 1)
                    )

                    if controller.config.stealthStyle == .wallpaper {
                        Label(L10n.tr("拖入图片即可更换壁纸", "Drop an image to set wallpaper"), systemImage: "photo.badge.plus")
                            .font(.system(size: 10.5, weight: .medium))
                            .foregroundStyle(.white.opacity(0.88))
                            .padding(.horizontal, 9)
                            .padding(.vertical, 4)
                            .background(.black.opacity(0.48), in: Capsule())
                            .overlay(
                                Capsule().strokeBorder(.white.opacity(0.16), lineWidth: 0.75)
                            )
                            .padding(10)
                    }
                }
                .dropDestination(for: URL.self) { urls, _ in
                    guard let first = urls.first, first.isFileURL else { return false }
                    guard let type = UTType(filenameExtension: first.pathExtension),
                          type.conforms(to: .image),
                          NSImage(contentsOf: first) != nil
                    else {
                        NSSound.beep()
                        return false
                    }
                    controller.updateConfig {
                        $0.stealthStyle = .wallpaper
                        $0.stealthWallpaperPath = first.path
                    }
                    return true
                }
            } header: {
                Text(L10n.tr("实时预览", "Live Preview"))
            }

            Section {
                Picker(L10n.tr("画面风格", "Style"), selection: Binding(
                    get: { controller.config.stealthStyle },
                    set: { s in controller.updateConfig { $0.stealthStyle = s } }
                )) {
                    ForEach(StealthStyle.allCases) { style in
                        Text(style.title).tag(style)
                    }
                }
                .pickerStyle(.segmented)

                if controller.config.stealthStyle == .wallpaper {
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.tr("壁纸图片", "Wallpaper Image"))
                            Text(wallpaperDisplayName)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                                .truncationMode(.middle)
                        }
                        Spacer()
                        if !controller.config.stealthWallpaperPath.isEmpty {
                            Button(L10n.tr("恢复默认", "Reset")) {
                                controller.updateConfig { $0.stealthWallpaperPath = "" }
                            }
                            .controlSize(.small)
                        }
                        Button(L10n.tr("选择图片…", "Choose…")) {
                            pickWallpaperFile()
                        }
                        .controlSize(.small)
                    }

                    Picker(L10n.tr("图片显示方式", "Scaling"), selection: Binding(
                        get: { controller.config.stealthWallpaperFit },
                        set: { f in controller.updateConfig { $0.stealthWallpaperFit = f } }
                    )) {
                        ForEach(WallpaperFit.allCases) { fit in
                            Text(fit.title).tag(fit)
                        }
                    }

                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text(L10n.tr("压暗壁纸", "Dim Overlay"))
                            Spacer()
                            Slider(
                                value: Binding(
                                    get: { controller.config.stealthDimOpacity },
                                    set: { v in controller.updateConfig { $0.stealthDimOpacity = v } }
                                ),
                                in: 0...0.85
                            )
                            .frame(width: 180)
                            Text("\(Int(controller.config.stealthDimOpacity * 100))%")
                                .monospacedDigit()
                                .foregroundStyle(.secondary)
                                .frame(width: 38, alignment: .trailing)
                        }
                        Text(L10n.tr("适度调暗壁纸背景，让时间文字更清晰，夜晚也不刺眼。", "Subtly dims the wallpaper so the clock stays legible and easy on the eyes."))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }

                if controller.config.stealthStyle == .solidColor {
                    HStack(spacing: 10) {
                        Text(L10n.tr("背景颜色", "Background Color"))
                        Spacer()
                        ForEach(colorPresets, id: \.hex) { preset in
                            let selected = controller.config.stealthSolidColor.uppercased() == preset.hex
                            Button {
                                controller.updateConfig { $0.stealthSolidColor = preset.hex }
                            } label: {
                                Circle()
                                    .fill(Color(hex: preset.hex))
                                    .frame(width: 24, height: 24)
                                    .overlay(
                                        Circle().strokeBorder(
                                            selected ? Color.accentColor : Color.primary.opacity(0.24),
                                            lineWidth: selected ? 2.2 : 1
                                        )
                                    )
                                    .overlay {
                                        if selected {
                                            Image(systemName: "checkmark")
                                                .font(.system(size: 10, weight: .bold))
                                                .foregroundStyle(.white)
                                        }
                                    }
                            }
                            .buttonStyle(.plain)
                            .help(preset.name)
                        }

                        ColorPicker("", selection: Binding(
                            get: { Color(hex: controller.config.stealthSolidColor) },
                            set: { c in controller.updateConfig { $0.stealthSolidColor = c.toHexString() } }
                        ), supportsOpacity: false)
                        .labelsHidden()
                        .help(L10n.tr("自定义颜色", "Custom Color"))
                    }
                }
            } header: {
                Text(L10n.tr("背景内容", "Background"))
            }

            Section {
                if controller.config.stealthStyle != .clock {
                    Toggle(isOn: Binding(
                        get: { controller.config.stealthShowClock },
                        set: { v in controller.updateConfig { $0.stealthShowClock = v } }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.tr("显示时间与日期", "Show Clock & Date"))
                            Text(L10n.tr("在画面中央显示当前时间，看起来像自然的待机锁屏。", "Displays the current time and date like a natural standby screen."))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)
                }

                HStack(spacing: 8) {
                    TextField(
                        L10n.tr("屏幕提示语", "Caption"),
                        text: Binding(
                            get: { controller.config.stealthCaption },
                            set: { v in controller.updateConfig { $0.stealthCaption = v } }
                        ),
                        prompt: Text(L10n.tr("例如：离开片刻、专注中（留空则不显示）", "e.g. Stepping away, Deep Focus (optional)"))
                    )

                    if !controller.config.stealthCaption.isEmpty {
                        Button {
                            controller.updateConfig { $0.stealthCaption = "" }
                        } label: {
                            Image(systemName: "xmark.circle.fill")
                                .foregroundStyle(.secondary)
                        }
                        .buttonStyle(.plain)
                        .help(L10n.tr("清空提示语", "Clear caption"))
                    }
                }
            } header: {
                Text(L10n.tr("画面文字", "Overlay Text"))
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .contentMargins(.top, 8, for: .scrollContent)
        .onAppear {
            syncPreviewWallpaper(path: controller.config.stealthWallpaperPath)
        }
        .onChange(of: controller.config.stealthWallpaperPath) { _, newPath in
            syncPreviewWallpaper(path: newPath)
        }
    }

    private func syncPreviewWallpaper(path: String) {
        guard path != cachedPreviewPath else { return }
        cachedPreviewPath = path
        if path.isEmpty {
            cachedPreviewImage = nil
        } else {
            cachedPreviewImage = NSImage(contentsOfFile: path)
        }
    }

    private var wallpaperDisplayName: String {
        if controller.config.stealthWallpaperPath.isEmpty {
            return L10n.tr("默认深色微光背景", "Default Obsidian Ambient")
        }
        return URL(fileURLWithPath: controller.config.stealthWallpaperPath).lastPathComponent
    }

    private func pickWallpaperFile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.image]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.canChooseFiles = true
        panel.title = L10n.tr("选择伪装壁纸图片", "Choose Stealth Wallpaper")
        if panel.runModal() == .OK, let url = panel.url {
            controller.updateConfig {
                $0.stealthStyle = .wallpaper
                $0.stealthWallpaperPath = url.path
            }
        }
    }
}

// MARK: - Pane 4: 恢复与安全 (Wake & Safety)

private struct WakeAndSafetyPane: View {
    @ObservedObject var controller: VeilController
    @State private var showAdvanced = false
    @State private var showResetConfirm = false

    var body: some View {
        Form {
            Section {
                VStack(spacing: 10) {
                    OptionCardRow(
                        icon: WakeMode.specificKey.systemImage,
                        title: WakeMode.specificKey.title,
                        badge: L10n.tr("推荐", "Recommended"),
                        description: WakeMode.specificKey.subtitle,
                        isSelected: controller.config.wakeMode == .specificKey
                    ) {
                        withAnimation(.easeInOut(duration: 0.16)) {
                            controller.updateConfig { $0.wakeMode = .specificKey }
                        }
                    }

                    OptionCardRow(
                        icon: WakeMode.anyPhysicalKey.systemImage,
                        title: WakeMode.anyPhysicalKey.title,
                        badge: nil,
                        description: WakeMode.anyPhysicalKey.subtitle,
                        isSelected: controller.config.wakeMode == .anyPhysicalKey
                    ) {
                        withAnimation(.easeInOut(duration: 0.16)) {
                            controller.updateConfig { $0.wakeMode = .anyPhysicalKey }
                        }
                    }
                }
                .padding(.vertical, 2)

                if controller.config.wakeMode == .specificKey {
                    Toggle(isOn: Binding(
                        get: { controller.config.useSeparateWakeHotkey },
                        set: { v in controller.updateConfig { $0.useSeparateWakeHotkey = v } }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.tr("单独设置一个恢复快捷键", "Use a Separate Wake Shortcut"))
                            Text(
                                controller.config.useSeparateWakeHotkey
                                    ? L10n.tr("开启遮屏和恢复亮屏使用不同的快捷键。", "Use distinct shortcuts for blacking out and waking.")
                                    : L10n.tr(
                                        "当前与开启快捷键相同，再按一次 \(controller.config.toggleHotkey.label) 即可亮屏。",
                                        "Uses the same toggle shortcut (\(controller.config.toggleHotkey.label)) to wake."
                                    )
                            )
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)

                    if controller.config.useSeparateWakeHotkey {
                        VStack(alignment: .leading, spacing: 8) {
                            HStack(spacing: 10) {
                                Text(L10n.tr("专用恢复快捷键", "Dedicated Wake Shortcut"))
                                Spacer()
                                if controller.config.wakeHotkey != .defaultWake {
                                    Button {
                                        controller.updateConfig { $0.wakeHotkey = .defaultWake }
                                    } label: {
                                        Image(systemName: "arrow.counterclockwise")
                                            .font(.system(size: 11, weight: .medium))
                                    }
                                    .buttonStyle(.borderless)
                                    .foregroundStyle(.secondary)
                                    .help(L10n.tr("恢复默认 \(HotkeySpec.defaultWake.label)", "Reset to \(HotkeySpec.defaultWake.label)"))
                                }
                                HotkeyRecorderView(
                                    hotkey: controller.config.wakeHotkey,
                                    onRecordingChange: { controller.setHotkeysSuspended($0) }
                                ) { next in
                                    controller.updateConfig { $0.wakeHotkey = next }
                                }
                            }

                            if controller.wakeHotkeyConflict {
                                Label(
                                    L10n.tr(
                                        "恢复快捷键 \(controller.config.wakeHotkey.label) 已被占用，请更换一个组合键。",
                                        "Wake shortcut \(controller.config.wakeHotkey.label) is already in use. Please choose another."
                                    ),
                                    systemImage: "exclamationmark.triangle.fill"
                                )
                                .font(.caption)
                                .foregroundStyle(.orange)
                            }
                        }
                    }
                }

                if controller.config.wakeMode == .anyPhysicalKey {
                    HStack(spacing: 12) {
                        Image(systemName: controller.hasInputMonitoring ? "checkmark.shield.fill" : "exclamationmark.triangle.fill")
                            .font(.system(size: 18))
                            .foregroundStyle(controller.hasInputMonitoring ? .green : .orange)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(
                                controller.hasInputMonitoring
                                    ? L10n.tr("已开启「输入监控」权限", "Input Monitoring Granted")
                                    : L10n.tr("需要开启「输入监控」权限", "Input Monitoring Required")
                            )
                            .fontWeight(.medium)
                            Text(
                                controller.hasInputMonitoring
                                    ? L10n.tr("现在敲击键盘任意键即可亮屏，同时会自动忽略 AI 模拟打字。", "Any physical keypress wakes the screen while synthetic AI typing is ignored.")
                                    : L10n.tr("仅用于识别你的真实键盘按键，避免 AI 后台打字时误触发亮屏。", "Required to distinguish real hardware keypresses from synthetic AI Agent input.")
                            )
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        }
                        Spacer()
                        if !controller.hasInputMonitoring {
                            Button(L10n.tr("去开启", "Grant")) {
                                controller.requestInputMonitoring()
                            }
                            .buttonStyle(.borderedProminent)
                            .controlSize(.small)

                            Button {
                                controller.refreshPermissions()
                            } label: {
                                Image(systemName: "arrow.clockwise")
                            }
                            .controlSize(.small)
                            .help(L10n.tr("刷新权限状态", "Refresh permission status"))
                        }
                    }
                    .padding(.vertical, 2)
                }
            } header: {
                Text(L10n.tr("如何恢复亮屏", "How to Wake"))
            } footer: {
                Text(L10n.tr("为防止误触，移动或点击鼠标不会亮屏，仅支持通过键盘恢复。", "Mouse movement and clicks never wake the display—keyboard only."))
            }

            Section {
                HStack(alignment: .top, spacing: 10) {
                    Image(systemName: "escape")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(Color.accentColor)
                        .frame(width: 22, height: 22)
                        .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(L10n.tr("紧急强制亮屏", "Emergency Force Restore"))
                            .fontWeight(.medium)
                        Text(emergencySafeguardText)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                .padding(.vertical, 2)

                HStack(alignment: .top, spacing: 10) {
                    Image(systemName: "arrow.counterclockwise.circle")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(Color.accentColor)
                        .frame(width: 22, height: 22)
                        .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(L10n.tr("锁屏 / 休眠 / 异常自动复原", "Auto-Restore on Lock, Sleep & Crash"))
                            .fontWeight(.medium)
                        Text(L10n.tr(
                            "系统锁屏、休眠或切换用户时自动亮屏；即使软件意外退出，重新打开也会自动还原屏幕亮度，不会锁死黑屏。",
                            "Automatically restores displays on screen lock, sleep, or user switch, and recovers brightness on relaunch after an unexpected exit."
                        ))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    }
                }
                .padding(.vertical, 2)
            } header: {
                Text(L10n.tr("防锁死保障", "Anti-Lockout Safeguards"))
            }

            Section {
                DisclosureGroup(isExpanded: $showAdvanced) {
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.tr("配置文件", "Config File"))
                            Text(controller.configPath)
                                .font(.system(size: 11, design: .monospaced))
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                                .truncationMode(.middle)
                        }
                        Spacer()
                        Button(L10n.tr("在访达中显示", "Reveal in Finder")) {
                            let url = URL(fileURLWithPath: controller.configPath)
                            NSWorkspace.shared.activateFileViewerSelecting([url])
                        }
                        .controlSize(.small)
                    }

                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.tr("恢复出厂设置", "Reset All Settings"))
                            Text(L10n.tr("将遮屏方式、快捷键和画面风格全部还原为初始默认值。", "Restores mode, shortcuts, display selection, and appearance to defaults."))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button(L10n.tr("恢复默认", "Reset"), role: .destructive) {
                            showResetConfirm = true
                        }
                        .controlSize(.small)
                    }
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(L10n.tr("高级选项", "Advanced"))
                            .fontWeight(.medium)
                        Text(L10n.tr("配置文件路径与重置设置（日常使用无需关注）", "Configuration file path and factory reset"))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .contentMargins(.top, 8, for: .scrollContent)
        .alert(L10n.tr("恢复所有默认设置？", "Reset all settings to defaults?"), isPresented: $showResetConfirm) {
            Button(L10n.tr("取消", "Cancel"), role: .cancel) {}
            Button(L10n.tr("恢复默认", "Reset"), role: .destructive) {
                controller.resetToDefaults()
            }
        } message: {
            Text(L10n.tr("遮屏方式、快捷键、屏幕选择与伪装画面都会还原为初始状态。", "Mode, shortcuts, display selection, and stealth appearance will be reset."))
        }
    }

    private var emergencySafeguardText: String {
        let emergency = InputMonitor.emergencyHotkeySpec.label
        let toggle = controller.config.toggleHotkey.label
        if controller.hasInputMonitoring {
            return L10n.tr(
                "遮屏期间，随时连按 3 次 Esc、按 \(emergency) 或按 \(toggle) 都会立即恢复全部屏幕。",
                "While veiled, press physical Esc 3 times, \(emergency), or \(toggle) at any time to restore all displays."
            )
        }
        return L10n.tr(
            "遮屏期间，随时按零权限紧急组合键 \(emergency) 或开关快捷键 \(toggle) 均可立即恢复全部屏幕（开启「输入监控」后还支持连按 3 次 Esc）。",
            "While veiled, press the zero-permission emergency chord \(emergency) or \(toggle) at any time to restore all displays (triple-Esc also works when Input Monitoring is enabled)."
        )
    }
}

// MARK: - Reusable Visual Selection Card

private struct OptionCardRow: View {
    let icon: String
    let title: String
    let badge: String?
    let description: String
    let isSelected: Bool
    let action: () -> Void

    @State private var isHovered = false

    var body: some View {
        Button(action: action) {
            HStack(alignment: .top, spacing: 12) {
                ZStack {
                    RoundedRectangle(cornerRadius: 9, style: .continuous)
                        .fill(isSelected ? Color.accentColor : Color.primary.opacity(0.08))
                        .frame(width: 34, height: 34)
                    Image(systemName: icon)
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(isSelected ? .white : .secondary)
                }
                .padding(.top, 1)

                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        Text(title)
                            .font(.system(size: 13.5, weight: .semibold))
                            .foregroundStyle(.primary)
                        if let badge {
                            Text(badge)
                                .font(.system(size: 10, weight: .semibold))
                                .padding(.horizontal, 6)
                                .padding(.vertical, 1.5)
                                .background(
                                    Capsule().fill(Color.accentColor.opacity(isSelected ? 0.18 : 0.12))
                                )
                                .foregroundStyle(Color.accentColor)
                        }
                    }

                    Text(description)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                        .multilineTextAlignment(.leading)
                }

                Spacer(minLength: 8)

                Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                    .font(.system(size: 17))
                    .foregroundStyle(isSelected ? Color.accentColor : Color.secondary.opacity(0.42))
                    .padding(.top, 2)
            }
            .padding(12)
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(
                        isSelected
                            ? Color.accentColor.opacity(0.09)
                            : (isHovered ? Color.primary.opacity(0.045) : Color.primary.opacity(0.025))
                    )
            )
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .strokeBorder(
                        isSelected ? Color.accentColor.opacity(0.55) : Color.primary.opacity(0.08),
                        lineWidth: isSelected ? 1.4 : 0.8
                    )
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            isHovered = hovering
        }
    }
}

// MARK: - macOS 26 Availability Helper

private extension View {
    @ViewBuilder
    func scrollEdgeEffectStyleSoftIfAvailable() -> some View {
        #if compiler(>=6.2)
        if #available(macOS 26.0, *) {
            scrollEdgeEffectStyle(.soft, for: .all)
        } else {
            self
        }
        #else
        self
        #endif
    }
}
