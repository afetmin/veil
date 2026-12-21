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
        case .mode: return "遮屏方式"
        case .displays: return "选择屏幕"
        case .stealth: return "伪装画面"
        case .wake: return "恢复与安全"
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
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0.1.0"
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
        .navigationTitle("Veil 设置")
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
                .help("返回上一页")

                Button {
                    goForward()
                } label: {
                    Image(systemName: "chevron.right")
                }
                .disabled(!canGoForward)
                .help("前进到下一页")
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
        .navigationTitle("Veil 设置")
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
                        badge: "推荐",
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
                            Text("同步关闭屏幕背光")
                            Text("防止屏幕发灰漏光，彻底纯黑；恢复亮屏时自动还原原本亮度。")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)
                } else {
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("伪装画面样式")
                            Text(stealthSummaryText)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button("去自定义…") {
                            onOpenStealthAppearance()
                        }
                        .controlSize(.small)
                    }
                }
            } header: {
                Text("开启遮屏后的显示效果")
            }

            Section {
                HStack(spacing: 10) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("一键开启 / 恢复快捷键")
                        Text("任何时候按下即可遮屏，再按一次立即恢复。")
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
                        .help("恢复默认快捷键 \(HotkeySpec.defaultToggle.label)")
                    }
                    HotkeyRecorderView(hotkey: controller.config.toggleHotkey) { next in
                        controller.updateConfig { $0.toggleHotkey = next }
                    }
                }
            } header: {
                Text("快捷开关")
            }

            Section {
                Toggle(isOn: Binding(
                    get: { controller.launchAtLogin },
                    set: { controller.setLaunchAtLogin($0) }
                )) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("开机自动启动")
                        Text("登录电脑后自动在顶部菜单栏待命，方便随时使用。")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                .toggleStyle(.switch)
            } header: {
                Text("通用")
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .contentMargins(.top, 8, for: .scrollContent)
    }

    private var stealthSummaryText: String {
        let style = controller.config.stealthStyle.title
        let clockState = (controller.config.stealthStyle == .clock || controller.config.stealthShowClock)
            ? "显示时间"
            : "不显示时间"
        return "当前：\(style) · \(clockState)"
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
                Picker("遮挡范围", selection: Binding(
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
                    Text("屏幕排布预览")
                    Spacer()
                    Text("将遮挡 \(targetCount) / \(displayManager.displays.count) 块屏幕")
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
                                    Text("主屏")
                                        .font(.caption2.weight(.medium))
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 1)
                                        .background(Capsule().fill(Color.accentColor.opacity(0.14)))
                                        .foregroundStyle(Color.accentColor)
                                }
                            }
                            Text("\(display.resolutionLabel) · \(checked ? "开启时遮挡" : "保持正常显示")")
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
                        .help(isOnlyRemaining ? "至少需保留 1 块遮挡屏幕" : "切换是否遮挡此屏幕")
                    }
                    .padding(.vertical, 2)
                }
            } header: {
                Text("已连接的显示器（\(displayManager.displays.count)）")
            } footer: {
                if displayManager.displays.count <= 1 {
                    Text("当前仅连接 1 块屏幕；接入外接显示器后，可在这里自由选择只遮挡其中某几块。")
                }
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .contentMargins(.top, 8, for: .scrollContent)
    }

    private var arrangementHintText: String {
        if displayManager.displays.count <= 1 {
            return "单屏状态下将默认遮挡当前屏幕。"
        }
        return "直接点击上方示意图中的任意屏幕，即可切换是否遮挡。"
    }
}

// MARK: - Pane 3: 伪装画面 (Stealth Appearance)

private struct StealthAppearancePane: View {
    @ObservedObject var controller: VeilController

