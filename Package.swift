// swift-tools-version: 5.9
// Build the binary target and generated sources first: scripts/build-swift.sh
import PackageDescription

let package = Package(
    name: "MiniMalloc",
    platforms: [.macOS(.v12), .iOS(.v15)],
    products: [.library(name: "MiniMalloc", targets: ["MiniMalloc"])],
    targets: [
        .binaryTarget(name: "minimallocFFI", path: "bindings/swift/minimallocFFI.xcframework"),
        .target(name: "MiniMalloc", dependencies: ["minimallocFFI"], path: "bindings/swift/Sources/MiniMalloc"),
        .testTarget(
            name: "MiniMallocTests",
            dependencies: ["MiniMalloc"],
            path: "bindings/swift/Tests/MiniMallocTests"
        ),
    ]
)
