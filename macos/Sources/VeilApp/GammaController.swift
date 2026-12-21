import CoreGraphics
import Foundation

/// Pure Black Mode engine (Umbra-style):
/// Layer 1: Zeroes per-display hardware Gamma LUT via CoreGraphics (applies at scanout,
///          AFTER ScreenCaptureKit / VNC / Agent capture APIs).
/// Layer 2: Optionally drops built-in panel backlight brightness to 0.0 via DisplayServices
///          so LCD panels have zero backlight bleed, restoring exact prior level on wake.
final class GammaController {
    private struct SavedGamma {
        let red: [CGGammaValue]
        let green: [CGGammaValue]
        let blue: [CGGammaValue]
    }

    private typealias GetBrightnessFn = @convention(c) (CGDirectDisplayID, UnsafeMutablePointer<Float>) -> Int32
    private typealias SetBrightnessFn = @convention(c) (CGDirectDisplayID, Float) -> Int32

    private var savedGammas: [CGDirectDisplayID: SavedGamma] = [:]
    private var savedBrightness: [CGDirectDisplayID: Float] = [:]
    private var activeDisplayIDs: Set<CGDirectDisplayID> = []
    private var keepAliveTimer: Timer?

    private let getBrightnessFn: GetBrightnessFn?
    private let setBrightnessFn: SetBrightnessFn?
    private var displayServicesHandle: UnsafeMutableRawPointer?

    init() {
        // Soft-load DisplayServices private framework for built-in Apple backlight control.
        // Fails gracefully if unavailable on future macOS versions; Gamma LUT still works 100%.
        let path = "/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices"
        if let handle = dlopen(path, RTLD_LAZY) {
            self.displayServicesHandle = handle
            if let getSym = dlsym(handle, "DisplayServicesGetBrightness") {
                self.getBrightnessFn = unsafeBitCast(getSym, to: GetBrightnessFn.self)
            } else {
                self.getBrightnessFn = nil
            }
            if let setSym = dlsym(handle, "DisplayServicesSetBrightness") {
                self.setBrightnessFn = unsafeBitCast(setSym, to: SetBrightnessFn.self)
            } else {
                self.setBrightnessFn = nil
            }
        } else {
            self.displayServicesHandle = nil
            self.getBrightnessFn = nil
            self.setBrightnessFn = nil
        }
    }

    deinit {
        restoreAll()
        if let handle = displayServicesHandle {
            dlclose(handle)
        }
    }

    func blackOut(displayIDs: [CGDirectDisplayID], dimBacklight: Bool) {
        let targetSet = Set(displayIDs)

        // Restore any previously blacked displays no longer in target set
        for existing in activeDisplayIDs where !targetSet.contains(existing) {
            restoreDisplay(existing)
        }

        for id in displayIDs {
            if savedGammas[id] == nil {
                savedGammas[id] = captureGamma(for: id)
            }
            if dimBacklight && savedBrightness[id] == nil {
                if let current = readBrightness(for: id), current > 0.01 {
                    savedBrightness[id] = current
                }
            }
            applyZeroGamma(for: id)
            if dimBacklight && savedBrightness[id] != nil {
                writeBrightness(0.0, for: id)
            }
            activeDisplayIDs.insert(id)
        }

        startKeepAliveTimer(dimBacklight: dimBacklight)
    }

    func restoreAll() {
        stopKeepAliveTimer()
        let ids = Array(activeDisplayIDs)
        for id in ids {
            restoreDisplay(id)
        }
        activeDisplayIDs.removeAll()
        savedGammas.removeAll()
        savedBrightness.removeAll()
    }

    /// Emergency crash-recovery restoration invoked on startup if a previous run died while blacked out.
    func recoverFromUncleanExit(displayIDs: [CGDirectDisplayID]) {
        CGDisplayRestoreColorSyncSettings()
        for id in displayIDs {
            if let current = readBrightness(for: id), current < 0.05 {
                writeBrightness(0.5, for: id)
            }
        }
    }

    private func restoreDisplay(_ id: CGDirectDisplayID) {
        if let saved = savedGammas.removeValue(forKey: id), !saved.red.isEmpty {
            let count = UInt32(saved.red.count)
            saved.red.withUnsafeBufferPointer { r in
                saved.green.withUnsafeBufferPointer { g in
                    saved.blue.withUnsafeBufferPointer { b in
                        _ = CGSetDisplayTransferByTable(
                            id,
                            count,
                            r.baseAddress,
                            g.baseAddress,
                            b.baseAddress
                        )
                    }
                }
            }
        } else {
            // Fallback: linear identity ramp
            let ramp = (0..<256).map { CGGammaValue($0) / 255.0 }
            ramp.withUnsafeBufferPointer { buf in
                _ = CGSetDisplayTransferByTable(id, 256, buf.baseAddress, buf.baseAddress, buf.baseAddress)
            }
        }

        if let prev = savedBrightness.removeValue(forKey: id) {
            writeBrightness(prev, for: id)
        }
        activeDisplayIDs.remove(id)
    }

    private func captureGamma(for id: CGDirectDisplayID) -> SavedGamma {
        let capacity: UInt32 = 256
        var red = [CGGammaValue](repeating: 0, count: Int(capacity))
        var green = [CGGammaValue](repeating: 0, count: Int(capacity))
        var blue = [CGGammaValue](repeating: 0, count: Int(capacity))
        var sampleCount: UInt32 = 0

        let err = CGGetDisplayTransferByTable(id, capacity, &red, &green, &blue, &sampleCount)
        if err == .success && sampleCount > 0 {
            let n = Int(sampleCount)
            return SavedGamma(
                red: Array(red.prefix(n)),
                green: Array(green.prefix(n)),
                blue: Array(blue.prefix(n))
            )
        }
        let identity = (0..<256).map { CGGammaValue($0) / 255.0 }
        return SavedGamma(red: identity, green: identity, blue: identity)
    }

    private func applyZeroGamma(for id: CGDirectDisplayID) {
        let zeros = [CGGammaValue](repeating: 0.0, count: 256)
        zeros.withUnsafeBufferPointer { buf in
            _ = CGSetDisplayTransferByTable(id, 256, buf.baseAddress, buf.baseAddress, buf.baseAddress)
        }
    }

    private func readBrightness(for id: CGDirectDisplayID) -> Float? {
        guard let fn = getBrightnessFn else { return nil }
        var value: Float = 0
        guard fn(id, &value) == 0 else { return nil }
        return value
    }

    private func writeBrightness(_ value: Float, for id: CGDirectDisplayID) {
        guard let fn = setBrightnessFn else { return }
        _ = fn(id, max(0.0, min(1.0, value)))
    }

    /// Periodically re-asserts zeroed gamma while active so Night Shift / True Tone transitions
    /// cannot unexpectedly reveal the screen mid-task.
    private func startKeepAliveTimer(dimBacklight: Bool) {
        stopKeepAliveTimer()
        guard !activeDisplayIDs.isEmpty else { return }
        keepAliveTimer = Timer.scheduledTimer(withTimeInterval: 2.0, repeats: true) { [weak self] _ in
            guard let self else { return }
            for id in self.activeDisplayIDs {
                self.applyZeroGamma(for: id)
                if dimBacklight && self.savedBrightness[id] != nil {
                    self.writeBrightness(0.0, for: id)
                }
            }
        }
    }

    private func stopKeepAliveTimer() {
        keepAliveTimer?.invalidate()
        keepAliveTimer = nil
    }
}
