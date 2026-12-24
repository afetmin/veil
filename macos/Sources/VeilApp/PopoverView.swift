import SwiftUI

struct PopoverView: View {
    @ObservedObject var controller: VeilController
    @ObservedObject var displayManager: DisplayManager
    let onOpenSettings: (SettingsSection?) -> Void
    let onQuit: () -> Void

    private var targetCount: Int {
        displayManager.targetDisplays(for: controller.config).count
    }

    private var isAllDisplaysSelected: Bool {
        controller.config.displayScope == .all || targetCount >= displayManager.displays.count
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            headerRow
            primaryActionButton
            if controller.toggleHotkeyConflict || controller.wakeHotkeyConflict {
                hotkeyConflictBanner
            }
            modePickerSection
            displayMiniMapSection
            wakeSummaryBar
            Divider().opacity(0.5)
            footerRow
        }
        .padding(16)
        .frame(width: 326)
        .onAppear {
            controller.refreshPermissions()
        }
    }

    private var headerRow: some View {
        HStack(spacing: 10) {
            VeilCrescentMark(active: controller.isActive)
                .frame(width: 30, height: 30)

            VStack(alignment: .leading, spacing: 1) {
                Text("Veil")
                    .font(.system(size: 14, weight: .semibold))
                Text(statusSubtitle)
                    .font(.system(size: 11))
                    .foregroundStyle(.secondary)
            }

            Spacer()

            HStack(spacing: 5) {
                Circle()
                    .fill(controller.isActive ? Color.green : Color.secondary.opacity(0.45))
                    .frame(width: 7, height: 7)
                Text(controller.isActive ? L10n.tr("遮屏中", "Active") : L10n.tr("待机", "Ready"))
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(controller.isActive ? .primary : .secondary)
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .background(Capsule().fill(Color.primary.opacity(0.06)))
        }
    }

    private var statusSubtitle: String {
        if controller.isActive {
            return L10n.tr(
                "\(controller.config.mode.title) · 已遮挡 \(controller.activeDisplayCount) 块屏幕",
                "\(controller.config.mode.title) · \(controller.activeDisplayCount) display(s) veiled"
            )
        }
        if isAllDisplaysSelected {
            return L10n.tr(
                "就绪 · 将遮挡全部 \(displayManager.displays.count) 块屏幕",
                "Ready · All \(displayManager.displays.count) display(s)"
            )
        }
        return L10n.tr(
            "就绪 · 将遮挡 \(targetCount)/\(displayManager.displays.count) 块屏幕",
            "Ready · \(targetCount)/\(displayManager.displays.count) display(s)"
        )
    }

    private var primaryActionButton: some View {
        Button {
            controller.toggleVeil()
        } label: {
            HStack {
                Image(systemName: controller.isActive ? "sun.max.fill" : "eye.slash.fill")
                    .font(.system(size: 13, weight: .semibold))
                Text(
                    controller.isActive
                        ? L10n.tr("立即恢复亮屏", "Restore Displays")
                        : L10n.tr("一键开启\(controller.config.mode.title)", "Activate \(controller.config.mode.title)")
                )
                .font(.system(size: 13, weight: .semibold))
                Spacer()
                Text(controller.config.toggleHotkey.label)
                    .font(.system(size: 11, weight: .semibold, design: .rounded))
                    .padding(.horizontal, 7)
                    .padding(.vertical, 3)
                    .background(
                        RoundedRectangle(cornerRadius: 5, style: .continuous)
                            .fill(Color.white.opacity(controller.isActive ? 0.22 : 0.16))
                    )
            }
            .foregroundStyle(.white)
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(controller.isActive ? Color.orange.gradient : Color.accentColor.gradient)
            )
        }
        .buttonStyle(.plain)
    }

    private var hotkeyConflictBanner: some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.system(size: 11))
                .foregroundStyle(.orange)
            Text(L10n.tr("全局快捷键被其他应用占用，请前往设置修改", "Global shortcut is in use by another app"))
                .font(.system(size: 10.5))
                .foregroundStyle(.secondary)
                .lineLimit(2)
            Spacer(minLength: 4)
            Button(L10n.tr("修改", "Fix")) {
                onOpenSettings(controller.toggleHotkeyConflict ? .mode : .wake)
            }
            .buttonStyle(.plain)
            .font(.system(size: 10.5, weight: .semibold))
            .foregroundStyle(Color.accentColor)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 7)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(Color.orange.opacity(0.10))
        )
    }

    private var modePickerSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            Picker(L10n.tr("遮屏方式", "Mode"), selection: Binding(
                get: { controller.config.mode },
                set: { mode in controller.updateConfig { $0.mode = mode } }
            )) {
                ForEach(VeilMode.allCases) { mode in
                    Text(mode.title).tag(mode)
                }
            }
            .pickerStyle(.segmented)
            .labelsHidden()

            HStack(alignment: .top, spacing: 6) {
                Text(controller.config.mode.shortDescription)
                    .font(.system(size: 10.5))
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 4)
                if controller.config.mode == .stealth {
                    Button(L10n.tr("自定义", "Customize")) {
                        onOpenSettings(.stealth)
                    }
                    .buttonStyle(.plain)
                    .font(.system(size: 10.5, weight: .medium))
                    .foregroundStyle(Color.accentColor)
                }
            }
        }
    }

    private var displayMiniMapSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(L10n.tr("选择遮挡屏幕", "Target Displays"))
                    .font(.system(size: 11.5, weight: .semibold))
                    .foregroundStyle(.secondary)
                Spacer()
                if isAllDisplaysSelected {
                    Text(L10n.tr("全部生效", "All active"))
                        .font(.system(size: 11))
                        .foregroundStyle(.tertiary)
                } else {
                    Button(L10n.tr("恢复全选", "Select All")) {
                        controller.updateConfig { cfg in
                            cfg.displayScope = .all
                            cfg.selectedDisplayIds = displayManager.displays.map { $0.id }
                        }
                    }
                    .buttonStyle(.plain)
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(Color.accentColor)
                }
            }

            DisplayArrangementView(
                displays: displayManager.displays,
                config: controller.config,
                compact: true,
                onToggleDisplay: { id in
                    controller.toggleDisplaySelection(id)
                }
            )
        }
    }

    private var wakeSummaryBar: some View {
        HStack(spacing: 8) {
            Image(systemName: controller.config.wakeMode == .anyPhysicalKey ? "keyboard" : "command")
                .font(.system(size: 11))
                .foregroundStyle(.secondary)
            Text(wakeSummaryText)
                .font(.system(size: 11))
                .foregroundStyle(.secondary)
                .lineLimit(1)
            Spacer()
            if controller.config.wakeMode == .anyPhysicalKey && !controller.hasInputMonitoring {
                Button(L10n.tr("去开启", "Grant")) {
                    controller.requestInputMonitoring()
                }
                .font(.system(size: 10.5, weight: .semibold))
                .buttonStyle(.borderedProminent)
                .controlSize(.mini)
            } else {
                Image(systemName: "chevron.right")
                    .font(.system(size: 9.5, weight: .semibold))
                    .foregroundStyle(.tertiary)
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(Color.primary.opacity(0.045))
        )
        .contentShape(Rectangle())
        .onTapGesture {
            onOpenSettings(.wake)
        }
        .help(L10n.tr("点击修改亮屏与安全设置", "Click to configure wake & safety settings"))
    }

    private var wakeSummaryText: String {
        switch controller.config.wakeMode {
        case .anyPhysicalKey:
            return controller.hasInputMonitoring
                ? L10n.tr("亮屏方式：敲任意键（忽略 AI 输入）", "Wake: Any physical key (ignores AI)")
                : L10n.tr("敲任意键亮屏需开启「输入监控」", "Input Monitoring needed for any-key wake")
        case .specificKey:
            let key = controller.config.useSeparateWakeHotkey
                ? controller.config.wakeHotkey.label
                : controller.config.toggleHotkey.label
            return L10n.tr("亮屏方式：按 \(key)", "Wake: Press \(key)")
        }
    }

    private var footerRow: some View {
        HStack {
            Button {
                onOpenSettings(nil)
            } label: {
                Label(L10n.tr("设置…", "Settings…"), systemImage: "gearshape")
                    .font(.system(size: 12, weight: .medium))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.primary)

            Spacer()

            Button {
                onQuit()
            } label: {
                Text(L10n.tr("退出 Veil", "Quit Veil"))
                    .font(.system(size: 12))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
        }
    }
}

/// Brand crescent icon matching Veil's unified app icon across macOS, Windows, and web.
private struct VeilCrescentMark: View {
    let active: Bool

    var body: some View {
        Canvas { context, size in
            let s = min(size.width, size.height)
            let rect = CGRect(x: 0.5, y: 0.5, width: s - 1, height: s - 1)
            let corner = rect.width * 0.24
            let cardPath = Path(roundedRect: rect, cornerRadius: corner, style: .continuous)

            context.drawLayer { layer in
                layer.clip(to: cardPath)

                let bgGradient = Gradient(colors: [
                    Color(red: 0.11, green: 0.13, blue: 0.20),
                    Color(red: 0.04, green: 0.05, blue: 0.08)
                ])
                layer.fill(
                    cardPath,
                    with: .linearGradient(
                        bgGradient,
                        startPoint: CGPoint(x: s * 0.5, y: 0),
                        endPoint: CGPoint(x: s * 0.5, y: s)
                    )
                )

                let center = CGPoint(x: s * 0.5, y: s * 0.5)
                let haloColor = active
                    ? Color(red: 0.96, green: 0.62, blue: 0.04)
                    : Color(red: 0.45, green: 0.62, blue: 0.98)
                let halo = Gradient(colors: [haloColor.opacity(0.38), haloColor.opacity(0)])
                layer.fill(
                    Path(ellipseIn: CGRect(x: 0, y: 0, width: s, height: s)),
                    with: .radialGradient(halo, center: center, startRadius: s * 0.14, endRadius: s * 0.48)
                )

                let outerR = s * 0.27
                let moonColor = active
                    ? Color(red: 0.98, green: 0.78, blue: 0.24)
                    : Color(red: 0.92, green: 0.95, blue: 1.0).opacity(0.95)
                layer.fill(
                    Path(ellipseIn: CGRect(
                        x: center.x - outerR,
                        y: center.y - outerR,
                        width: outerR * 2,
                        height: outerR * 2
                    )),
                    with: .color(moonColor)
                )

                let shadowR = s * 0.245
                let shadowCenter = CGPoint(x: center.x + s * 0.08, y: center.y - s * 0.045)
                layer.fill(
                    Path(ellipseIn: CGRect(
                        x: shadowCenter.x - shadowR,
                        y: shadowCenter.y - shadowR,
                        width: shadowR * 2,
                        height: shadowR * 2
                    )),
                    with: .color(Color(red: 0.05, green: 0.06, blue: 0.10))
                )
            }

            let borderColor = active
                ? Color(red: 0.96, green: 0.62, blue: 0.04).opacity(0.55)
                : Color.white.opacity(0.20)
            context.stroke(cardPath, with: .color(borderColor), lineWidth: 1)
        }
    }
}
