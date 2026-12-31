// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Tom",
    platforms: [.macOS(.v15)],
    targets: [
        .systemLibrary(name: "CTinyASR"),
        .systemLibrary(name: "CTranscribe"),
        .target(name: "TomCore"),
        .executableTarget(
            name: "Tom",
            dependencies: ["CTinyASR", "TomCore", "TomWindow"],
            linkerSettings: [.unsafeFlags(["-L\(Context.packageDirectory)/Vendor"])]
        ),
        .executableTarget(
            name: "TomEngine",
            dependencies: ["CTranscribe", "TomCore"],
            linkerSettings: [.unsafeFlags(["-L\(Context.packageDirectory)/Vendor"])]
        ),
        .target(name: "TomWindow", dependencies: ["TomCore"]),
        .testTarget(name: "TomCoreTests", dependencies: ["TomCore"]),
    ],
    swiftLanguageModes: [.v5]
)
