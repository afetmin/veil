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
    private var statusItem: NSStatusItem!
    private var popover: NSPopover!
    private var controller: VeilController!
    private var cancellables: Set<AnyCancellable> = []

    static func main() {
        let app = NSApplication.shared
        let delegate = VeilAppDelegate()
        app.delegate = delegate
        app.run()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.accessory)

        controller = VeilController()
        setupStatusItem()
        setupPopover()

        controller.$isActive
            .receive(on: RunLoop.main)
            .sink { [weak self] active in
                self?.updateStatusIcon(active: active)
            }
            .store(in: &cancellables)
    }

    func applicationWillTerminate(_ notification: Notification) {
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
        let symbolName = active ? "eye.slash.fill" : "moon.stars"
        if let image = NSImage(systemSymbolName: symbolName, accessibilityDescription: "Veil") {
            let config = NSImage.SymbolConfiguration(pointSize: 14, weight: .medium)
            let configured = image.withSymbolConfiguration(config) ?? image
            configured.isTemplate = true
            button.image = configured
        }
        button.toolTip = active ? "Veil（遮屏中）— 点击管理" : "Veil — 一键息屏与防窥"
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
