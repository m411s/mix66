"""Assemble and smoke-test release artifacts from locked release builds."""
from pathlib import Path
import hashlib
import json
import os
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
DIST = ROOT / "dist"
DIST.mkdir(exist_ok=True)
BIN = ROOT / "target/release"
NAME = "scarlett-rs"
EGUI = "scarlett-rs-egui"


def run(*args):
    subprocess.run(args, check=True)


def output(*args):
    return subprocess.check_output(args, text=True, encoding="utf-8").strip()


def metadata(target):
    return json.loads(output("cargo", "metadata", "--format-version", "1",
                             "--locked", "--filter-platform", target))


def notices(targets, folder):
    """Include crate notices and the separate licences of the embedded fonts."""
    packages = {}
    for target in targets:
        meta = metadata(target)
        nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
        pending = [p["id"] for p in meta["packages"] if p["name"] in
                   ([NAME, EGUI] if sys.platform == "linux" else [EGUI])]
        seen = set()
        while pending:
            key = pending.pop()
            if key not in seen:
                seen.add(key)
                pending.extend(nodes[key]["dependencies"])
        packages.update({p["id"]: p for p in meta["packages"]
                         if p["id"] in seen and p["source"]})
    texts = {}
    with (folder / "THIRD-PARTY-NOTICES.txt").open("w", encoding="utf-8") as out:
        for key, pkg in sorted(packages.items()):
            base = Path(pkg["manifest_path"]).parent
            name = pkg["name"] + " " + pkg["version"]
            print(name, pkg["license"] or "", pkg["repository"] or "", file=out)
            files = [p for p in base.iterdir()
                     if p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))]
            if pkg["license_file"]:
                files.append(base / pkg["license_file"])
            if pkg["name"] == "epaint_default_fonts":
                files.extend((base / "fonts").glob("*.txt"))
            for path in sorted(set(files)):
                if path.is_file():
                    text = path.read_text(encoding="utf-8", errors="replace").strip()
                    texts.setdefault(text, []).append(name + " / " + path.name)
        for text, entries in texts.items():
            print("\n", "\n".join(entries), "\n\n", text, file=out)


def probe(exe, *args):
    summary = output(exe, *args, "--simulate", "6i6-gen2", "--probe")
    if "6i6" not in summary or "meters" not in summary:
        raise RuntimeError("Simulator probe failed: " + summary)
    print(exe.name, summary.splitlines()[0])


def archive(folder):
    path = DIST / (folder.name + ".zip")
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for f in sorted(folder.rglob("*")):
            if f.is_file():
                z.write(f, f.relative_to(folder.parent))
    with zipfile.ZipFile(path) as z:
        if z.testzip():
            raise RuntimeError("Invalid ZIP")


