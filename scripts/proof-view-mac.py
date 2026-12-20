#!/usr/bin/env python3
"""Bundle a Mac Lines view and pack it with an optional Linux renderer."""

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
MAC = "macos-aarch64"
LINUX = "linux-x86_64"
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


def envelope(doc, signature, index, data):
    header = struct.pack("<8sIII", b"FPLVIEW1", len(doc), len(signature), index)
    return header + doc + signature + data


def archive_name(view, platform):
    return f"{view['id']}-{view['version']}-{platform}.zip"


def pack_zip(folder, out, view, platform):
    linux = platform == LINUX
    render = folder / ("render" if linux else RENDER)
    tree = folder / ("assets" if linux else "Render.app")
    files = [folder / "view.json"]
    if linux:
        if folder.is_symlink() or not render.is_file() or not tree.is_dir():
            raise SystemExit("Expected a Linux folder with render and assets/")
        files.append(render)
    archive = out / archive_name(view, platform)
    with zipfile.ZipFile(archive, "w") as payload:
        for path in [*files, tree, *sorted(tree.rglob("*"))]:
            if path.is_symlink() or not (path.is_dir() or path.is_file()):
                raise SystemExit(f"Expected plain files and directories: {path}")
            if path.is_file():
                member = zipfile.ZipInfo(path.relative_to(folder).as_posix())
                member.external_attr = (0o100755 if path == render else 0o100644) << 16
                payload.writestr(member, path.read_bytes(), zipfile.ZIP_DEFLATED, compresslevel=6)
    data = archive.read_bytes()
    return dict(view=view, platform=platform, size=len(data), sha256=hashlib.sha256(data).hexdigest())


def pack(folder, out, unsigned, linux):
    app = folder / "Render.app"
    render = folder / RENDER
    archs = subprocess.check_output(["lipo", "-archs", render], text=True).split()
    if archs == ["arm64"]:
        platform = MAC
    elif not unsigned and not linux and set(archs) == {"x86_64", "arm64"}:
        platform = "macos-universal"  # Size comparison only.
    else:
        raise SystemExit(f"Unexpected slices: {archs}")

    manifest = folder / "view.json"
    view = read_view(manifest)
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    if (info["CFBundleIdentifier"] != "dev.yardr.footplate.view." + view["id"]
            or info["CFBundleVersion"] != view["version"]):
        raise SystemExit("Render.app and view.json disagree")
    if linux and read_view(linux / "view.json") != view:
        raise SystemExit("Mac and Linux view.json disagree")
    out.mkdir(parents=True)
    entries = [pack_zip(folder, out, view, platform)]
    if linux:
        entries.append(pack_zip(linux, out, view, LINUX))
    catalog = out / "catalog.json"
    catalog.write_text(json.dumps(dict(catalog=1, entries=entries), indent=2, sort_keys=True) + "\n")
    if unsigned:
        # The person signs these exact bytes. No test key or provisional
        # .fpview belongs in the yard's artifacts.
        return

    public = out / "test.pub"
    sig = out / "catalog.json.minisig"
    with tempfile.TemporaryDirectory() as scratch:
        key = Path(scratch) / "test.key"
        subprocess.run(["minisign", "-G", "-W", "-p", public, "-s", key], check=True,
                       stdout=subprocess.DEVNULL)
        subprocess.run(["minisign", "-S", "-W", "-s", key, "-x", sig, "-m", catalog], check=True)
    subprocess.run(["minisign", "-V", "-q", "-p", public, "-x", sig, "-m", catalog], check=True)

    # Measure the entire envelope, even when too large for the site.
    doc = catalog.read_bytes()
    signature = sig.read_bytes()
    for index, entry in enumerate(entries):
        archive = out / archive_name(view, entry["platform"])
        package = archive.with_suffix(".fpview")
        size = package.write_bytes(envelope(doc, signature, index, archive.read_bytes()))
        print(f"{package}  {size} bytes ({size / 2**20:.3f} MiB)")
        if size > MAX:
            print("Over the 25 MiB limit. Measurement only.")


