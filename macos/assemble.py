"""Assemble the arm64 bundle and test it on a Mac. Run via build-macos.command."""
from pathlib import Path
import hashlib
import json
import platform
import plistlib
import shutil
import subprocess
import tarfile
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
CACHE = ROOT / "build" / "arm64-downloads"
DIST = ROOT / "dist"


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def inputs():
    lock = json.loads((HERE / "runtime-lock.json").read_text())
    CACHE.mkdir(parents=True, exist_ok=True)
    for name, info in lock.items():
        path = CACHE / name
        if not path.exists():
            run("curl", "--fail", "--location", "--retry", "2", "--output", path, info["url"])
        if hashlib.sha256(path.read_bytes()).hexdigest() != info["sha256"]:
            raise ValueError(f"Checksum mismatch. Remove {path} and retry.")
        yield path


def runtime(worker):
    def write(base, name, data):
        target = base / name
        target.resolve().relative_to(base.resolve())
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)

    site = worker / "python/lib/python3.13/site-packages"
    skip = {"tkinter", "turtledemo", "idlelib", "ensurepip", "site-packages", "venv", "turtle.py"}
    for path in inputs():
        if path.suffix == ".whl":
            with zipfile.ZipFile(path) as archive:
                for item in archive.infolist():
                    if item.is_dir() or {"tests", "__pycache__"}.intersection(item.filename.split("/")):
                        continue
                    write(site, item.filename, archive.read(item))
        else:
            with tarfile.open(path) as archive:
                for item in archive:
                    if not item.isfile():
                        continue
                    if item.name != "python/bin/python3.13":
                        if not item.name.startswith("python/lib/python3.13/"):
                            continue
                        parts = item.name.split("/")[3:]
                        if parts[0] in skip or parts[-1].startswith("_tkinter."):
                            continue
                        if {"test", "tests", "__pycache__"}.intersection(parts):
                            continue
                    write(worker, item.name, archive.extractfile(item).read())
    for path in (ROOT / "engine").glob("*.py"):
        if not path.name.startswith("test_"):
            shutil.copyfile(path, worker / path.name)
    launcher = worker / "zulf-engine"
    shutil.copyfile(HERE / "zulf-engine", launcher)
    launcher.chmod(0o755)
    python = worker / "python/bin/python3.13"
    python.chmod(0o755)
    return python


def build():
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        raise SystemExit("Build on Apple silicon with a native Terminal session.")
    DIST.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=DIST) as temp:
        release = Path(temp) / "SpinVista-Apple-Silicon"
        app = release / "SpinVista.app"
        contents = app / "Contents"
        resources = contents / "Resources"
        worker = resources / "zulf-engine"
        worker.mkdir(parents=True)
        exe = contents / "MacOS" / "SpinVista"
        exe.parent.mkdir()
        shutil.copy2(ROOT / "target/aarch64-apple-darwin/release/spinvista", exe)
        shutil.copyfile(ROOT / "README.md", resources / "README.md")
        shutil.copyfile(ROOT / "LICENSE", resources / "LICENSE")
        shutil.copyfile(ROOT / "LICENSE", release / "LICENSE")
        shutil.copyfile(ROOT / "icons/SpinVista.icns", resources / "SpinVista.icns")
        info = dict(CFBundleName="SpinVista", CFBundleDisplayName="SpinVista", CFBundleIconFile="SpinVista.icns",
                    CFBundleIdentifier="local.zulf.viewer", CFBundleExecutable=exe.name,
                    CFBundleVersion="1", CFBundleShortVersionString="0.1.0", CFBundlePackageType="APPL",
                    LSMinimumSystemVersion="14.0", LSArchitecturePriority=["arm64"],
                    NSHighResolutionCapable=True)
        (contents / "Info.plist").write_bytes(plistlib.dumps(info))
        python = runtime(worker)
        for file in worker.rglob("*"):
            if file.is_file() and (file == python or file.suffix in {".so", ".dylib"}):
                run("codesign", "--force", "--sign", "-", "--timestamp=none", file)
        run("codesign", "--force", "--sign", "-", "--timestamp=none", app)
        for name in ("Test SpinVista.command", "Open sample stack.command", "test_release.py", "START HERE.md"):
            shutil.copy2(HERE / name, release / name)
            if name.endswith(".command"):
                (release / name).chmod(0o755)
        run(python, "-E", "-s", "-B", "-m", "unittest", "discover", "-s", "engine")
        run(python, "-E", "-s", "-B", release / "test_release.py", release / "Samples", "--make")
        run("bash", release / "Test SpinVista.command", app)
        archive = Path(temp) / "SpinVista-macOS-Apple-Silicon.zip"
        run("ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", release, archive)
        archive.replace(DIST / archive.name)
        print("Verified", DIST / archive.name)


if __name__ == "__main__":
    build()
