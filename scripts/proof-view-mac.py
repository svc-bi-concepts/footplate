#!/usr/bin/env python3
"""Bundle a Mac Lines view and pack it for the yard or a local measurement."""

import argparse
import hashlib
import io
import json
from pathlib import Path
import plistlib
import re
import shutil
import stat
import struct
import subprocess
import tempfile
import unicodedata
import zipfile

MAX = 25 * 2**20
RENDER = "Render.app/Contents/MacOS/render"
VIEW_FIELDS = {
    "manifest", "api", "id", "version", "label", "description", "icon", "permissions"
}
BASE_PERMISSIONS = {"rail.view", "selection.read", "lines.read", "beads.read"}
VIEW_PERMISSIONS = BASE_PERMISSIONS | {"beads.open", "gpu"}


def valid_view(view):
    if type(view) is not dict or set(view) != VIEW_FIELDS:
        return False
    if (type(view["manifest"]) is not int or view["manifest"] != 1
            or view["api"] != "lines-v1"):
        return False
    view_id = view["id"]
    if (not isinstance(view_id, str)
            or not re.fullmatch(r"[a-z0-9-]{1,48}", view_id)
            or view_id in ("chat", "decisions", "timetable")):
        return False
    version = view["version"]
    version_match = (re.fullmatch(
        r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", version
    ) if isinstance(version, str) else None)
    if (version_match is None
            or any(int(part) > 2**64 - 1 for part in version_match.groups())):
        return False
    label, description, icon = view["label"], view["description"], view["icon"]
    if (not isinstance(label, str) or not label.strip() or len(label) > 12
            or not isinstance(description, str) or not description.strip()
            or len(description.encode("utf-8")) > 256
            or any(unicodedata.category(c) == "Cc" for c in label + description)
            or icon not in ("cabin", "track")):
        return False
    permissions = view["permissions"]
    return (isinstance(permissions, list)
            and all(isinstance(p, str) for p in permissions)
            and len(set(permissions)) == len(permissions)
            and BASE_PERMISSIONS <= set(permissions)
            and set(permissions) <= VIEW_PERMISSIONS)


def read_view(manifest):
    view = json.loads(manifest.read_bytes())
    if not valid_view(view):
        raise SystemExit("Expected a valid Lines view manifest")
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


def envelope(doc, signature, data):
    header = struct.pack("<8sIII", b"FPLVIEW1", len(doc), len(signature), 0)
    return header + doc + signature + data


def pack(folder, out, unsigned):
    app = folder / "Render.app"
    render = folder / RENDER
    archs = subprocess.check_output(["lipo", "-archs", render], text=True).split()
    if archs == ["arm64"]:
        platform = "macos-aarch64"
    elif not unsigned and set(archs) == {"x86_64", "arm64"}:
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
    if unsigned:
        # The person signs these exact bytes. No test key or provisional
        # .fpview belongs in the yard's artifacts.
        return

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
    package = out / (name + ".fpview")
    package.write_bytes(envelope(doc, signature, data))
    size = package.stat().st_size
    print(f"{package}  {size} bytes ({size / 2**20:.3f} MiB)")
    if size > MAX:
        print("Over the 25 MiB limit. Measurement only.")


def expand(data, work):
    # Match the install proof's paths, modes and limits (src/view_install.rs).
    with zipfile.ZipFile(io.BytesIO(data)) as payload:
        left = 128 * 2**20
        if len(payload.infolist()) > 512:
            raise SystemExit("Too many view files")
        for member in payload.infolist():
            name = member.orig_filename
            if (not (name == "view.json" or name.startswith("Render.app/Contents/"))
                    or any(c in name for c in "\\:\0")
                    or any(p in ("", ".", "..") for p in name.split("/"))
                    or not stat.S_ISREG(member.external_attr >> 16)):
                raise SystemExit(f"Unexpected view file: {name!r}")
            left -= member.file_size
            if left < 0:
                raise SystemExit("View exceeds unpacked size limit")
            path = work / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as dest:
                dest.write(payload.read(member))
            path.chmod(0o755 if name == RENDER else 0o644)


def finish(archive, work):
    # view-stage has checked the signature on the private copies in work.
    # Check, expand and wrap the same payload, even if the ZIP changes.
    doc = (work / "catalog.json").read_bytes()
    signature = (work / "catalog.json.minisig").read_bytes()
    if len(doc) > 256 * 1024 or len(signature) > 8192:
        raise SystemExit("Catalog or signature exceeds the install limit")
    with archive.open("rb") as source:
        data = source.read(MAX + 1)
    if 20 + len(doc) + len(signature) + len(data) > MAX:
        raise SystemExit("The .fpview exceeds 25 MiB")
    catalog = json.loads(doc)
    if (type(catalog) is not dict or set(catalog) != {"catalog", "entries"}
            or type(catalog["catalog"]) is not int or catalog["catalog"] != 1
            or not isinstance(catalog["entries"], list) or len(catalog["entries"]) != 1):
        raise SystemExit("Invalid signed catalog")
    entry, = catalog["entries"]
    if (type(entry) is not dict or set(entry) != {"view", "platform", "size", "sha256"}
            or not valid_view(entry["view"])
            or type(entry["size"]) is not int or not 1 <= entry["size"] <= MAX
            or not isinstance(entry["sha256"], str)
            or not re.fullmatch(r"[0-9a-f]{64}", entry["sha256"])):
        raise SystemExit("Invalid signed view entry")
    view = entry["view"]
    if (entry["platform"] != "macos-aarch64"
            or archive.stem != f"{view['id']}-{view['version']}-macos-aarch64"
            or entry["size"] != len(data) or entry["sha256"] != hashlib.sha256(data).hexdigest()):
        raise SystemExit("The signed catalog does not match the view and ZIP")
    expand(data, work)
    if read_view(work / "view.json") != view:
        raise SystemExit("The signed catalog and view.json disagree")
    package = envelope(doc, signature, data)
    (work / archive.with_suffix(".fpview").name).write_bytes(package)
    print(f".fpview: {len(package)} bytes, SHA-256 {hashlib.sha256(package).hexdigest()}")
    render = (work / RENDER).read_bytes()
    print(f"render: {len(render)} bytes, SHA-256 {hashlib.sha256(render).hexdigest()}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_subparsers(dest="action", required=True)
    build = action.add_parser("bundle")
    build.add_argument("view", type=Path, help="the source's crates/yard_view")
    build.add_argument("binary", type=Path, help="the release view executable")
    build.add_argument("folder", type=Path, help="new staging directory")
    measure = action.add_parser("pack")
    measure.add_argument("folder", type=Path, help="directory holding view.json and Render.app")
    measure.add_argument("out", type=Path, help="new output directory")
    measure.add_argument("--unsigned", action="store_true", help="stop at the ZIP and catalog")
    signed = action.add_parser("finish", help="assemble and expand for view-stage's Mac checks")
    signed.add_argument("archive", type=Path, help="the ZIP named for the bead and platform")
    signed.add_argument("work", type=Path, help="scratch directory with the verified catalog and signature")
    args = parser.parse_args()
    if args.action == "bundle":
        bundle(args.view, args.binary, args.folder)
    elif args.action == "pack":
        pack(args.folder, args.out, args.unsigned)
    else:
        finish(args.archive, args.work)