def expand(data, work, linux):
    # Match the installer's paths, modes and limits (src/plugins.rs).
    with zipfile.ZipFile(io.BytesIO(data)) as payload:
        left = 128 * 2**20
        if len(payload.infolist()) > 512:
            raise SystemExit("Too many view files")
        for member in payload.infolist():
            name = member.orig_filename
            if linux:
                allowed = name == "render" or name.startswith("assets/")
            else:
                allowed = name.startswith("Render.app/Contents/")
            if ((name != "view.json" and not allowed)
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
            path.chmod({"render": 0o700, RENDER: 0o755}.get(name, 0o644))


def finish_entry(archive, work, doc, signature, index, entry):
    # Check, expand and wrap the same payload, even if the ZIP changes.
    with archive.open("rb") as source:
        data = source.read(MAX + 1)
    if 20 + len(doc) + len(signature) + len(data) > MAX:
        raise SystemExit(f"{archive.stem}.fpview exceeds 25 MiB")
    if entry["size"] != len(data) or entry["sha256"] != hashlib.sha256(data).hexdigest():
        raise SystemExit("The signed catalog does not match the view and ZIP")
    linux = entry["platform"] == LINUX
    folder = work / "linux" if linux else work
    expand(data, folder, linux)
    if read_view(folder / "view.json") != entry["view"]:
        raise SystemExit("The signed catalog and view.json disagree")
    render = (folder / ("render" if linux else RENDER)).read_bytes()
    # ELF magic, ELFCLASS64 and e_machine (EM_X86_64, little endian).
    if linux and (render[:5] != b"\x7fELF\x02" or render[18:20] != b"\x3e\x00"):
        raise SystemExit("Expected an ELF64 x86-64 render")
    package = envelope(doc, signature, index, data)
    path = archive.with_suffix(".fpview")
    (work / path.name).write_bytes(package)
    print(f"{path}: {len(package)} bytes, SHA-256 {hashlib.sha256(package).hexdigest()}")
    print(f"render: {len(render)} bytes, SHA-256 {hashlib.sha256(render).hexdigest()}")


def finish(mac, work):
    # view-stage has checked the signature on the private copies in work.
    doc = (work / "catalog.json").read_bytes()
    signature = (work / "catalog.json.minisig").read_bytes()
    if len(doc) > 256 * 1024 or len(signature) > 8192:
        raise SystemExit("Catalog or signature exceeds the install limit")
    catalog = json.loads(doc)
    if (type(catalog) is not dict or set(catalog) != {"catalog", "entries"}
            or type(catalog["catalog"]) is not int or catalog["catalog"] != 1
            or not isinstance(catalog["entries"], list) or len(catalog["entries"]) not in (1, 2)):
        raise SystemExit("Invalid signed catalog")
    for index, entry in enumerate(catalog["entries"]):
        platform = (MAC, LINUX)[index]
        if (type(entry) is not dict or set(entry) != {"view", "platform", "size", "sha256"}
                or entry["platform"] != platform or not valid_view(entry["view"])
                or type(entry["size"]) is not int or not 1 <= entry["size"] <= MAX
                or not isinstance(entry["sha256"], str)
                or not re.fullmatch(r"[0-9a-f]{64}", entry["sha256"])):
            raise SystemExit("Invalid signed view entry")
        view = entry["view"]
        if mac.name != archive_name(view, MAC) or view != catalog["entries"][0]["view"]:
            raise SystemExit("The signed catalog does not match the view and ZIP")
        archive = mac.with_name(archive_name(view, platform))
        finish_entry(archive, work, doc, signature, index, entry)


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
    measure.add_argument("--unsigned", action="store_true", help="stop at the ZIPs and catalog")
    measure.add_argument("--linux", type=Path, help="directory holding view.json, render and assets")
    signed = action.add_parser("finish", help="assemble and expand for view-stage's Mac checks")
    signed.add_argument("archive", type=Path, help="the Mac ZIP, beside any Linux ZIP")
    signed.add_argument("work", type=Path, help="scratch directory with the verified catalog and signature")
    args = parser.parse_args()
    if args.action == "bundle":
        bundle(args.view, args.binary, args.folder)
    elif args.action == "pack":
        pack(args.folder, args.out, args.unsigned, args.linux)
    else:
        finish(args.archive, args.work)
