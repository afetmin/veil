import AppKit
import Foundation
import ServiceManagement

@MainActor
final class VeilController: ObservableObject {
    @Published var config: VeilConfig
    @Published private(set) var isActive: Bool = false
    @Published private(set) var activeDisplayCount: Int = 0
    @Published private(set) var activeOverlayWindowIDs: [UInt32] = []
    @Published private(set) var hasInputMonitoring: Bool = InputMonitor.hasInputMonitoringPermission
    @Published private(set) var toggleHotkeyConflict: Bool = false
    @Published private(set) var wakeHotkeyConflict: Bool = false
    @Published var launchAtLogin: Bool = false

    let displayManager = DisplayManager()
    private let core = CoreBridge()
    private let gammaController = GammaController()
    private let stealthManager = StealthOverlayManager()
    private let inputMonitor = InputMonitor()

    private var sigIntSource: DispatchSourceSignal?
    private var sigTermSource: DispatchSourceSignal?
    private var workspaceObservers: [NSObjectProtocol] = []
    private var distributedObservers: [NSObjectProtocol] = []

    var runtimePath: String { core.runtimePath }
    var configPath: String { core.configPath }

    init() {
        let loaded = core.loadConfig()
        self.config = loaded
        self.launchAtLogin = (SMAppService.mainApp.status == .enabled)

        // Crash recovery: if a previous run exited abnormally while hardware Gamma/DDC was active
        if core.hasPendingRecovery {
            let ids = displayManager.displays.map { $0.displayID }
            gammaController.recoverFromUncleanExit(displayIDs: ids)
            core.clearRecovery()
        }

        wireCallbacks()
        applyHotkeys()
        installSignalHandlers()
        installSystemSafetyObservers()
    }

    func shutdown() {
        deactivateVeil()
        inputMonitor.stopPhysicalKeyboardListening()
        removeSystemSafetyObservers()
    }

    func refreshPermissions() {
        hasInputMonitoring = InputMonitor.hasInputMonitoringPermission
    }

