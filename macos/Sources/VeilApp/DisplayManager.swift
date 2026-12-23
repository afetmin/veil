import AppKit
import CoreGraphics

struct DisplayInfo: Identifiable, Equatable {
    let displayID: CGDirectDisplayID
    let name: String
    let frame: CGRect          // AppKit bottom-left coordinates
    let pixelWidth: Int
    let pixelHeight: Int
    let isMain: Bool
    let isBuiltIn: Bool

    var id: String { String(displayID) }

    var resolutionLabel: String {
        "\(pixelWidth) × \(pixelHeight)"
    }
}

@MainActor
final class DisplayManager: ObservableObject {
    @Published private(set) var displays: [DisplayInfo] = []
    private var observer: NSObjectProtocol?

    var onDisplaysChanged: (([DisplayInfo]) -> Void)?

    init() {
        refresh()
        observer = NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in
                self?.refresh()
            }
        }
    }

    deinit {
        if let observer {
            NotificationCenter.default.removeObserver(observer)
        }
    }

    func refresh() {
        let screens = NSScreen.screens
        let mainID = CGMainDisplayID()

        var list: [DisplayInfo] = []
        for (index, screen) in screens.enumerated() {
            guard let num = screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber else {
                continue
            }
            let cgID = CGDirectDisplayID(num.uint32Value)
            let isBuiltIn = CGDisplayIsBuiltin(cgID) != 0
            let isMain = (cgID == mainID)

            let scale = screen.backingScaleFactor
            let pixelW = Int((screen.frame.width * scale).rounded())
            let pixelH = Int((screen.frame.height * scale).rounded())

            let localized = screen.localizedName.trimmingCharacters(in: .whitespacesAndNewlines)
            let name = localized.isEmpty
                ? (isBuiltIn ? L10n.tr("内建显示器", "Built-in Display") : L10n.tr("显示器 \(index + 1)", "Display \(index + 1)"))
                : localized

            list.append(DisplayInfo(
                displayID: cgID,
                name: name,
                frame: screen.frame,
                pixelWidth: pixelW,
                pixelHeight: pixelH,
                isMain: isMain,
                isBuiltIn: isBuiltIn
            ))
        }

        // Keep stable visual order: left-to-right, then top-to-bottom.
        list.sort { lhs, rhs in
            if abs(lhs.frame.minX - rhs.frame.minX) > 20 {
                return lhs.frame.minX < rhs.frame.minX
            }
            return lhs.frame.maxY > rhs.frame.maxY
        }

        self.displays = list
        onDisplaysChanged?(list)
    }

    func screen(for displayID: CGDirectDisplayID) -> NSScreen? {
        NSScreen.screens.first { screen in
            (screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value == displayID
        }
    }

    func targetDisplays(for config: VeilConfig) -> [DisplayInfo] {
        displays.filter { config.shouldVeil(displayID: $0.id) }
    }
}