def linux(work, docs, version):
    root = work / "root"
    usr = root / "usr"
    portable = work / f"{NAME}-{version}-linux-x86_64"
    portable.mkdir()
    (usr / "bin").mkdir(parents=True)
    shutil.copytree(docs, usr / "share/doc" / NAME)
    shutil.copytree(docs, portable, dirs_exist_ok=True)
    apps = usr / "share/applications"
    apps.mkdir()
    icon = usr / "share/icons/hicolor/scalable/apps/scarlett-rs.svg"
    icon.parent.mkdir(parents=True)
    shutil.copy2("packaging/scarlett-rs.svg", icon)
    for app in (NAME, EGUI):
        exe = usr / "bin" / app
        shutil.copy2(BIN / app, exe)
        probe(exe)
        shutil.copy2(exe, portable)
        (apps / (app + ".desktop")).write_text(
            f"[Desktop Entry]\nType=Application\nName={app}\nExec={app}\n"
            "Icon=scarlett-rs\nTerminal=false\nCategories=AudioVideo;Audio;Mixer;\n")
    archive(portable)
    control = work / "deb/DEBIAN"
    control.mkdir(parents=True)
    shutil.copytree(usr, control.parent / "usr")
    (control / "control").write_text(f"""Package: scarlett-rs
Version: {version}
Section: sound
Priority: optional
Architecture: amd64
Maintainer: scarlett-rs contributors <m411s@users.noreply.github.com>
Depends: libgtk-4-1 (>= 4.12), libasound2t64 | libasound2, libc6 (>= 2.39), libgcc-s1
Homepage: https://github.com/m411s/scarlett-rs
Description: Scarlett mixer with GTK and egui frontends and a simulator
""")
    deb = DIST / f"{NAME}_{version}_amd64.deb"
    run("dpkg-deb", "--root-owner-group", "--build", control.parent, deb)
    run("dpkg-deb", "--extract", deb, work / "check")
    probe(work / "check/usr/bin" / NAME)
    shutil.copy2(icon, root)
    (root / ".DirIcon").symlink_to(icon.name)
    shutil.copy2(apps / "scarlett-rs.desktop", root)
    launcher = root / "AppRun"
    launcher.write_text('''#!/bin/sh
set -eu
base=$(dirname "$0")
app=scarlett-rs
if [ "${1:-}" = --egui ]; then app=scarlett-rs-egui; shift; fi
exec "$base/usr/bin/$app" "$@"
''')
    launcher.chmod(0o755)
    runtime = work / "runtime"
    run("curl", "-fsSL", "--retry", "4", "-o", runtime,
        "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64")
    data = runtime.read_bytes()
    if hashlib.sha256(data).hexdigest() != "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d":
        raise RuntimeError("AppImage runtime checksum mismatch")
    image = DIST / f"{NAME}-{version}-x86_64.AppImage"
    fs = work / "root.squashfs"
    run("mksquashfs", root, fs, "-noappend",
        "-all-root", "-comp", "gzip", "-no-progress")
    with image.open("wb") as out, fs.open("rb") as payload:
        out.write(data)
        shutil.copyfileobj(payload, out)
    image.chmod(0o755)
    probe(image, "--appimage-extract-and-run")
    probe(image, "--appimage-extract-and-run", "--egui")


def macos(work, docs, version, targets):
    volume = work / "volume"
    contents = volume / "scarlett-rs.app/Contents"
    exe = contents / "MacOS" / EGUI
    exe.parent.mkdir(parents=True)
    shutil.copytree(docs, contents / "Resources")
    with (contents / "Info.plist").open("wb") as f:
        plistlib.dump(dict(CFBundleExecutable=EGUI, CFBundleIdentifier="io.github.m411s.ScarlettRsEgui",
                           CFBundleName=NAME, CFBundlePackageType="APPL",
                           CFBundleVersion=version, CFBundleShortVersionString=version,
                           NSHighResolutionCapable=True), f)
    run("lipo", "-create", "-output", exe, *(ROOT / "target" / t / "release" / EGUI for t in targets))
    run("lipo", exe, "-verify_arch", "arm64", "x86_64")
    run("codesign", "--force", "--sign", "-", contents.parent)
    run("codesign", "--verify", "--strict", contents.parent)
    probe(exe)
    (volume / "Applications").symlink_to("/Applications")
    dmg = DIST / f"{NAME}-{version}-macos-universal.dmg"
    run("hdiutil", "create", "-ov", "-volname", NAME, "-srcfolder", volume, "-format", "UDZO", dmg)
    run("hdiutil", "verify", dmg)


def main():
    host = output("rustc", "-vV").split("host: ")[1].splitlines()[0]
    targets = ["aarch64-apple-darwin", "x86_64-apple-darwin"] if sys.platform == "darwin" else [host]
    meta = json.loads(output("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))
    version, = {pkg["version"] for pkg in meta["packages"]}
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError(version)
    if os.environ.get("GITHUB_REF_TYPE") == "tag" and os.environ["GITHUB_REF_NAME"] != "v" + version:
        raise ValueError("Tag must match the workspace version")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        docs = work / "docs"
        docs.mkdir()
        for name in ("LICENSE", "README.md", "PRIVACY.md", "docs/deployment.md"):
            shutil.copy2(name, docs)
        notices(targets, docs)
        if sys.platform == "darwin":
            macos(work, docs, version, targets)
        elif host == "x86_64-pc-windows-msvc":
            folder = work / f"{NAME}-{version}-windows-x86_64"
            shutil.copytree(docs, folder)
            exe = folder / (EGUI + ".exe")
            shutil.copy2(BIN / exe.name, exe)
            probe(exe)
            archive(folder)
        elif host == "x86_64-unknown-linux-gnu":
            linux(work, docs, version)
        else:
            raise RuntimeError("Unsupported build host: " + host)


if __name__ == "__main__":
    main()
