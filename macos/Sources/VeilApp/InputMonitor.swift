import AppKit
import Carbon.HIToolbox
import Foundation
import IOKit.hid

/// Handles:
/// 1. System-wide global hotkeys via Carbon `RegisterEventHotKey` (zero permissions needed),
///    including an always-available zero-permission emergency restore chord (`⌃⌥⌘⎋`) while active.
/// 2. Physical-only hardware keyboard monitoring via `IOHIDManager` so AI Agent synthetic
///    keystrokes (`CGEventPost`) NEVER trigger wake-up in "Any Physical Key" mode.
@MainActor
final class InputMonitor {
    private static let hotKeySignature: OSType = 0x5645494C // "VEIL"
    private static let toggleHotKeyID: UInt32 = 1
    private static let wakeHotKeyID: UInt32 = 2
    private static let emergencyHotKeyID: UInt32 = 3

    static let emergencyHotkeySpec = HotkeySpec.defaultWake

    private var eventHandlerRef: EventHandlerRef?
    private var toggleHotKeyRef: EventHotKeyRef?
    private var wakeHotKeyRef: EventHotKeyRef?
    private var emergencyHotKeyRef: EventHotKeyRef?

    private var lastToggleSpec: HotkeySpec = .defaultToggle
    private var lastWakeSpec: HotkeySpec? = .defaultWake
    private var lastEnableSeparateWake = false
    private var isHotkeysSuspended = false
    private var isEmergencyActive = false

    private var hidManager: IOHIDManager?
    private var hidActive = false
    private var ignoreUntilUptime: TimeInterval = 0

    var onToggleHotKey: (() -> Void)?
    var onWakeHotKey: (() -> Void)?
    var onEmergencyHotKey: (() -> Void)?
    var onPhysicalKeyDown: ((_ hidUsage: UInt32) -> Void)?

    init() {
        installCarbonHandler()
    }

    deinit {
        if let ref = toggleHotKeyRef {
            UnregisterEventHotKey(ref)
        }
        if let ref = wakeHotKeyRef {
            UnregisterEventHotKey(ref)
        }
        if let ref = emergencyHotKeyRef {
            UnregisterEventHotKey(ref)
        }
        if let handler = eventHandlerRef {
            RemoveEventHandler(handler)
        }
        if let manager = hidManager {
            IOHIDManagerClose(manager, IOOptionBits(kIOHIDOptionsTypeNone))
        }
    }

    // MARK: - Carbon Global Hotkeys (Zero Permissions)

    @discardableResult
    func updateHotkeys(
        toggle: HotkeySpec,
        wake: HotkeySpec?,
        enableSeparateWake: Bool
    ) -> (toggleRegistered: Bool, wakeRegistered: Bool) {
        lastToggleSpec = toggle
        lastWakeSpec = wake
        lastEnableSeparateWake = enableSeparateWake

        return applyCurrentCarbonHotkeys()
    }

    func setEmergencyHotKeyActive(_ active: Bool) {
        isEmergencyActive = active
        syncEmergencyHotKey()
    }

    /// Temporarily unregisters Carbon global hotkeys (e.g. while recording a new shortcut)
    /// so pressing the current toggle shortcut doesn't accidentally black out the screen.
    func setHotkeysSuspended(_ suspended: Bool) {
        guard isHotkeysSuspended != suspended else { return }
        isHotkeysSuspended = suspended
        _ = applyCurrentCarbonHotkeys()
    }

    @discardableResult
    private func applyCurrentCarbonHotkeys() -> (toggleRegistered: Bool, wakeRegistered: Bool) {
        unregisterAllCarbonHotkeys()

        guard !isHotkeysSuspended else {
            return (true, true)
        }

        let toggleOK = registerCarbonHotKey(
            spec: lastToggleSpec,
            id: Self.toggleHotKeyID,
            targetRef: &toggleHotKeyRef
        )

        var wakeOK = true
        if lastEnableSeparateWake, let wakeSpec = lastWakeSpec, wakeSpec != lastToggleSpec {
            wakeOK = registerCarbonHotKey(
                spec: wakeSpec,
                id: Self.wakeHotKeyID,
                targetRef: &wakeHotKeyRef
            )
        }

        syncEmergencyHotKey()
        return (toggleOK, wakeOK)
    }