    func requestInputMonitoring() {
        _ = InputMonitor.requestInputMonitoringPermission()
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.0) { [weak self] in
            self?.refreshPermissions()
        }
    }

    func setHotkeysSuspended(_ suspended: Bool) {
        inputMonitor.setHotkeysSuspended(suspended)
    }

    func updateConfig(_ mutate: (inout VeilConfig) -> Void) {
        var next = config
        mutate(&next)
        guard next != config else { return }
        config = next
        core.saveConfig(next)
        applyHotkeys()

        // Live-update active veil if settings changed while active
        if isActive {
            applyActiveVeil()
        }
    }

    func resetToDefaults() {
        let defaults = VeilConfig()
        guard defaults != config else { return }
        config = defaults
        core.saveConfig(defaults)
        applyHotkeys()
        if isActive {
            applyActiveVeil()
        }
    }

    func toggleDisplaySelection(_ displayID: String) {
        updateConfig { cfg in
            if cfg.displayScope == .all {
                // Switching from All -> Selected: select everything except the clicked display
                let allIDs = displayManager.displays.map { $0.id }
                var next = allIDs.filter { $0 != displayID }
                if next.isEmpty {
                    next = [displayID]
                }
                cfg.displayScope = .selected
                cfg.selectedDisplayIds = next
            } else {
                if let idx = cfg.selectedDisplayIds.firstIndex(of: displayID) {
                    cfg.selectedDisplayIds.remove(at: idx)
                    if cfg.selectedDisplayIds.isEmpty {
                        // Never allow empty selection; keep at least this display
                        cfg.selectedDisplayIds = [displayID]
                    }
                } else {
                    cfg.selectedDisplayIds.append(displayID)
                    let allIDs = Set(displayManager.displays.map { $0.id })
                    if Set(cfg.selectedDisplayIds) == allIDs && allIDs.count > 1 {
                        cfg.displayScope = .all
                    }
                }
            }
        }
    }

    func setLaunchAtLogin(_ enabled: Bool) {
        do {
            if enabled {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
            launchAtLogin = (SMAppService.mainApp.status == .enabled)
        } catch {
            launchAtLogin = (SMAppService.mainApp.status == .enabled)
        }
    }

    func toggleVeil() {
        if isActive {
            deactivateVeil()
        } else {
            activateVeil()
        }
    }

    func activateVeil() {
        let targets = displayManager.targetDisplays(for: config)
        guard !targets.isEmpty else { return }

        isActive = true
        core.isActive = true
        core.resetEscapeCounter()

        applyActiveVeil()

        // Always arm zero-permission emergency restore hotkey (⌃⌥⌘⎋) while active
        inputMonitor.setEmergencyHotKeyActive(true)

        // Start physical-only keyboard listener if permission is available
        refreshPermissions()
        inputMonitor.startPhysicalKeyboardListening(graceSeconds: 0.35)
    }

    func deactivateVeil() {
        guard isActive || !activeOverlayWindowIDs.isEmpty else { return }
        isActive = false
        core.isActive = false
        activeDisplayCount = 0
        activeOverlayWindowIDs = []

        gammaController.restoreAll()
        stealthManager.hideAll(fadeDurationMs: config.fadeDurationMs)
        inputMonitor.setEmergencyHotKeyActive(false)
        inputMonitor.stopPhysicalKeyboardListening()

        core.clearRecovery()
        core.writeRuntimeState(active: false, mode: config.mode, displayIDs: [], overlayWindowIDs: [])
    }

    private func applyActiveVeil() {
        let targets = displayManager.targetDisplays(for: config)
        guard !targets.isEmpty else {
            deactivateVeil()
            return
        }
        let displayIDs = targets.map { UInt32($0.displayID) }
        activeDisplayCount = targets.count

        switch config.mode {
        case .pureBlack:
            stealthManager.hideAll(fadeDurationMs: 0)
            activeOverlayWindowIDs = []
            core.markRecoveryActive(displayIDs: displayIDs)
            gammaController.blackOut(
                displayIDs: targets.map { $0.displayID },
                dimBacklight: config.ddcDimBacklight
            )
            core.writeRuntimeState(
                active: true,
                mode: .pureBlack,
                displayIDs: displayIDs,
                overlayWindowIDs: []
            )

        case .stealth:
            gammaController.restoreAll()
            core.clearRecovery()
            let windowIDs = stealthManager.show(
                displays: targets,
                displayManager: displayManager,
                config: config
            )
            activeOverlayWindowIDs = windowIDs
            core.writeRuntimeState(
                active: true,
                mode: .stealth,
                displayIDs: displayIDs,
                overlayWindowIDs: windowIDs
            )
        }
    }

    private func wireCallbacks() {
        inputMonitor.onToggleHotKey = { [weak self] in
            self?.toggleVeil()
        }

        inputMonitor.onWakeHotKey = { [weak self] in
            guard let self, self.isActive else { return }
            self.deactivateVeil()
        }

        inputMonitor.onEmergencyHotKey = { [weak self] in
            guard let self, self.isActive else { return }
            self.deactivateVeil()
        }

        inputMonitor.onPhysicalKeyDown = { [weak self] hidUsage in
            guard let self, self.isActive else { return }

            // Emergency triple-Esc always wakes when Input Monitoring is granted (USB HID Escape = 0x29)
            if hidUsage == 0x29 {
                let nowMs = UInt64(Date().timeIntervalSince1970 * 1000)
                if self.core.registerEscapePress(nowMs: nowMs) {
                    self.deactivateVeil()
                    return
                }
            }

            if self.config.wakeMode == .anyPhysicalKey {
                // Ignore pure modifier-only presses (0xE0..0xE7) so holding Command/Option alone doesn't flicker
                if hidUsage < 0xE0 || hidUsage > 0xE7 {
                    self.deactivateVeil()
                }
            }
        }

        displayManager.onDisplaysChanged = { [weak self] _ in
            guard let self, self.isActive else { return }
            self.applyActiveVeil()
        }
    }

    private func applyHotkeys() {
        let enableSeparate = (config.wakeMode == .specificKey && config.useSeparateWakeHotkey)
        let result = inputMonitor.updateHotkeys(
            toggle: config.toggleHotkey,
            wake: config.wakeHotkey,
            enableSeparateWake: enableSeparate
        )
        toggleHotkeyConflict = !result.toggleRegistered
        wakeHotkeyConflict = enableSeparate && !result.wakeRegistered
    }

    private func installSystemSafetyObservers() {
        // Auto-restore displays before sleep, screen sleep, fast user switch, or screen lock
        // so the macOS Lock Screen is never kept blacked out while Secure Input blocks hotkeys.
        let wsCenter = NSWorkspace.shared.notificationCenter
        let wsNames: [NSNotification.Name] = [
            NSWorkspace.willSleepNotification,
            NSWorkspace.screensDidSleepNotification,
            NSWorkspace.sessionDidResignActiveNotification
        ]
        for name in wsNames {
            let token = wsCenter.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor in
                    guard let self, self.isActive else { return }
                    self.deactivateVeil()
                }
            }
            workspaceObservers.append(token)
        }

        let lockToken = DistributedNotificationCenter.default().addObserver(
            forName: Notification.Name("com.apple.screenIsLocked"),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in
                guard let self, self.isActive else { return }
                self.deactivateVeil()
            }
        }
        distributedObservers.append(lockToken)
    }

    private func removeSystemSafetyObservers() {
        let wsCenter = NSWorkspace.shared.notificationCenter
        for token in workspaceObservers {
            wsCenter.removeObserver(token)
        }
        workspaceObservers.removeAll()

        let distCenter = DistributedNotificationCenter.default()
        for token in distributedObservers {
            distCenter.removeObserver(token)
        }
        distributedObservers.removeAll()
    }

    private func installSignalHandlers() {
        signal(SIGINT, SIG_IGN)
        signal(SIGTERM, SIG_IGN)

        let intSrc = DispatchSource.makeSignalSource(signal: SIGINT, queue: .main)
        intSrc.setEventHandler { [weak self] in
            self?.shutdown()
            NSApp.terminate(nil)
        }
        intSrc.resume()
        self.sigIntSource = intSrc

        let termSrc = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .main)
        termSrc.setEventHandler { [weak self] in
            self?.shutdown()
            NSApp.terminate(nil)
        }
        termSrc.resume()
        self.sigTermSource = termSrc
    }
}
