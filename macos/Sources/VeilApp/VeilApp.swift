import AppKit
import Combine
import SwiftUI

@MainActor
enum AppActivationPolicy {
    private static var openWindowCount = 0

    static func enter() {
        openWindowCount += 1
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
    }

    static func leave() {
        openWindowCount = max(0, openWindowCount - 1)
        guard openWindowCount == 0 else { return }
        Task { @MainActor in
            NSApp.setActivationPolicy(.accessory)
        }
    }
}

@main
@MainActor
final class VeilAppDelegate: NSObject, NSApplicationDelegate {
    private static let reopenNotification = Notification.Name("com.veil.screenveil.reopen")

    private var statusItem: NSStatusItem!
    private var popover: NSPopover!
    private var controller: VeilController!
    private var cancellables: Set<AnyCancellable> = []
    private var reopenObserver: NSObjectProtocol?

    static func main() {
        let app = NSApplication.shared
        let delegate = VeilAppDelegate()
        app.delegate = delegate
        app.run()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        // Single-instance guard: if Veil is already running, surface its Settings window and exit.
        if let bundleID = Bundle.main.bundleIdentifier {
            let myPID = ProcessInfo.processInfo.processIdentifier
            let others = NSRunningApplication.runningApplications(withBundleIdentifier: bundleID)
                .filter { $0.processIdentifier != myPID && !$0.isTerminated }
            if !others.isEmpty {
                DistributedNotificationCenter.default().post(
                    name: Self.reopenNotification,
                    object: nil
                )
                NSApp.terminate(nil)
                return
            }
        }

        NSApp.setActivationPolicy(.accessory)

        controller = VeilController()
        setupStatusItem()
        setupPopover()

        reopenObserver = DistributedNotificationCenter.default().addObserver(
            forName: Self.reopenNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in
                self?.openSettingsWindow(tab: nil)
            }
        }

        controller.$isActive
            .receive(on: RunLoop.main)
            .sink { [weak self] active in
                self?.updateStatusIcon(active: active)
            }
            .store(in: &cancellables)
    }

    func applicationWillTerminate(_ notification: Notification) {
        if let reopenObserver {
            DistributedNotificationCenter.default().removeObserver(reopenObserver)
            self.reopenObserver = nil
        }
        controller?.shutdown()
    }

    private func setupStatusItem() {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        updateStatusIcon(active: false)
        if let button = statusItem.button {
            button.target = self
            button.action = #selector(togglePopover(_:))
            button.sendAction(on: [.leftMouseUp, .rightMouseUp])
        }
    }

    private func updateStatusIcon(active: Bool) {
        guard let button = statusItem?.button else { return }
        button.image = Self.makeStatusBarIcon(active: active)
        button.toolTip = active
            ? L10n.tr("Veil（遮屏中）— 点击管理", "Veil (Active) — Click to manage")
            : L10n.tr("Veil — 一键息屏与防窥", "Veil — Instant Screen Blackout & Privacy")
    }

    /// Renders a crisp monochrome template crescent matching the Veil app icon.
    /// Idle: clean crescent silhouette. Active: inverted rounded badge with the crescent punched out.
    private static func makeStatusBarIcon(active: Bool) -> NSImage {
        let size = NSSize(width: 18, height: 18)
        let image = NSImage(size: size, flipped: false) { rect in
            guard let ctx = NSGraphicsContext.current?.cgContext else { return false }
            let s = min(rect.width, rect.height)
            let center = CGPoint(x: rect.midX, y: rect.midY)

            ctx.saveGState()
            ctx.beginTransparencyLayer(auxiliaryInfo: nil)

            if active {
                // Solid rounded squircle badge with the crescent cleanly punched out
                let inset: CGFloat = 1.5
                let card = rect.insetBy(dx: inset, dy: inset)
                let path = CGPath(
                    roundedRect: card,
                    cornerWidth: card.width * 0.28,
                    cornerHeight: card.height * 0.28,
                    transform: nil
                )
                ctx.addPath(path)
                ctx.setFillColor(NSColor.black.cgColor)
                ctx.fillPath()

                let outerR = s * 0.28
                let shadowR = s * 0.24
                let shadowCenter = CGPoint(x: center.x + s * 0.085, y: center.y + s * 0.05)

                ctx.setBlendMode(.clear)
                ctx.fillEllipse(in: CGRect(
                    x: center.x - outerR,
                    y: center.y - outerR,
                    width: outerR * 2,
                    height: outerR * 2
                ))

                ctx.setBlendMode(.normal)
                ctx.setFillColor(NSColor.black.cgColor)
                ctx.fillEllipse(in: CGRect(
                    x: shadowCenter.x - shadowR,
                    y: shadowCenter.y - shadowR,
                    width: shadowR * 2,
                    height: shadowR * 2
                ))
            } else {
                // Pure crescent silhouette matching Veil's eclipse proportions
                let outerR = s * 0.36
                let shadowR = s * 0.32
                let shadowCenter = CGPoint(x: center.x + s * 0.11, y: center.y + s * 0.065)

                ctx.setFillColor(NSColor.black.cgColor)
                ctx.fillEllipse(in: CGRect(
                    x: center.x - outerR,
                    y: center.y - outerR,
                    width: outerR * 2,
                    height: outerR * 2
                ))

                ctx.setBlendMode(.clear)
                ctx.fillEllipse(in: CGRect(
                    x: shadowCenter.x - shadowR,
                    y: shadowCenter.y - shadowR,
                    width: shadowR * 2,
                    height: shadowR * 2
                ))
            }

            ctx.endTransparencyLayer()
            ctx.restoreGState()
            return true
        }
        image.isTemplate = true
        image.accessibilityDescription = "Veil"
        return image
    }

    private func setupPopover() {
        popover = NSPopover()
        popover.behavior = .transient
        popover.animates = true
        popover.contentViewController = NSHostingController(
            rootView: PopoverView(
                controller: controller,
                displayManager: controller.displayManager,
                onOpenSettings: { [weak self] tab in
                    self?.popover.performClose(nil)
                    self?.openSettingsWindow(tab: tab)
                },
                onQuit: { [weak self] in
                    self?.controller.shutdown()
                    NSApp.terminate(nil)
                }
            )
        )
    }

    @objc private func togglePopover(_ sender: Any?) {
        guard let button = statusItem.button else { return }
        // Power-user shortcut: Option-click status bar icon toggles Veil immediately
        if let event = NSApp.currentEvent, event.modifierFlags.contains(.option) {
            popover.performClose(sender)
            controller.toggleVeil()
            return
        }
        if popover.isShown {
            popover.performClose(sender)
        } else {
            controller.displayManager.refresh()
            controller.refreshPermissions()
            popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
            popover.contentViewController?.view.window?.makeKey()
        }
    }

    private func openSettingsWindow(tab: SettingsSection? = nil) {
        SettingsWindowController.show(
            controller: controller,
            displayManager: controller.displayManager,
            tab: tab
        )
    }
}
