from pathlib import Path
import subprocess
import tarfile, io

for crate in ("animation-clock", "glass", "audio-payload", "aseprite-import"):
    path = Path("rust", crate, "bench.py")
    code = path.read_text().replace("os.sched_getaffinity(0)", "[0]")
    code = code.replace('open("/proc/loadavg").read().strip()', "os.getloadavg()")
    path.write_text(code.replace('"taskset", "-c", args.core, ', ''))

for name, ref, module in [("aseprite-import", "e168fc7f30", "LoomAsepriteImport"), ("gltf", "788618a168", "LoomGLTF")]:
    path = Path("rust", name, "bench.py")
    source = "Sources/" + module
    with tarfile.open(fileobj=io.BytesIO(subprocess.check_output(["git","archive",ref,source]))) as ar:
        ar.extractall("baseline",filter="data")
    path.write_text(path.read_text().replace('sources / "'+module+'"', 'crate.parents[1] / "baseline" / "'+source+'"'))

path = Path("rust/physics-2d/world_bench.py")
path.write_text(path.read_text().replace("min(times)", "median(times)").replace("best of", "median of"))
for file,end in [("reference.swift","try! result.withUnsafeBytes"),("examples/benchmark.rs","let mut bytes = Vec")]:
    path = Path("rust/ascii-3d",file)
    code = path.read_text()
    i=code.index("let status =",code.index("let status ="))
    path.write_text(code[:i]+"let peak = 0;\n    "+code[code.index(end,i):])
path = Path("rust/animation-clock/bench.py")
path.write_text(path.read_text().replace('(sources / "LoomGeometry").glob', '(sources / "LoomGeometry").rglob'))
path = Path("rust/scene-2d/compare.py")
path.write_text(path.read_text().replace('    if start:', '''    if name == "LoomGame/Tilemap":
        text = subprocess.check_output(["git", "show", "8bb871419c:Sources/LoomGame/Tilemap.swift"], text=True)
    if start:'''))
path = Path("rust/tiled-import/bench.py")
code=path.read_text()
options = subprocess.run(["swiftc","-frontend","-help-hidden"],capture_output=True,text=True).stdout
for flag,value in [('solver-scope-threshold',100000000),('solver-memory-threshold',4000000000)]:
    if flag not in options:
        code = code.replace(f', "-Xfrontend", "-{flag}={value}"', '')
path.write_text(code)

path = Path("rust/tiled-import/bench.py")
code=path.read_text().replace(', "-Xfrontend", "-solver-memory-threshold=4000000000"', '')
code=code.replace(', "-Xfrontend", "-solver-scope-threshold=100000000"', '')
path.write_text(code)
path = Path("rust/gltf/bench.py")
code=path.read_text()
Path("baseline/scanner.swift").write_bytes(subprocess.check_output(["git","show","788618a168:Sources/LoomWireBytes/JSONScanner.swift"]))
code=code.replace('*sorted((sources / module).glob("*.swift")),', '*sorted((sources / module).glob("*.swift")), *([crate.parents[1] / "baseline/scanner.swift"] if module == "LoomWireBytes" else []),')
path.write_text(code)
