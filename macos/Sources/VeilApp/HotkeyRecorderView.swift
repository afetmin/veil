import AppKit
import Carbon.HIToolbox
import SwiftUI

struct HotkeyRecorderView: View {
    let hotkey: HotkeySpec
    var onRecordingChange: ((Bool) -> Void)? = nil
    let onChange: (HotkeySpec) -> Void

    @State private var isRecording = false
    @State private var isHovered = false
    @State private var monitor: Any?

    var body: some View {
        Button {
            if isRecording {
                stopRecording()
            } else {
                startRecording()
            }
        } label: {
            HStack(spacing: 6) {
                if isRecording {
                    Circle()
                        .fill(Color.accentColor)
                        .frame(width: 6, height: 6)
                    Text(L10n.tr("按下组合键 · Esc 取消", "Press shortcut · Esc to cancel"))
                        .font(.system(size: 11.5, weight: .medium))
                        .foregroundStyle(Color.accentColor)
                } else {
                    Text(hotkey.label)
                        .font(.system(size: 12, weight: .semibold, design: .rounded))
                        .foregroundStyle(.primary)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .frame(minWidth: 114)
            .background(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .fill(
                        isRecording
                            ? Color.accentColor.opacity(0.14)
                            : (isHovered ? Color.primary.opacity(0.06) : Color(nsColor: .controlBackgroundColor))
                    )
            )
            .overlay(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .strokeBorder(
                        isRecording
                            ? Color.accentColor
                            : (isHovered ? Color.primary.opacity(0.24) : Color.primary.opacity(0.14)),
                        lineWidth: isRecording ? 1.2 : 0.8
                    )
            )
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            isHovered = hovering
        }
        .help(
            isRecording
                ? L10n.tr("请直接按下新的组合键，按 Esc 取消", "Press a new key combination, or Esc to cancel")
                : L10n.tr("点击后按下组合键即可修改快捷键", "Click and press a key combination to change shortcut")
        )
        .onDisappear {
            stopRecording()
        }
    }

    private func startRecording() {
        stopRecording()
        isRecording = true
        onRecordingChange?(true)

        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            // Pure Escape cancels recording
            let mods = Self.modifierMask(from: event.modifierFlags)
            if event.keyCode == UInt16(kVK_Escape) && mods == 0 {
                stopRecording()
                return nil
            }

            // Require at least one modifier or a function key (F1..F19) for system-wide safety
            let isFunctionKey = Self.isFunctionKey(event.keyCode)
            if mods == 0 && !isFunctionKey {
                NSSound.beep()
                return nil
            }

            let label = Self.formatLabel(keyCode: event.keyCode, modifiers: mods)
            let spec = HotkeySpec(keyCode: UInt32(event.keyCode), modifiers: mods, label: label)
            stopRecording()
            onChange(spec)
            return nil
        }
    }

    private func stopRecording() {
        let wasRecording = isRecording
        if let monitor {
            NSEvent.removeMonitor(monitor)
            self.monitor = nil
        }
        isRecording = false
        if wasRecording {
            onRecordingChange?(false)
        }
    }

    private static func modifierMask(from flags: NSEvent.ModifierFlags) -> UInt32 {
        var mask: UInt32 = 0
        if flags.contains(.command) { mask |= HotkeySpec.modMeta }
        if flags.contains(.option)  { mask |= HotkeySpec.modAlt }
        if flags.contains(.control) { mask |= HotkeySpec.modCtrl }
        if flags.contains(.shift)   { mask |= HotkeySpec.modShift }
        return mask
    }

    private static func isFunctionKey(_ code: UInt16) -> Bool {
        let fKeys: Set<Int> = [
            kVK_F1, kVK_F2, kVK_F3, kVK_F4, kVK_F5, kVK_F6,
            kVK_F7, kVK_F8, kVK_F9, kVK_F10, kVK_F11, kVK_F12,
            kVK_F13, kVK_F14, kVK_F15, kVK_F16, kVK_F17, kVK_F18, kVK_F19
        ]
        return fKeys.contains(Int(code))
    }

    static func formatLabel(keyCode: UInt16, modifiers: UInt32) -> String {
        var out = ""
        if (modifiers & HotkeySpec.modCtrl) != 0  { out += "⌃" }
        if (modifiers & HotkeySpec.modAlt) != 0   { out += "⌥" }
        if (modifiers & HotkeySpec.modShift) != 0 { out += "⇧" }
        if (modifiers & HotkeySpec.modMeta) != 0  { out += "⌘" }
        out += keyName(for: Int(keyCode))
        return out
    }

    private static func keyName(for code: Int) -> String {
        switch code {
        case kVK_ANSI_A: return "A"
        case kVK_ANSI_B: return "B"
        case kVK_ANSI_C: return "C"
        case kVK_ANSI_D: return "D"
        case kVK_ANSI_E: return "E"
        case kVK_ANSI_F: return "F"
        case kVK_ANSI_G: return "G"
        case kVK_ANSI_H: return "H"
        case kVK_ANSI_I: return "I"
        case kVK_ANSI_J: return "J"
        case kVK_ANSI_K: return "K"
        case kVK_ANSI_L: return "L"
        case kVK_ANSI_M: return "M"
        case kVK_ANSI_N: return "N"
        case kVK_ANSI_O: return "O"
        case kVK_ANSI_P: return "P"
        case kVK_ANSI_Q: return "Q"
        case kVK_ANSI_R: return "R"
        case kVK_ANSI_S: return "S"
        case kVK_ANSI_T: return "T"
        case kVK_ANSI_U: return "U"
        case kVK_ANSI_V: return "V"
        case kVK_ANSI_W: return "W"
        case kVK_ANSI_X: return "X"
        case kVK_ANSI_Y: return "Y"
        case kVK_ANSI_Z: return "Z"
        case kVK_ANSI_0: return "0"
        case kVK_ANSI_1: return "1"
        case kVK_ANSI_2: return "2"
        case kVK_ANSI_3: return "3"
        case kVK_ANSI_4: return "4"
        case kVK_ANSI_5: return "5"
        case kVK_ANSI_6: return "6"
        case kVK_ANSI_7: return "7"
        case kVK_ANSI_8: return "8"
        case kVK_ANSI_9: return "9"
        case kVK_ANSI_Minus: return "-"
        case kVK_ANSI_Equal: return "="
        case kVK_ANSI_LeftBracket: return "["
        case kVK_ANSI_RightBracket: return "]"
        case kVK_ANSI_Backslash: return "\\"
        case kVK_ANSI_Semicolon: return ";"
        case kVK_ANSI_Quote: return "'"
        case kVK_ANSI_Comma: return ","
        case kVK_ANSI_Period: return "."
        case kVK_ANSI_Slash: return "/"
        case kVK_ANSI_Grave: return "`"
        case kVK_Space: return "Space"
        case kVK_Return: return "↩"
        case kVK_Tab: return "⇥"
        case kVK_Delete: return "⌫"
        case kVK_ForwardDelete: return "⌦"
        case kVK_Escape: return "⎋"
        case kVK_Home: return "↖"
        case kVK_End: return "↘"
        case kVK_PageUp: return "⇞"
        case kVK_PageDown: return "⇟"
        case kVK_LeftArrow: return "←"
        case kVK_RightArrow: return "→"
        case kVK_UpArrow: return "↑"
        case kVK_DownArrow: return "↓"
        case kVK_F1: return "F1"
        case kVK_F2: return "F2"
        case kVK_F3: return "F3"
        case kVK_F4: return "F4"
        case kVK_F5: return "F5"
        case kVK_F6: return "F6"
        case kVK_F7: return "F7"
        case kVK_F8: return "F8"
        case kVK_F9: return "F9"
        case kVK_F10: return "F10"
        case kVK_F11: return "F11"
        case kVK_F12: return "F12"
        case kVK_F13: return "F13"
        case kVK_F14: return "F14"
        case kVK_F15: return "F15"
        case kVK_F16: return "F16"
        case kVK_F17: return "F17"
        case kVK_F18: return "F18"
        case kVK_F19: return "F19"
        default: return "Key\(code)"
        }
    }
}
