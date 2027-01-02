import XCTest
@testable import LoomCompiler
import LoomCore

final class HostModuleTests: XCTestCase {
    func testRegisteredHostModuleResolvesWithoutAFileResolver() throws {
        LoomHostModules.register("probehost:greeting", text: "func greet(name) = \"Hi, \" + name\n")
        let runtime = try loomRuntime(#"""
        import "probehost:greeting"
        state name = "Ann"
        state output = nil
        on run() { output = greet(name) }
        VStack {}
        """#)
        XCTAssertTrue(runtime.handle("run", []))
        XCTAssertEqual(runtime.value(of: "output"), .string("Hi, Ann"))
        XCTAssertTrue(LoomBuiltinModules.hostNames.contains("probehost:greeting"))
    }

    func testAliasedHostModuleAndUnknownHostPath() throws {
        LoomHostModules.register("probehost:math", text: "func twice(x) = x * 2\n")
        let runtime = try loomRuntime(#"""
        import m from "probehost:math"
        state output = nil
        on run() { output = m.twice(21) }
        VStack {}
        """#)
        XCTAssertTrue(runtime.handle("run", []))
        XCTAssertEqual(runtime.value(of: "output"), .int(42))
        XCTAssertThrowsError(try LoomCompiler.compile("import \"probehost:missing\"\nVStack {}"))
    }

    func testReRegisteringChangesTheModuleAndTheBuildIdentity() throws {
        LoomHostModules.register("probehost:value", text: "func value() = 1\n")
        let tool = URL(fileURLWithPath: "/usr/bin/true")
        let before = LoomScreenBuild.identity(tool: tool, prelude: nil)
        LoomHostModules.register("probehost:value", text: "func value() = 2\n")
        XCTAssertNotEqual(before, LoomScreenBuild.identity(tool: tool, prelude: nil))
        let runtime = try loomRuntime(#"""
        import "probehost:value"
        state output = nil
        on run() { output = value() }
        VStack {}
        """#)
        XCTAssertTrue(runtime.handle("run", []))
        XCTAssertEqual(runtime.value(of: "output"), .int(2))
    }

    func testHostPathsNeedASchemeOtherThanLoom() {
        XCTAssertFalse(LoomHostModules.isHostPath("loom:custom"))
        XCTAssertFalse(LoomHostModules.isHostPath("./dates.loom"))
        XCTAssertFalse(LoomHostModules.isHostPath("probehost:"))
        XCTAssertTrue(LoomHostModules.isHostPath("telegram:dates"))
    }

    func testAPreludeWithFamiliesIsReadBack() {
        let made = LoomPreludeBundle(core: "let inset = 20", families: [.init(name: "chat", text: "let ink = \"accent\"")])
        XCTAssertEqual(LoomPreludeBundle(made.text), made)
        XCTAssertEqual(Set(LoomPreludeNames.declared(in: made.text)), ["inset", "ink"])
    }

    #if !os(macOS)
    func testAScreenWithItsOwnShaderIsBuiltWithTheSourceOfTheShader() throws {
        let manager = FileManager.default, root = manager.temporaryDirectory.appendingPathComponent("loom-shader-\(UUID().uuidString)"), source = root.appendingPathComponent("Loom"), output = root.appendingPathComponent("Output")
        try manager.createDirectory(at: source, withIntermediateDirectories: true)
        defer { try? manager.removeItem(at: root) }
        let shader = "LOOM_COLOR_EFFECT(tint) { return half4(1, 0, 0, 1); }"
        try "shader tint \"\"\"\n\(shader)\n\"\"\"\nRect().fillWidth().fillHeight()".write(to: source.appendingPathComponent("dust.loom"), atomically: true, encoding: .utf8)
        let result = LoomScreenBuild.buildFolder(source: source, output: output, cache: root.appendingPathComponent("Cache"), identity: "test", prelude: { try LoomCompiler.PreparedPrelude("") }, libraries: { .standard }, log: { XCTFail($0) })
        XCTAssertTrue(result.ok)
        XCTAssertEqual(result.compiled, ["dust.loom"])
        let document = try Document(data: Data(contentsOf: output.appendingPathComponent("dust.loomb")), limits: .bundled)
        XCTAssertEqual(LoomShaderCode.shaders(in: document.meta).map(\.name), ["tint"])
        XCTAssertNil(document.meta["shaderLibrary"])
    }
    #endif

    func testReplacingToolingKeepsTheRestOfTheProfile() {
        var profile = LoomHostProfile(name: "host", prelude: { nil }, libraries: { LoomLibraries.standard })
        profile.referencePrelude = { "component Reference() { Text(\"r\") }" }
        profile.previewSkins = ["night": { LoomHostProfile.engine }]
        let changed = profile.with(tooling: LoomHostTooling(stringsPath: "Strings.plist"))
        XCTAssertEqual(changed.tooling.stringsPath, "Strings.plist")
        XCTAssertEqual(changed.referencePrelude?(), "component Reference() { Text(\"r\") }")
        XCTAssertEqual(changed.previewSkins.keys.sorted(), ["night"])
    }

    func testGrantedLibrariesKeepRefusingSensitiveFunctions() {
        let function = LoomFunction("signOut", [], kind: .action, sensitive: .sessions, summary: "Signs out.")
        let host = LoomLibraries([LoomLibrary(name: "account", summary: "Account", functions: [function])]).refusingSensitive()
        let granted = host.granted(["account.signOut"])
        XCTAssertTrue(granted.refusesSensitive)
        XCTAssertNotNil(granted.refusal("account.signOut", function))
    }
}