    private let colorPresets: [(hex: String, name: String)] = [
        ("#090B10", "黑曜石"),
        ("#000000", "纯黑"),
        ("#101828", "午夜蓝"),
        ("#161B22", "石墨灰"),
        ("#141D1B", "深松绿"),
        ("#1D1528", "暮光紫")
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
                            Text("当前使用的是「全黑息屏」")
                                .font(.callout.weight(.medium))
                            Text("本页的画面设置仅在「伪装屏保」模式下生效。")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button("切换为伪装屏保") {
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
                            wallpaperImage: controller.config.stealthWallpaperPath.isEmpty
                                ? nil
                                : NSImage(contentsOfFile: controller.config.stealthWallpaperPath)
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
                        Label("拖入图片即可更换壁纸", systemImage: "photo.badge.plus")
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
                    guard let first = urls.first else { return false }
                    controller.updateConfig {
                        $0.stealthStyle = .wallpaper
                        $0.stealthWallpaperPath = first.path
                    }
                    return true
                }
            } header: {
                Text("实时预览")
            }

            Section {
                Picker("画面风格", selection: Binding(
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
                            Text("壁纸图片")
                            Text(wallpaperDisplayName)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                                .truncationMode(.middle)
                        }
                        Spacer()
                        if !controller.config.stealthWallpaperPath.isEmpty {
                            Button("恢复默认") {
                                controller.updateConfig { $0.stealthWallpaperPath = "" }
                            }
                            .controlSize(.small)
                        }
                        Button("选择图片…") {
                            pickWallpaperFile()
                        }
                        .controlSize(.small)
                    }

                    Picker("图片显示方式", selection: Binding(
                        get: { controller.config.stealthWallpaperFit },
                        set: { f in controller.updateConfig { $0.stealthWallpaperFit = f } }
                    )) {
                        ForEach(WallpaperFit.allCases) { fit in
                            Text(fit.title).tag(fit)
                        }
                    }

                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text("压暗壁纸")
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
                        Text("适度调暗壁纸背景，让时间文字更清晰，夜晚也不刺眼。")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }

