import Foundation

let (folder, built, output) = (CommandLine.arguments[1], CommandLine.arguments[2], CommandLine.arguments[3])
#if os(Windows)
let (separator, program, library): (Character, String, String) = (";", "/cargo.exe", "loom_bridge.lib")
#else
let (separator, program, library): (Character, String, String) = (":", "/cargo", "libloom_bridge.a")
#endif
var environment = ProcessInfo.processInfo.environment
let path = environment.first { $0.key.uppercased() == "PATH" }?.value ?? ""
let usual = [environment["CARGO_HOME"] ?? NSHomeDirectory() + "/.cargo"].map { $0 + "/bin" } + ["/opt/homebrew/bin", "/usr/local/bin"]
guard let cargo = (path.split(separator: separator).map(String.init) + usual).map({ $0 + program }).first(where: FileManager.default.isExecutableFile) else {
    print("error: Loom needs Rust, and cargo was not found. Install Rust from https://rustup.rs")
    exit(1)
}
environment["RUSTC_WRAPPER"] = ""
let build = Process()
build.executableURL = URL(fileURLWithPath: cargo)
build.arguments = ["build", "--release", "--locked", "--offline", "--quiet", "--manifest-path", folder + "/Cargo.toml", "--target-dir", built, "-p", "loom-bridge", "-p", "loom-physics-ffi"]
build.environment = environment
try build.run()
build.waitUntilExit()
guard build.terminationStatus == 0 else { exit(1) }
let changed = try FileManager.default.attributesOfItem(atPath: built + "/release/" + library)[.modificationDate] as? Date
try "public let loomRustBuild = \(changed?.timeIntervalSince1970 ?? 0)\n".write(toFile: output, atomically: true, encoding: .utf8)
