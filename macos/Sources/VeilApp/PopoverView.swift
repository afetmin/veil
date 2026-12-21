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
            ZStack {
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .fill(controller.isActive ? Color.accentColor.opacity(0.18) : Color.primary.opacity(0.07))
                    .frame(width: 30, height: 30)
                Image(systemName: controller.isActive ? "eye.slash.fill" : "moon.stars.fill")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(controller.isActive ? Color.accentColor : .primary)
            }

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
                Text(controller.isActive ? "遮屏中" : "待机")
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
            return "\(controller.config.mode.title) · 已遮挡 \(controller.activeDisplayCount) 块屏幕"
        }
        if isAllDisplaysSelected {
            return "就绪 · 将遮挡全部 \(displayManager.displays.count) 块屏幕"
        }
        return "就绪 · 将遮挡 \(targetCount)/\(displayManager.displays.count) 块屏幕"
    }

    private var primaryActionButton: some View {
        Button {
            controller.toggleVeil()
        } label: {
            HStack {
                Image(systemName: controller.isActive ? "sun.max.fill" : "eye.slash.fill")
                    .font(.system(size: 13, weight: .semibold))
                Text(controller.isActive ? "立即恢复亮屏" : "一键开启\(controller.config.mode.title)")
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

    private var modePickerSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            Picker("遮屏方式", selection: Binding(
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
                    Button("自定义") {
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
                Text("选择遮挡屏幕")
                    .font(.system(size: 11.5, weight: .semibold))
                    .foregroundStyle(.secondary)
                Spacer()
                if isAllDisplaysSelected {
                    Text("全部生效")
                        .font(.system(size: 11))
                        .foregroundStyle(.tertiary)
                } else {
                    Button("恢复全选") {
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
                Button("去开启") {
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
        .help("点击修改亮屏与安全设置")
    }

    private var wakeSummaryText: String {
        switch controller.config.wakeMode {
        case .anyPhysicalKey:
            return controller.hasInputMonitoring
                ? "亮屏方式：敲任意键（忽略 AI 输入）"
                : "敲任意键亮屏需开启「输入监控」"
        case .specificKey:
            let key = controller.config.useSeparateWakeHotkey
                ? controller.config.wakeHotkey.label
                : controller.config.toggleHotkey.label
            return "亮屏方式：按 \(key)"
        }
    }

    private var footerRow: some View {
        HStack {
            Button {
                onOpenSettings(nil)
            } label: {
                Label("设置…", systemImage: "gearshape")
                    .font(.system(size: 12, weight: .medium))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.primary)

            Spacer()

            Button {
                onQuit()
            } label: {
                Text("退出 Veil")
                    .font(.system(size: 12))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
        }
    }
}
