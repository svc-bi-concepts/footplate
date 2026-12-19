#!/usr/bin/env python3
"""Bundle Signalbox or measure a .fpview with a disposable key. Local proof only."""

import argparse
import hashlib
import json
from pathlib import Path
import plistlib
import re
import shutil
import struct
import subprocess
import tempfile
import zipfile


def read_view(manifest):
    view = json.loads(manifest.read_bytes())
    if view["id"] != "signalbox" or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", view["version"]):
        raise SystemExit("Expected Signalbox with a numbered version")
    return view


def bundle(view, binary, folder):
    contents = folder / "Render.app/Contents"
    folder.mkdir(parents=True)
    shutil.copyfile(view / "view.json", folder / "view.json")
    manifest = read_view(folder / "view.json")
    (contents / "MacOS").mkdir(parents=True)
    shutil.copy(binary, contents / "MacOS/render")
    # Bevy joins "assets" to BEVY_ASSET_ROOT, set to Contents/Resources
    # by the caller. Keep the whole kit inside the code signature.
    shutil.copytree(view / "assets", contents / "Resources/assets", symlinks=True)
    info = dict(
        CFBundleName="Render",
        CFBundleIdentifier="dev.yardr.footplate.view." + manifest["id"],
        CFBundleExecutable="render",
        CFBundlePackageType="APPL",
        CFBundleShortVersionString=manifest["version"],
        CFBundleVersion=manifest["version"],
        LSBackgroundOnly=True,
    )
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))


def pack(folder, out):
    app = folder / "Render.app"
    render = app / "Contents/MacOS/render"
    archs = subprocess.check_output(["lipo", "-archs", render], text=True).split()
    if archs == ["arm64"]:
        platform = "macos-aarch64"
    elif set(archs) == {"x86_64", "arm64"}:
        platform = "macos-universal"  # Size comparison only.
    else:
        raise SystemExit(f"Unexpected slices: {archs}")

    manifest = folder / "view.json"
    view = read_view(manifest)
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    if (info["CFBundleIdentifier"] != "dev.yardr.footplate.view." + view["id"]
            or info["CFBundleVersion"] != view["version"]):
        raise SystemExit("Render.app and view.json disagree")
    name = f"{view['id']}-{view['version']}-{platform}"
    out.mkdir(parents=True)
    archive = out / (name + ".zip")
    with zipfile.ZipFile(archive, "w") as payload:
        for path in [manifest, app, *sorted(app.rglob("*"))]:
            if path.is_symlink() or not (path.is_dir() or path.is_file()):
                raise SystemExit(f"Expected plain files and directories: {path}")
            if path.is_file():
                member = zipfile.ZipInfo(path.relative_to(folder).as_posix())
                member.external_attr = (0o100755 if path == render else 0o100644) << 16
                payload.writestr(member, path.read_bytes(), zipfile.ZIP_DEFLATED, compresslevel=6)

    data = archive.read_bytes()
    entry = dict(view=view, platform=platform, size=len(data), sha256=hashlib.sha256(data).hexdigest())
    catalog = out / "catalog.json"
    catalog.write_text(json.dumps(dict(catalog=1, entries=[entry]), indent=2, sort_keys=True) + "\n")
    public = out / "test.pub"
    with tempfile.TemporaryDirectory() as scratch:
        key = Path(scratch) / "test.key"
        subprocess.run(["minisign", "-G", "-W", "-p", public, "-s", key], check=True,
                       stdout=subprocess.DEVNULL)
        subprocess.run(["minisign", "-S", "-W", "-s", key, "-m", catalog], check=True)
    subprocess.run(["minisign", "-V", "-q", "-p", public, "-m", catalog], check=True)

    # Measure the entire envelope, even when too large for the site.
    doc = catalog.read_bytes()
    signature = (out / "catalog.json.minisig").read_bytes()
    header = struct.pack("<8sIII", b"FPLVIEW1", len(doc), len(signature), 0)
    package = out / (name + ".fpview")
    package.write_bytes(header + doc + signature + data)
    size = package.stat().st_size
    print(f"{package}  {size} bytes ({size / 2**20:.3f} MiB)")
    if size > 25 * 2**20:
        print("Over the 25 MiB limit. Measurement only.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_subparsers(dest="action", required=True)
    build = action.add_parser("bundle")
    build.add_argument("view", type=Path, help="Signalbox's crates/yard_view")
    build.add_argument("binary", type=Path, help="the release signalbox-view executable")
    build.add_argument("folder", type=Path, help="new staging directory")
    measure = action.add_parser("pack")
    measure.add_argument("folder", type=Path, help="directory holding view.json and Render.app")
    measure.add_argument("out", type=Path, help="new output directory")
    args = parser.parse_args()
    if args.action == "bundle":
        bundle(args.view, args.binary, args.folder)
    else:
        pack(args.folder, args.out)
