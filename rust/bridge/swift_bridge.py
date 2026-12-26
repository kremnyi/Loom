import os
import subprocess
import sys
from pathlib import Path

bridge = Path(__file__).resolve().parent
include = ["-I", str(bridge / "include")]


def build(target):
    subprocess.run(["cargo", "build", "--release", "--offline", "--manifest-path", bridge / "Cargo.toml", "--target-dir", target], check=True)
    system = {"win32": ["ntdll", "userenv", "ws2_32", "dbghelp"], "linux": ["pthread", "dl", "m"]}.get(sys.platform, [])
    archive = Path(target) / "release" / ("loom_bridge.lib" if os.name == "nt" else "libloom_bridge.a")
    return [str(archive), *(f"-l{name}" for name in system)]
