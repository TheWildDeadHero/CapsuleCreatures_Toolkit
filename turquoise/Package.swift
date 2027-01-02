// swift-tools-version: 5.9
// Builds ProjectTurquoise: the core and the command line on any system, the application on macOS only.
import PackageDescription

var targets: [Target] =
[
   .systemLibrary(name: "CZlib"),
   .target(name: "TurquoiseCore", dependencies: ["CZlib"]),
   .executableTarget(name: "TurquoiseCli", dependencies: ["TurquoiseCore"]),
   .executableTarget(name: "TurquoiseProbe", dependencies: ["TurquoiseCore"]),
   .testTarget(name: "TurquoiseCoreTests", dependencies: ["TurquoiseCore"]),
]

var products: [Product] =
[
   .library(name: "TurquoiseCore", targets: ["TurquoiseCore"]),
   .executable(name: "turquoise", targets: ["TurquoiseCli"]),
]

#if os(macOS)
targets.append(.executableTarget(name: "TurquoiseApp", dependencies: ["TurquoiseCore"]))
products.append(.executable(name: "ProjectTurquoise", targets: ["TurquoiseApp"]))
#endif

let package = Package(
   name: "ProjectTurquoise",
   platforms: [.macOS(.v13)],
   products: products,
   targets: targets
)
