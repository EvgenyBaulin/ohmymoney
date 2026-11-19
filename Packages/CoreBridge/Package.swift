// swift-tools-version: 6.1
// CoreBridge: the core in Rust (Packages/CoreRust), seen from Swift. `scripts/build-core-rust.sh`
// (`make build-core-rust`) builds the library into CoreBridgeFFI.xcframework and writes the Swift
// API over it into Sources/CoreBridge/CoreBridge.swift; both are generated, so run it before the
// first build of this package. Every call of the API `throws`: a fault inside the core reaches
// the caller as an error, never as a crash.
import PackageDescription

let package = Package(
  name: "CoreBridge",
  platforms: [.macOS("26.0"), .iOS("26.0")],
  products: [
    .library(name: "CoreBridge", targets: ["CoreBridge"])
  ],
  targets: [
    .binaryTarget(name: "CoreBridgeFFI", path: "CoreBridgeFFI.xcframework"),
    .target(
      name: "CoreBridge", dependencies: ["CoreBridgeFFI"],
      swiftSettings: [.swiftLanguageMode(.v6)]),
    .testTarget(
      name: "CoreBridgeTests", dependencies: ["CoreBridge"],
      swiftSettings: [.swiftLanguageMode(.v6)]),
  ]
)
