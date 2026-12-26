import Foundation
import PackagePlugin

@main struct LoomRustLibrary: BuildToolPlugin {
    func createBuildCommands(context: PluginContext, target: Target) async throws -> [Command] {
        #if os(macOS)
        return []
        #else
        let manifest = context.package.directory.appending(["rust", "Cargo.toml"]).string
        #if os(Windows)
        let (executable, launcher) = (Path("C:/Windows/System32/cmd.exe"), ["/c", "cargo"])
        #else
        let (executable, launcher) = (Path("/usr/bin/env"), ["cargo"])
        #endif
        return [.prebuildCommand(
            displayName: "cargo build loom-bridge",
            executable: executable,
            arguments: launcher + ["build", "--release", "--locked", "--manifest-path", manifest, "-p", "loom-bridge"],
            environment: ProcessInfo.processInfo.environment,
            outputFilesDirectory: context.pluginWorkDirectory
        )]
        #endif
    }
}