    private func syncEmergencyHotKey() {
        if let ref = emergencyHotKeyRef {
            UnregisterEventHotKey(ref)
            emergencyHotKeyRef = nil
        }
        guard isEmergencyActive, !isHotkeysSuspended else { return }

        let emergency = Self.emergencyHotkeySpec
        // Avoid duplicate registration if toggle or separate wake hotkey already uses this chord
        if emergency == lastToggleSpec { return }
        if lastEnableSeparateWake, let wakeSpec = lastWakeSpec, emergency == wakeSpec { return }

        _ = registerCarbonHotKey(
            spec: emergency,
            id: Self.emergencyHotKeyID,
            targetRef: &emergencyHotKeyRef
        )
    }

    private func unregisterAllCarbonHotkeys() {
        if let ref = toggleHotKeyRef {
            UnregisterEventHotKey(ref)
            toggleHotKeyRef = nil
        }
        if let ref = wakeHotKeyRef {
            UnregisterEventHotKey(ref)
            wakeHotKeyRef = nil
        }
        if let ref = emergencyHotKeyRef {
            UnregisterEventHotKey(ref)
            emergencyHotKeyRef = nil
        }
    }

    private func installCarbonHandler() {
        var eventSpec = EventTypeSpec(
            eventClass: OSType(kEventClassKeyboard),
            eventKind: UInt32(kEventHotKeyPressed)
        )
        let selfPtr = Unmanaged.passUnretained(self).toOpaque()
        let callback: EventHandlerUPP = { _, event, userData in
            guard let event, let userData else { return noErr }
            var hkID = EventHotKeyID()
            let status = GetEventParameter(
                event,
                EventParamName(kEventParamDirectObject),
                EventParamType(typeEventHotKeyID),
                nil,
                MemoryLayout<EventHotKeyID>.size,
                nil,
                &hkID
            )
            guard status == noErr, hkID.signature == InputMonitor.hotKeySignature else {
                return noErr
            }
            let monitor = Unmanaged<InputMonitor>.fromOpaque(userData).takeUnretainedValue()
            let id = hkID.id
            DispatchQueue.main.async {
                if id == InputMonitor.toggleHotKeyID {
                    monitor.onToggleHotKey?()
                } else if id == InputMonitor.wakeHotKeyID {
                    monitor.onWakeHotKey?()
                } else if id == InputMonitor.emergencyHotKeyID {
                    monitor.onEmergencyHotKey?()
                }
            }
            return noErr
        }

        InstallEventHandler(
            GetApplicationEventTarget(),
            callback,
            1,
            &eventSpec,
            selfPtr,
            &eventHandlerRef
        )
    }

    @discardableResult
    private func registerCarbonHotKey(
        spec: HotkeySpec,
        id: UInt32,
        targetRef: inout EventHotKeyRef?
    ) -> Bool {
        let hotKeyID = EventHotKeyID(signature: Self.hotKeySignature, id: id)
        let carbonMods = Self.carbonModifiers(from: spec.modifiers)
        let status = RegisterEventHotKey(
            spec.keyCode,
            carbonMods,
            hotKeyID,
            GetApplicationEventTarget(),
            0,
            &targetRef
        )
        return status == noErr
    }

