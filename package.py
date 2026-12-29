"""Package the Windows release with Python 3.13 and stable Rust."""
import argparse
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
os.chdir(ROOT)
output = ROOT / os.environ.get("ZULF_DIST", "dist") / "SpinVista"


def build_engine():
    subprocess.run([sys.executable, "-m", "PyInstaller", "--noconfirm", "--onedir", "--log-level", "WARN",
                    "--distpath", str(output), "--workpath", "build/worker", "--specpath", "build",
                    "--exclude-module", "dash", "--exclude-module", "plotly", "--exclude-module", "pytest",
                    "--name", "zulf-engine", "engine/worker.py"], check=True)


def package():
    subprocess.run(["cargo", "build", "--release", "--locked"], check=True)
    output.mkdir(parents=True, exist_ok=True)
    exe = output / "SpinVista.exe"
    shutil.copy2(ROOT / "target" / "release" / "spinvista.exe", exe)
    from PyInstaller import config
    from PyInstaller.utils.win32.icon import CopyIcons
    config.CONF["workpath"] = str(ROOT / "build")
    CopyIcons(str(exe), [str(ROOT / "icons/SpinVista.ico")])
    for name in ("README.md", "LICENSE", "icons/SpinVista.png"):
        (output / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / name, output / name)
    shutil.copytree(ROOT / "docs/screenshots", output / "docs/screenshots", dirs_exist_ok=True)
    subprocess.run([str(exe), "--self-test"], check=True, timeout=120)
    name = f"SpinVista-{platform.system()}-{platform.machine()}"
    shutil.make_archive(str(output.parent / name), "zip", output.parent, output.name)
    print("Verified", exe)


if __name__ == "__main__":
    if sys.platform != "win32":
        sys.exit("Windows packaging only. On Apple silicon use bash build-macos.command.")
    parser = argparse.ArgumentParser()
    parser.add_argument("--engine-only", action="store_true")
    parser.add_argument("--skip-engine", action="store_true")
    args = parser.parse_args()
    if not args.skip_engine:
        build_engine()
    if not args.engine_only:
        package()
