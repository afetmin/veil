// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "VeilMac",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .executable(name: "Veil", targets: ["VeilApp"])
    ],
    targets: [
        .systemLibrary(
            name: "CVeilCore",
            path: "Sources/CVeilCore"
        ),
        .executableTarget(
            name: "VeilApp",
            dependencies: ["CVeilCore"],
            path: "Sources/VeilApp",
            linkerSettings: [
                .unsafeFlags([
                    "-L../target/release",
                    "-lveil_core",
                    "-Xlinker", "-dead_strip"
                ]),
                .linkedFramework("AppKit"),
                .linkedFramework("SwiftUI"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("Carbon"),
                .linkedFramework("IOKit"),
                .linkedFramework("ServiceManagement"),
                .linkedFramework("UniformTypeIdentifiers")
            ]
        )
    ]
)