                if controller.config.stealthStyle == .solidColor {
                    HStack(spacing: 10) {
                        Text("背景颜色")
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
                        .help("自定义颜色")
                    }
                }
            } header: {
                Text("背景内容")
            }

            Section {
                if controller.config.stealthStyle != .clock {
                    Toggle(isOn: Binding(
                        get: { controller.config.stealthShowClock },
                        set: { v in controller.updateConfig { $0.stealthShowClock = v } }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("显示时间与日期")
                            Text("在画面中央显示当前时间，看起来像自然的待机锁屏。")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)
                }

                HStack(spacing: 8) {
                    TextField(
                        "屏幕提示语",
                        text: Binding(
                            get: { controller.config.stealthCaption },
                            set: { v in controller.updateConfig { $0.stealthCaption = v } }
                        ),
                        prompt: Text("例如：离开片刻、专注中（留空则不显示）")
                    )

                    if !controller.config.stealthCaption.isEmpty {
                        Button {
                            controller.updateConfig { $0.stealthCaption = "" }
                        } label: {
                            Image(systemName: "xmark.circle.fill")
                                .foregroundStyle(.secondary)
                        }
                        .buttonStyle(.plain)
                        .help("清空提示语")
                    }
                }
            } header: {
                Text("画面文字")
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .contentMargins(.top, 8, for: .scrollContent)
    }

    private var wallpaperDisplayName: String {
        if controller.config.stealthWallpaperPath.isEmpty {
            return "默认深色微光背景"
        }
        return URL(fileURLWithPath: controller.config.stealthWallpaperPath).lastPathComponent
    }

    private func pickWallpaperFile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.image]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.canChooseFiles = true
        panel.title = "选择伪装壁纸图片"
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
    @State private var copiedRuntimePath = false
    @State private var showResetConfirm = false

    var body: some View {
        Form {
            Section {
                VStack(spacing: 10) {
                    OptionCardRow(
                        icon: WakeMode.specificKey.systemImage,
                        title: WakeMode.specificKey.title,
                        badge: "推荐",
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
                            Text("单独设置一个恢复快捷键")
                            Text(
                                controller.config.useSeparateWakeHotkey
                                    ? "开启遮屏和恢复亮屏使用不同的快捷键。"
                                    : "当前与开启快捷键相同，再按一次 \(controller.config.toggleHotkey.label) 即可亮屏。"
                            )
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)

                    if controller.config.useSeparateWakeHotkey {
                        HStack(spacing: 10) {
                            Text("专用恢复快捷键")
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
                                .help("恢复默认 \(HotkeySpec.defaultWake.label)")
                            }
                            HotkeyRecorderView(hotkey: controller.config.wakeHotkey) { next in
                                controller.updateConfig { $0.wakeHotkey = next }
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
                            Text(controller.hasInputMonitoring ? "已开启「输入监控」权限" : "需要开启「输入监控」权限")
                                .fontWeight(.medium)
                            Text(
                                controller.hasInputMonitoring
                                    ? "现在敲击键盘任意键即可亮屏，同时会自动忽略 AI 模拟打字。"
                                    : "仅用于识别你的真实键盘按键，避免 AI 后台打字时误触发亮屏。"
                            )
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        }
                        Spacer()
                        if !controller.hasInputMonitoring {
                            Button("去开启") {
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
                            .help("刷新权限状态")
                        }
                    }
                    .padding(.vertical, 2)
                }
            } header: {
                Text("如何恢复亮屏")
            } footer: {
                Text("为防止误触，移动或点击鼠标不会亮屏，仅支持通过键盘恢复。")
            }

            Section {
                HStack(alignment: .top, spacing: 10) {
                    Image(systemName: "escape")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(Color.accentColor)
                        .frame(width: 22, height: 22)
                        .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                    VStack(alignment: .leading, spacing: 2) {
                        Text("紧急强制亮屏")
                            .fontWeight(.medium)
                        Text("无论怎么设置，随时连续按 3 次 Esc 键（或再按一次 \(controller.config.toggleHotkey.label)）都会立即恢复全部屏幕。")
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
                        Text("异常自动复原")
                            .fontWeight(.medium)
                        Text("即使软件意外退出，重新打开后也会自动帮你还原屏幕亮度，不会锁死黑屏。")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                .padding(.vertical, 2)
            } header: {
                Text("防锁死保障")
            }

            Section {
                DisclosureGroup(isExpanded: $showAdvanced) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("AI 截图排除信息（仅伪装屏保需要）")
                            .font(.callout.weight(.medium))
                        Text("使用「全黑息屏」时 AI 可直接截屏，无需任何配置。若在「伪装屏保」下开发自定义 AI 截图工具，可读取以下状态文件中的窗口 ID 将伪装层排除：")
                            .font(.caption)
                            .foregroundStyle(.secondary)

                        HStack(spacing: 8) {
                            Text(controller.runtimePath)
                                .font(.system(size: 11, design: .monospaced))
                                .foregroundStyle(.secondary)
                                .textSelection(.enabled)
                                .lineLimit(1)
                                .truncationMode(.middle)
                            Spacer()
                            Button(copiedRuntimePath ? "已复制" : "复制路径") {
                                let pb = NSPasteboard.general
                                pb.clearContents()
                                pb.setString(controller.runtimePath, forType: .string)
                                copiedRuntimePath = true
                                DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
                                    copiedRuntimePath = false
                                }
                            }
                            .controlSize(.small)
                        }
                    }
                    .padding(.vertical, 4)

                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("配置文件")
                            Text(controller.configPath)
                                .font(.system(size: 11, design: .monospaced))
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                                .truncationMode(.middle)
                        }
                        Spacer()
                        Button("在访达中显示") {
                            let url = URL(fileURLWithPath: controller.configPath)
                            NSWorkspace.shared.activateFileViewerSelecting([url])
                        }
                        .controlSize(.small)
                    }

                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("恢复出厂设置")
                            Text("将遮屏方式、快捷键和画面风格全部还原为初始默认值。")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button("恢复默认", role: .destructive) {
                            showResetConfirm = true
                        }
                        .controlSize(.small)
                    }
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("开发者与高级选项")
                            .fontWeight(.medium)
                        Text("配置文件路径、AI 工具联调与重置设置（日常使用无需关注）")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .contentMargins(.top, 8, for: .scrollContent)
        .alert("恢复所有默认设置？", isPresented: $showResetConfirm) {
            Button("取消", role: .cancel) {}
            Button("恢复默认", role: .destructive) {
                controller.resetToDefaults()
            }
        } message: {
            Text("遮屏方式、快捷键、屏幕选择与伪装画面都会还原为初始状态。")
        }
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
