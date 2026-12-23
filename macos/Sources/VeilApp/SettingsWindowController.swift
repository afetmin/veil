import AppKit
import SwiftUI

@MainActor
final class SettingsWindowController: NSWindowController, NSWindowDelegate {
    private static var shared: SettingsWindowController?

    private let controller: VeilController
    private let displayManager: DisplayManager
    private var didEnterActivationPolicy = false

    static func show(
        controller: VeilController,
        displayManager: DisplayManager,
        tab: SettingsSection? = nil
    ) {
        if let tab {
            SettingsNavigation.shared.selectedTab = tab
        }

        if shared == nil {
            shared = SettingsWindowController(
                controller: controller,
                displayManager: displayManager
            )
        }

        shared?.present()
    }

    private init(controller: VeilController, displayManager: DisplayManager) {
        self.controller = controller
        self.displayManager = displayManager

        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: CGSize(width: 740, height: 560)),
            styleMask: [
                .titled,
                .closable,
                .resizable,
                .miniaturizable,
                .fullSizeContentView
            ],
            backing: .buffered,
            defer: false
        )

        super.init(window: window)
        configureWindow()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    private func configureWindow() {
        guard let window else { return }

        window.title = L10n.tr("Veil 设置", "Veil Settings")
        window.titleVisibility = .visible
        window.titlebarAppearsTransparent = false
        window.toolbarStyle = .automatic
        window.isMovableByWindowBackground = true
        window.setFrameAutosaveName("VeilSettingsWindow")
        window.minSize = NSSize(width: 660, height: 500)
        window.center()
        window.delegate = self

        let hostingController = NSHostingController(
            rootView: SettingsView(
                controller: controller,
                displayManager: displayManager
            )
        )
        window.contentViewController = hostingController
    }

    private func present() {
        if !didEnterActivationPolicy {
            didEnterActivationPolicy = true
            AppActivationPolicy.enter()
        } else {
            NSApp.activate(ignoringOtherApps: true)
        }

        controller.displayManager.refresh()
        controller.refreshPermissions()
        showWindow(nil)
        window?.makeKeyAndOrderFront(nil)
    }

    func windowDidBecomeKey(_ notification: Notification) {
        controller.displayManager.refresh()
        controller.refreshPermissions()
    }

    func windowWillClose(_ notification: Notification) {
        if didEnterActivationPolicy {
            didEnterActivationPolicy = false
            AppActivationPolicy.leave()
        }
        Self.shared = nil
    }
}
