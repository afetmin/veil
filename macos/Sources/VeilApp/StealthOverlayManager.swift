import AppKit
import SwiftUI

/// Custom non-activating, 100% click-through overlay panel for Stealth Mode.
private final class StealthPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

@MainActor
final class StealthOverlayManager {
    private var panels: [CGDirectDisplayID: StealthPanel] = [:]
    private var cachedWallpaperPath: String = ""
    private var cachedWallpaperImage: NSImage?

    var activeWindowIDs: [UInt32] {
        panels.values
            .map { $0.windowNumber }
            .filter { $0 > 0 }
            .map { UInt32($0) }
            .sorted()
    }

    func show(displays: [DisplayInfo], displayManager: DisplayManager, config: VeilConfig) -> [UInt32] {
        let targetIDs = Set(displays.map { $0.displayID })

        // Dismiss panels for displays no longer selected
        for (id, panel) in panels where !targetIDs.contains(id) {
            panel.orderOut(nil)
            panels.removeValue(forKey: id)
        }

        let wallpaper = loadWallpaperIfNeeded(path: config.stealthWallpaperPath)
        let reduceMotion = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
        let duration = reduceMotion ? 0.0 : Double(config.fadeDurationMs) / 1000.0

        for info in displays {
            guard let screen = displayManager.screen(for: info.displayID) else { continue }

            let rootView = StealthCanvasView(
                config: config,
                wallpaperImage: wallpaper
            )

            if let existing = panels[info.displayID] {
                existing.setFrame(screen.frame, display: true)
                if let hosting = existing.contentView as? NSHostingView<StealthCanvasView> {
                    hosting.rootView = rootView
                } else {
                    existing.contentView = NSHostingView(rootView: rootView)
                }
                existing.orderFrontRegardless()
            } else {
                let panel = StealthPanel(
                    contentRect: screen.frame,
                    styleMask: [.borderless, .nonactivatingPanel],
                    backing: .buffered,
                    defer: false
                )
                panel.setFrame(screen.frame, display: true)
                panel.isOpaque = false
                panel.backgroundColor = .clear
                panel.hasShadow = false
                panel.hidesOnDeactivate = false
                panel.isFloatingPanel = true
                panel.ignoresMouseEvents = true
                panel.sharingType = .none
                panel.level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.screenSaverWindow)))
                panel.collectionBehavior = [
                    .canJoinAllSpaces,
                    .fullScreenAuxiliary,
                    .stationary,
                    .ignoresCycle
                ]

                let hosting = NSHostingView(rootView: rootView)
                hosting.frame = NSRect(origin: .zero, size: screen.frame.size)
                hosting.autoresizingMask = [.width, .height]
                panel.contentView = hosting

                if duration > 0.01 {
                    panel.alphaValue = 0.0
                    panel.orderFrontRegardless()
                    NSAnimationContext.runAnimationGroup { ctx in
                        ctx.duration = duration
                        ctx.timingFunction = CAMediaTimingFunction(name: .easeOut)
                        panel.animator().alphaValue = 1.0
                    }
                } else {
                    panel.alphaValue = 1.0
                    panel.orderFrontRegardless()
                }

                panels[info.displayID] = panel
            }
        }

        return activeWindowIDs
    }

    func hideAll(fadeDurationMs: UInt32) {
        let currentPanels = Array(panels.values)
        panels.removeAll()
        guard !currentPanels.isEmpty else { return }

        let reduceMotion = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
        let duration = reduceMotion ? 0.0 : Double(fadeDurationMs) / 1000.0

        if duration > 0.01 {
            NSAnimationContext.runAnimationGroup({ ctx in
                ctx.duration = duration * 0.75
                ctx.timingFunction = CAMediaTimingFunction(name: .easeIn)
                for panel in currentPanels {
                    panel.animator().alphaValue = 0.0
                }
            }, completionHandler: {
                Task { @MainActor in
                    for panel in currentPanels {
                        panel.orderOut(nil)
                    }
                }
            })
        } else {
            for panel in currentPanels {
                panel.orderOut(nil)
            }
        }
    }

    private func loadWallpaperIfNeeded(path: String) -> NSImage? {
        guard !path.isEmpty else {
            cachedWallpaperPath = ""
            cachedWallpaperImage = nil
            return nil
        }
        if path == cachedWallpaperPath, let cached = cachedWallpaperImage {
            return cached
        }
        let img = NSImage(contentsOfFile: path)
        cachedWallpaperPath = path
        cachedWallpaperImage = img
        return img
    }
}

struct StealthCanvasView: View {
    let config: VeilConfig
    let wallpaperImage: NSImage?

