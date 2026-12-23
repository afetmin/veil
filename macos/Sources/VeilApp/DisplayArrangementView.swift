import SwiftUI

/// Proportional, interactive multi-monitor arrangement map.
/// Mirrors actual macOS display topology (converting AppKit bottom-left coordinates to SwiftUI top-left).
struct DisplayArrangementView: View {
    let displays: [DisplayInfo]
    let config: VeilConfig
    let compact: Bool
    let onToggleDisplay: (String) -> Void

    var body: some View {
        GeometryReader { geo in
            let union = displays.reduce(CGRect.null) { $0.union($1.frame) }
            let pad: CGFloat = compact ? 10 : 18
            let availW = max(1, geo.size.width - pad * 2)
            let availH = max(1, geo.size.height - pad * 2)
            let scale = union.isNull || union.width <= 0 || union.height <= 0
                ? 1.0
                : min(availW / union.width, availH / union.height)
            let drawnW = union.width * scale
            let drawnH = union.height * scale
            let offsetX = (geo.size.width - drawnW) / 2.0
            let offsetY = (geo.size.height - drawnH) / 2.0

            ZStack(alignment: .topLeading) {
                RoundedRectangle(cornerRadius: compact ? 10 : 12, style: .continuous)
                    .fill(Color.primary.opacity(0.04))
                    .overlay(
                        RoundedRectangle(cornerRadius: compact ? 10 : 12, style: .continuous)
                            .strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.8)
                    )

                ForEach(displays) { display in
                    let isSelected = config.shouldVeil(displayID: display.id)
                    let x = offsetX + (display.frame.minX - union.minX) * scale
                    // Flip AppKit Y-up to SwiftUI Y-down
                    let y = offsetY + (union.maxY - display.frame.maxY) * scale
                    let w = max(compact ? 42 : 68, display.frame.width * scale - 4)
                    let h = max(compact ? 28 : 44, display.frame.height * scale - 4)

                    DisplayTileView(
                        display: display,
                        isSelected: isSelected,
                        mode: config.mode,
                        compact: compact
                    )
                    .frame(width: w, height: h)
                    .position(x: x + (display.frame.width * scale) / 2.0,
                              y: y + (display.frame.height * scale) / 2.0)
                    .onTapGesture {
                        withAnimation(.spring(response: 0.24, dampingFraction: 0.82)) {
                            onToggleDisplay(display.id)
                        }
                    }
                }
            }
        }
        .frame(height: compact ? 92 : 168)
    }
}

private struct DisplayTileView: View {
    let display: DisplayInfo
    let isSelected: Bool
    let mode: VeilMode
    let compact: Bool

    @State private var isHovered = false

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: compact ? 6 : 8, style: .continuous)
                .fill(tileFill)
                .overlay(
                    RoundedRectangle(cornerRadius: compact ? 6 : 8, style: .continuous)
                        .strokeBorder(
                            isSelected
                                ? Color.accentColor
                                : (isHovered ? Color.primary.opacity(0.32) : Color.primary.opacity(0.18)),
                            lineWidth: isSelected ? 1.8 : 1.0
                        )
                )
                .shadow(color: isSelected ? Color.accentColor.opacity(0.22) : .clear, radius: 6, y: 2)

            VStack(spacing: compact ? 2 : 4) {
                HStack(spacing: 4) {
                    Image(systemName: isSelected ? "eye.slash.fill" : "display")
                        .font(.system(size: compact ? 10 : 12, weight: .semibold))
                        .foregroundStyle(isSelected ? .white : .secondary)

                    if display.isMain && !compact {
                        Text(L10n.tr("主屏", "Main"))
                            .font(.system(size: 9, weight: .semibold))
                            .padding(.horizontal, 4)
                            .padding(.vertical, 1)
                            .background(
                                Capsule().fill(isSelected ? Color.white.opacity(0.18) : Color.primary.opacity(0.08))
                            )
                            .foregroundStyle(isSelected ? .white.opacity(0.92) : .secondary)
                    }
                }

                Text(display.name)
                    .font(.system(size: compact ? 9.5 : 11, weight: .medium))
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .foregroundStyle(isSelected ? .white.opacity(0.92) : .primary)
                    .padding(.horizontal, 5)

                if !compact {
                    Text(isSelected ? L10n.tr("将遮挡", "Veiled") : L10n.tr("保持亮屏", "Visible"))
                        .font(.system(size: 9.5, weight: .medium))
                        .foregroundStyle(isSelected ? .white.opacity(0.68) : .secondary)
                }
            }
        }
        .contentShape(Rectangle())
        .onHover { hovering in
            isHovered = hovering
        }
        .help(L10n.tr("\(display.name)（\(display.resolutionLabel)）— 点击切换是否遮挡", "\(display.name) (\(display.resolutionLabel)) — Click to toggle"))
    }

    private var tileFill: AnyShapeStyle {
        if !isSelected {
            return AnyShapeStyle(Color(nsColor: .controlBackgroundColor).opacity(0.85))
        }
        if mode == .pureBlack {
            return AnyShapeStyle(
                LinearGradient(
                    colors: [Color(red: 0.08, green: 0.09, blue: 0.12), Color.black],
                    startPoint: .top,
                    endPoint: .bottom
                )
            )
        }
        return AnyShapeStyle(
            LinearGradient(
                colors: [Color(red: 0.14, green: 0.21, blue: 0.36), Color(red: 0.08, green: 0.11, blue: 0.19)],
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
        )
    }
}