    static func carbonModifiers(from mask: UInt32) -> UInt32 {
        var result: UInt32 = 0
        if (mask & HotkeySpec.modMeta) != 0  { result |= UInt32(cmdKey) }
        if (mask & HotkeySpec.modAlt) != 0   { result |= UInt32(optionKey) }
        if (mask & HotkeySpec.modCtrl) != 0  { result |= UInt32(controlKey) }
        if (mask & HotkeySpec.modShift) != 0 { result |= UInt32(shiftKey) }
        return result
    }

    // MARK: - Physical Keyboard HID Monitoring (Ignores Synthetic Agent Input)

    static var hasInputMonitoringPermission: Bool {
        IOHIDCheckAccess(kIOHIDRequestTypeListenEvent) == kIOHIDAccessTypeGranted
    }

    @discardableResult
    static func requestInputMonitoringPermission() -> Bool {
        let granted = IOHIDRequestAccess(kIOHIDRequestTypeListenEvent)
        if !granted, let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent") {
            NSWorkspace.shared.open(url)
        }
        return granted
    }

    /// Starts physical hardware keyboard listening with a short grace window so releasing
    /// the toggle hotkey keys doesn't immediately wake the screen.
    func startPhysicalKeyboardListening(graceSeconds: TimeInterval = 0.35) {
        ignoreUntilUptime = ProcessInfo.processInfo.systemUptime + graceSeconds
        guard !hidActive else { return }
        guard Self.hasInputMonitoringPermission else { return }

        let manager = IOHIDManagerCreate(kCFAllocatorDefault, IOOptionBits(kIOHIDOptionsTypeNone))
        let matchDict: [String: Any] = [
            kIOHIDDeviceUsagePageKey as String: kHIDPage_GenericDesktop,
            kIOHIDDeviceUsageKey as String: kHIDUsage_GD_Keyboard
        ]
        IOHIDManagerSetDeviceMatching(manager, matchDict as CFDictionary)

        let selfPtr = Unmanaged.passUnretained(self).toOpaque()
        let callback: IOHIDValueCallback = { context, _, _, value in
            guard let context else { return }
            let intVal = IOHIDValueGetIntegerValue(value)
            guard intVal == 1 else { return } // Key down only

            let element = IOHIDValueGetElement(value)
            let usagePage = IOHIDElementGetUsagePage(element)
            let usage = IOHIDElementGetUsage(element)

            // Standard USB HID Keyboard/Keypad usage page (0x07), real key codes 0x04..0xE7
            guard usagePage == UInt32(kHIDPage_KeyboardOrKeypad),
                  usage >= 0x04 && usage <= 0xE7
            else { return }

            let monitor = Unmanaged<InputMonitor>.fromOpaque(context).takeUnretainedValue()
            DispatchQueue.main.async {
                monitor.handlePhysicalHIDKey(usage: usage)
            }
        }

        IOHIDManagerRegisterInputValueCallback(manager, callback, selfPtr)
        IOHIDManagerScheduleWithRunLoop(manager, CFRunLoopGetMain(), CFRunLoopMode.defaultMode.rawValue)

        let openResult = IOHIDManagerOpen(manager, IOOptionBits(kIOHIDOptionsTypeNone))
        if openResult == kIOReturnSuccess {
            self.hidManager = manager
            self.hidActive = true
        } else {
            IOHIDManagerUnscheduleFromRunLoop(manager, CFRunLoopGetMain(), CFRunLoopMode.defaultMode.rawValue)
        }
    }

    func stopPhysicalKeyboardListening() {
        guard hidActive, let manager = hidManager else { return }
        IOHIDManagerUnscheduleFromRunLoop(manager, CFRunLoopGetMain(), CFRunLoopMode.defaultMode.rawValue)
        IOHIDManagerClose(manager, IOOptionBits(kIOHIDOptionsTypeNone))
        hidManager = nil
        hidActive = false
    }

    private func handlePhysicalHIDKey(usage: UInt32) {
        if ProcessInfo.processInfo.systemUptime < ignoreUntilUptime {
            return
        }
        onPhysicalKeyDown?(usage)
    }
}