    var body: some View {
        ZStack {
            backgroundLayer

            if config.stealthDimOpacity > 0.001 && config.stealthStyle == .wallpaper {
                Color.black.opacity(config.stealthDimOpacity)
            }

            if config.stealthStyle == .clock || config.stealthShowClock || !config.stealthCaption.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                overlayContent
            }
        }
        .ignoresSafeArea()
    }

    @ViewBuilder
    private var backgroundLayer: some View {
        switch config.stealthStyle {
        case .wallpaper:
            if let image = wallpaperImage {
                GeometryReader { geo in
                    switch config.stealthWallpaperFit {
                    case .fill:
                        Image(nsImage: image)
                            .resizable()
                            .aspectRatio(contentMode: .fill)
                            .frame(width: geo.size.width, height: geo.size.height)
                            .clipped()
                    case .fit:
                        Color.black
                            .overlay(
                                Image(nsImage: image)
                                    .resizable()
                                    .aspectRatio(contentMode: .fit)
                                    .frame(width: geo.size.width, height: geo.size.height)
                            )
                    case .center:
                        Color.black
                            .overlay(
                                Image(nsImage: image)
                                    .frame(width: geo.size.width, height: geo.size.height)
                                    .clipped()
                            )
                    }
                }
            } else {
                // Refined obsidian ambient wallpaper fallback when user hasn't picked an image yet
                ObsidianAmbientBackdrop()
            }

        case .clock:
            ObsidianAmbientBackdrop()

        case .solidColor:
            Color(hex: config.stealthSolidColor)
        }
    }

    private var overlayContent: some View {
        TimelineView(.periodic(from: .now, by: 1.0)) { context in
            VStack(spacing: 14) {
                if config.stealthStyle == .clock || config.stealthShowClock {
                    Text(Self.timeFormatter.string(from: context.date))
                        .font(.system(size: 86, weight: .ultraLight, design: .rounded))
                        .monospacedDigit()
                        .foregroundStyle(.white.opacity(0.92))
                        .shadow(color: .black.opacity(0.42), radius: 18, y: 6)

                    Text(Self.dateFormatter.string(from: context.date))
                        .font(.system(size: 18, weight: .regular, design: .default))
                        .tracking(1.2)
                        .foregroundStyle(.white.opacity(0.68))
                        .shadow(color: .black.opacity(0.35), radius: 10, y: 2)
                }

                let caption = config.stealthCaption.trimmingCharacters(in: .whitespacesAndNewlines)
                if !caption.isEmpty {
                    Text(caption)
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(.white.opacity(0.76))
                        .padding(.horizontal, 16)
                        .padding(.vertical, 7)
                        .background(.ultraThinMaterial.opacity(0.45), in: Capsule())
                        .overlay(
                            Capsule().strokeBorder(.white.opacity(0.14), lineWidth: 0.75)
                        )
                        .padding(.top, 8)
                }
            }
            .padding(32)
        }
    }

    private static let timeFormatter: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "HH:mm"
        return f
    }()

    private static let dateFormatter: DateFormatter = {
        let f = DateFormatter()
        let locale = Locale.autoupdatingCurrent
        f.locale = locale
        if L10n.isChinese {
            f.dateFormat = "M月d日 EEEE"
        } else {
            f.dateFormat = DateFormatter.dateFormat(fromTemplate: "MMMMdEEEE", options: 0, locale: locale) ?? "EEEE, MMM d"
        }
        return f
    }()
}

struct ObsidianAmbientBackdrop: View {
    var body: some View {
        ZStack {
            LinearGradient(
                colors: [
                    Color(red: 0.035, green: 0.043, blue: 0.067),
                    Color(red: 0.020, green: 0.024, blue: 0.039),
                    Color(red: 0.012, green: 0.015, blue: 0.024)
                ],
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
            RadialGradient(
                colors: [
                    Color(red: 0.16, green: 0.22, blue: 0.36).opacity(0.28),
                    Color.clear
                ],
                center: UnitPoint(x: 0.28, y: 0.22),
                startRadius: 20,
                endRadius: 680
            )
            RadialGradient(
                colors: [
                    Color(red: 0.11, green: 0.18, blue: 0.28).opacity(0.20),
                    Color.clear
                ],
                center: UnitPoint(x: 0.78, y: 0.76),
                startRadius: 20,
                endRadius: 620
            )
        }
    }
}

extension Color {
    init(hex: String) {
        let cleaned = hex.trimmingCharacters(in: CharacterSet.alphanumerics.inverted)
        var int: UInt64 = 0
        Scanner(string: cleaned).scanHexInt64(&int)
        let r, g, b: Double
        if cleaned.count == 6 {
            r = Double((int >> 16) & 0xFF) / 255.0
            g = Double((int >> 8) & 0xFF) / 255.0
            b = Double(int & 0xFF) / 255.0
        } else {
            r = 9.0 / 255.0
            g = 11.0 / 255.0
            b = 16.0 / 255.0
        }
        self.init(red: r, green: g, blue: b)
    }

    func toHexString() -> String {
        guard let rgb = NSColor(self).usingColorSpace(.sRGB) else {
            return "#090B10"
        }
        let r = Int(round(rgb.redComponent * 255))
        let g = Int(round(rgb.greenComponent * 255))
        let b = Int(round(rgb.blueComponent * 255))
        return String(format: "#%02X%02X%02X", r, g, b)
    }
}
