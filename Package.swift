// swift-tools-version: 5.9
// Build the binary target and generated sources first: scripts/build-swift.sh
import PackageDescription

let package = Package(
    name: "MiniMalloc",
    platforms: [.macOS(.v12), .iOS(.v15)],
    products: [.library(name: "MiniMalloc", targets: ["MiniMalloc"])],
    targets: [
        .binaryTarget(name: "minimallocFFI", url: "https://github.com/computer-graphics-tools/minimalloc-rs/releases/download/v0.2.1/minimallocFFI.xcframework.zip", checksum: "7f37c906b15bef1e6b05b7bf67fd1de434f72f90629506962ea73784ea02373d"),
        .target(name: "MiniMalloc", dependencies: ["minimallocFFI"], path: "bindings/swift/Sources/MiniMalloc"),
        .testTarget(
            name: "MiniMallocTests",
            dependencies: ["MiniMalloc"],
            path: "bindings/swift/Tests/MiniMallocTests"
        ),
    ]
)
