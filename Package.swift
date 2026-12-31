// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Tom",
    platforms: [.macOS(.v15)],
    targets: [
        .systemLibrary(name: "CTinyASR"),
        .target(name: "TomCore"),
        .executableTarget(
            name: "Tom",
            dependencies: ["CTinyASR", "TomCore"],
            linkerSettings: [.unsafeFlags(["-L\(Context.packageDirectory)/Vendor"])]
        ),
        .testTarget(name: "TomCoreTests", dependencies: ["TomCore"]),
    ],
    swiftLanguageModes: [.v5]
)
