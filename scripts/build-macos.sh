#!/usr/bin/env bash
set -euo pipefail

# Usage:
#   ./scripts/build-macos.sh          # Build host architecture (.app + .dmg)
#   ./scripts/build-macos.sh arm64    # Build Apple Silicon (Veil-macOS-Apple-Silicon.dmg)
#   ./scripts/build-macos.sh intel    # Build Intel (Veil-macOS-Intel.dmg)
#   ./scripts/build-macos.sh all      # Build both Apple Silicon and Intel DMGs

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
APP_DIR="$DIST_DIR/Veil.app"

HOST_ARCH="$(uname -m)"
if [[ "$HOST_ARCH" == "arm64" ]]; then
    DEFAULT_MODE="arm64"
else
    DEFAULT_MODE="x64"
fi

MODE="${1:-$DEFAULT_MODE}"

mkdir -p "$DIST_DIR"

generate_icon() {
    local icns_out="$1"
    local iconset_dir="$DIST_DIR/AppIcon.iconset"
    rm -rf "$iconset_dir"
    mkdir -p "$iconset_dir"

    swift - "$iconset_dir" <<'SWIFT'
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
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024)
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

    let inset = s * 0.08
    let card = CGRect(x: inset, y: inset, width: s - inset * 2, height: s - inset * 2)
    let radius = card.width * 0.225
    let path = CGPath(roundedRect: card, cornerWidth: radius, cornerHeight: radius, transform: nil)

    ctx.saveGState()
    ctx.addPath(path)
    ctx.clip()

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

    let outerR = s * 0.24
    ctx.setFillColor(CGColor(red: 0.92, green: 0.95, blue: 1.0, alpha: 0.94))
    ctx.fillEllipse(in: CGRect(x: center.x - outerR, y: center.y - outerR, width: outerR * 2, height: outerR * 2))

    let shadowR = s * 0.22
    let shadowCenter = CGPoint(x: center.x + s * 0.07, y: center.y + s * 0.04)
    ctx.setFillColor(CGColor(red: 0.05, green: 0.06, blue: 0.10, alpha: 1.0))
    ctx.fillEllipse(in: CGRect(x: shadowCenter.x - shadowR, y: shadowCenter.y - shadowR, width: shadowR * 2, height: shadowR * 2))

    ctx.restoreGState()

    ctx.addPath(path)
    ctx.setStrokeColor(CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 0.16))
    ctx.setLineWidth(max(1.0, s * 0.012))
    ctx.strokePath()

    NSGraphicsContext.restoreGraphicsState()

    let data = rep.representation(using: .png, properties: [:])!
    try data.write(to: URL(fileURLWithPath: "\(outDir)/\(name)"))
}
SWIFT

    iconutil -c icns "$iconset_dir" -o "$icns_out"
    rm -rf "$iconset_dir"
}

build_arch() {
    local arch_label="$1"
    local dmg_label="$2"
    local rust_target="$3"
    local swift_arch="$4"
    local icns_path="$5"

    echo ""
    echo "============================================================"
    echo "==> Building Veil for macOS (${arch_label} / ${rust_target})"
    echo "============================================================"

    echo "==> [1/4] Building veil-core (${rust_target})..."
    cd "$ROOT_DIR"
    cargo build -p veil-core --release --target "$rust_target"
    mkdir -p "$ROOT_DIR/target/release"
    cp "$ROOT_DIR/target/${rust_target}/release/libveil_core.a" "$ROOT_DIR/target/release/libveil_core.a"

    echo "==> [2/4] Building VeilApp (Swift release --arch ${swift_arch})..."
    cd "$ROOT_DIR/macos"
    swift build -c release --arch "$swift_arch"
    local bin_path
    bin_path="$(swift build -c release --arch "$swift_arch" --show-bin-path)/Veil"

    echo "==> [3/4] Packaging Veil.app (${arch_label})..."
    local arch_app_dir="$DIST_DIR/stage-${arch_label}/Veil.app"
    rm -rf "$DIST_DIR/stage-${arch_label}"
    mkdir -p "$arch_app_dir/Contents/MacOS" "$arch_app_dir/Contents/Resources"

    cp "$icns_path" "$arch_app_dir/Contents/Resources/AppIcon.icns"
    cp "$bin_path" "$arch_app_dir/Contents/MacOS/Veil"
    cp "$ROOT_DIR/macos/Resources/Info.plist" "$arch_app_dir/Contents/Info.plist"

    strip -x "$arch_app_dir/Contents/MacOS/Veil"
    codesign --force --deep --sign - "$arch_app_dir"
    file "$arch_app_dir/Contents/MacOS/Veil"

    echo "==> [4/4] Creating Veil-macOS-${dmg_label}.dmg..."
    local dmg_stage="$DIST_DIR/dmg-stage-${arch_label}"
    local dmg_out="$DIST_DIR/Veil-macOS-${dmg_label}.dmg"
    rm -rf "$dmg_stage" "$dmg_out"
    mkdir -p "$dmg_stage"
    cp -R "$arch_app_dir" "$dmg_stage/Veil.app"
    ln -s /Applications "$dmg_stage/Applications"

    hdiutil create \
        -volname "Veil" \
        -srcfolder "$dmg_stage" \
        -ov \
        -format UDZO \
        "$dmg_out"

    rm -rf "$dmg_stage"

    # Keep dist/Veil.app updated for the host architecture (or single-arch build)
    if [[ "$MODE" != "all" || "$arch_label" == "$DEFAULT_MODE" ]]; then
        rm -rf "$APP_DIR"
        cp -R "$arch_app_dir" "$APP_DIR"
    fi
    rm -rf "$DIST_DIR/stage-${arch_label}"

    ls -lh "$dmg_out"
}

ICNS_TMP="$DIST_DIR/.AppIcon.icns"
echo "==> Generating minimalist macOS AppIcon.icns..."
generate_icon "$ICNS_TMP"

case "$MODE" in
    arm64|aarch64|apple-silicon)
        build_arch "arm64" "Apple-Silicon" "aarch64-apple-darwin" "arm64" "$ICNS_TMP"
        ;;
    x64|x86_64|intel)
        build_arch "x64" "Intel" "x86_64-apple-darwin" "x86_64" "$ICNS_TMP"
        ;;
    all)
        build_arch "arm64" "Apple-Silicon" "aarch64-apple-darwin" "arm64" "$ICNS_TMP"
        build_arch "x64" "Intel" "x86_64-apple-darwin" "x86_64" "$ICNS_TMP"
        ;;
    *)
        rm -f "$ICNS_TMP"
        echo "Unknown architecture mode: $MODE (expected: arm64 | intel | all)" >&2
        exit 1
        ;;
esac

rm -f "$ICNS_TMP"

echo ""
echo "==> All requested macOS artifacts are ready in $DIST_DIR:"
ls -lh "$DIST_DIR"/*.dmg
