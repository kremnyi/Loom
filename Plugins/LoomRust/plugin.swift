import Foundation
import PackagePlugin

@main
struct LoomRust: BuildToolPlugin {
    func createBuildCommands(context: PluginContext, target _: Target) throws -> [Command] {
        let tool = try context.tool(named: "loom-rust")
        let folder = context.package.directory.appending("rust")
        let built = Path(builtFolder(context.package.directory.string))
        let output = built.appending("LoomRust.swift")
        let files = FileManager.default.enumerator(atPath: folder.string)
        var inputs = [tool.path]
        while let file = files?.nextObject() as? String {
            if ["target", "tests", "examples", "benches"].contains(URL(fileURLWithPath: file).lastPathComponent) {
                files?.skipDescendants()
            } else if file.contains(".") {
                inputs.append(folder.appending(subpath: file))
            }
        }
        return [.buildCommand(displayName: "Build the Rust library", executable: tool.path, arguments: [folder.string, built.string, output.string],
                              environment: ProcessInfo.processInfo.environment, inputFiles: inputs, outputFiles: [output])]
    }

    private func builtFolder(_ package: String) -> String {
        #if os(macOS)
        var cache = [CChar](repeating: 0, count: Int(PATH_MAX))
        confstr(_CS_DARWIN_USER_CACHE_DIR, &cache, cache.count)
        return String(cString: cache) + "loom-rust" + URL(fileURLWithPath: package).resolvingSymlinksInPath().path
        #else
        return package + "/rust/target"
        #endif
    }
}
