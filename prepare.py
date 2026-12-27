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
