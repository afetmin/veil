#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
APP_DIR="$DIST_DIR/Veil.app"

echo "==> [1/5] Building veil-core (Rust release staticlib)..."
cd "$ROOT_DIR"
cargo build -p veil-core --release

echo "==> [2/5] Building VeilApp (Swift release)..."
cd "$ROOT_DIR/macos"
swift build -c release

BIN_PATH="$(swift build -c release --show-bin-path)/Veil"

echo "==> [3/5] Generating minimalist macOS AppIcon.icns..."
ICONSET_DIR="$DIST_DIR/AppIcon.iconset"
rm -rf "$ICONSET_DIR"
mkdir -p "$ICONSET_DIR"

swift - "$ICONSET_DIR" <<'SWIFT'
import AppKit
import CoreGraphics

let outDir = CommandLine.arguments[1]
let sizes: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512)
]

for (name, px) in sizes {
    let s = CGFloat(px)
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: px,
        pixelsHigh: px,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    )!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let ctx = NSGraphicsContext.current!.cgContext

    // macOS squircle-like rounded card inside standard inset
    let inset = s * 0.08
    let card = CGRect(x: inset, y: inset, width: s - inset * 2, height: s - inset * 2)
    let radius = card.width * 0.225
    let path = CGPath(roundedRect: card, cornerWidth: radius, cornerHeight: radius, transform: nil)

    ctx.saveGState()
    ctx.addPath(path)
    ctx.clip()

    // Deep obsidian gradient backdrop
    let cs = CGColorSpaceCreateDeviceRGB()
    let bgGrad = CGGradient(
        colorsSpace: cs,
        colors: [
            CGColor(red: 0.11, green: 0.13, blue: 0.20, alpha: 1.0),
            CGColor(red: 0.04, green: 0.05, blue: 0.08, alpha: 1.0)
        ] as CFArray,
        locations: [0.0, 1.0]
    )!
    ctx.drawLinearGradient(bgGrad, start: CGPoint(x: s * 0.5, y: s), end: CGPoint(x: s * 0.5, y: 0), options: [])

    // Subtle eclipse halo
    let halo = CGGradient(
        colorsSpace: cs,
        colors: [
            CGColor(red: 0.45, green: 0.62, blue: 0.98, alpha: 0.32),
            CGColor(red: 0.45, green: 0.62, blue: 0.98, alpha: 0.0)
        ] as CFArray,
        locations: [0.0, 1.0]
    )!
    let center = CGPoint(x: s * 0.5, y: s * 0.5)
    ctx.drawRadialGradient(halo, startCenter: center, startRadius: s * 0.14, endCenter: center, endRadius: s * 0.42, options: [])

    // Silver-white crescent / veil eclipse disc
    let outerR = s * 0.24
    ctx.setFillColor(CGColor(red: 0.92, green: 0.95, blue: 1.0, alpha: 0.94))
    ctx.fillEllipse(in: CGRect(x: center.x - outerR, y: center.y - outerR, width: outerR * 2, height: outerR * 2))

    // Shadow disc creating clean eclipse crescent
    let shadowR = s * 0.22
    let shadowCenter = CGPoint(x: center.x + s * 0.07, y: center.y + s * 0.04)
    ctx.setFillColor(CGColor(red: 0.05, green: 0.06, blue: 0.10, alpha: 1.0))
    ctx.fillEllipse(in: CGRect(x: shadowCenter.x - shadowR, y: shadowCenter.y - shadowR, width: shadowR * 2, height: shadowR * 2))

    ctx.restoreGState()

    // Crisp rim highlight
    ctx.addPath(path)
    ctx.setStrokeColor(CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 0.16))
    ctx.setLineWidth(max(1.0, s * 0.012))
    ctx.strokePath()

    NSGraphicsContext.restoreGraphicsState()

    let data = rep.representation(using: .png, properties: [:])!
    try data.write(to: URL(fileURLWithPath: "\(outDir)/\(name)"))
}
SWIFT

echo "==> [4/5] Packaging Veil.app..."
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

iconutil -c icns "$ICONSET_DIR" -o "$APP_DIR/Contents/Resources/AppIcon.icns"
rm -rf "$ICONSET_DIR"

cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/Veil"
cp "$ROOT_DIR/macos/Resources/Info.plist" "$APP_DIR/Contents/Info.plist"

# Strip debug symbols for minimal binary footprint
strip -x "$APP_DIR/Contents/MacOS/Veil"

# Ad-hoc sign so macOS Gatekeeper / Input Monitoring permission works smoothly locally
codesign --force --deep --sign - "$APP_DIR"

echo "==> [5/5] Done!"
ls -lh "$APP_DIR/Contents/MacOS/Veil" "$APP_DIR/Contents/Resources/AppIcon.icns"
du -sh "$APP_DIR"
echo "App bundle ready at: $APP_DIR"
