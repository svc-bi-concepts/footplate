# Building a Lines view

Open Settings → Plugins to review a signed view and its permissions.
Choose Install from file… for a downloaded `.fpview`, or Install beside a
catalog entry. Footplate checks the catalog when you open the section and
when you choose Check for updates. Update accepts only a newer version and
keeps the switch as you left it. The switch shows or hides the view below
Lines. Remove… asks once before deleting the package and its switch state.

On Linux and Apple silicon Macs, selecting an enabled view opens the
current depot or flow in its pane. If a check fails, the pane and the
installed row in Settings show why. Where the pane offers Retry, press
0 to try again. There are no packages for Intel Macs or Windows.

On Linux, install bubblewrap 0.8 or later at `/usr/bin/bwrap`. On the first
launch, Footplate checks that bubblewrap can create the required namespaces
and prevent the view from creating nested user namespaces. If the check
fails or times out, the view stays closed. Footplate keeps the result
until you quit. Restart it after fixing the problem to run the check again.

Each Linux launch checks the signed package and checksum again and
expands it into a fresh directory. The view runs as `/view/render` with
its package mounted read-only at `/view`. For libraries and driver data
it can read `/usr/lib`, `/usr/share`, `/lib` and, where present, `/usr/lib64`
and `/lib64`. It has its own `/proc`, a minimal
`/dev`, a scratch home at `/home/view` and a private `/tmp` for temporary
files and `XDG_RUNTIME_DIR`. It has no access to the host network, your
home directory or your display sockets.

The view can fork inside the same sandbox and run `/view/render` again.
Footplate supplies no `PATH` and mounts none of the host's standard program
directories, so the view cannot run `/bin/sh`. Linux limits what the view
can run by which files it can see. Executables in the library and data
directories may still run.

Only a view with the `gpu` permission gets GPU render nodes
(`/dev/dri/renderD<number>`). For each node, it can follow
`/sys/dev/char/<major>:<minor>` into the device's read-only directory
under `/sys/devices`. The rest of sysfs stays hidden. A GPU view needs
at least one render node with a matching sysfs entry to start.

On an Apple silicon Mac, Footplate starts the view in a fresh Seatbelt sandbox
and checks the sandbox before sending the first request. Seatbelt denies
fork and allows exec only for the view's own renderer. A view with the
gpu permission gets Metal and its own shader cache. Footplate empties the
cache before launch and again when the view stops. Only one copy of a view
can run at a time. A second window waits up to 15 seconds for it to close.

## Package store

| System | Directory |
| --- | --- |
| macOS | `~/Library/Application Support/footplate/plugins/v1` |
| Linux | `$XDG_DATA_HOME/footplate/plugins/v1`, falling back to `$HOME/.local/share/footplate/plugins/v1` |
| Windows | `%LOCALAPPDATA%\footplate\plugins\v1` (reserved, no compatible package format yet) |

Footplate checks the catalog's detached minisign signature against the
yardr release public key. At installation it checks the platform, payload
length and SHA-256, expands the ZIP in a private directory and compares
`view.json` with the signed manifest. Only then does it replace
`<id>.fpview`. Listing reads the signed headers. A sibling `<id>.disabled`
marks a hidden view. The catalog path on yardr.dev is
`/footplate/plugins/v1/`. File installation works without a published catalog.

On macOS the installer sets quarantine and checks the Developer ID signature
of `Render.app` against the team and view ID. It keeps the expanded files
read-only in `<id>/`. Only `view.json` and `Render.app` belong there.
An update swaps in a fresh directory. Remove deletes it along with the
package. On each launch Footplate checks the signed envelope and checksum
again, compares the installed files with the package and verifies the code
signature. Close the view in other windows before updating or removing it.

## Authoring

Put `view.json` at the ZIP root. For Linux include an executable named
`render` and optional files under `assets/`. For macOS put the executable at
`Render.app/Contents/MacOS/render` and all assets inside the bundle under
`Render.app/Contents/`. Bevy finds `assets` under `Contents/Resources`
through the launcher's `BEVY_ASSET_ROOT`. Include only regular files, at most 512 files and
128 MiB expanded. The signed package including its envelope must fit in
25 MiB. Use the platform name `<os>-<arch>`, for example `macos-aarch64` or
`linux-x86_64`.

For local tests, build a debug binary with `FOOTPLATE_DEMO_PLUGIN_KEY` set
at compile time to the base64 public key of a throwaway signing key. Put
`catalog.json`, `catalog.json.minisig` and
`<id>-<version>-<platform>.fpview` in a `catalog` directory beside the
binary. A release build accepts only the release key.

The embedded manifest, at most 4096 bytes, looks like this.

```json
{
  "manifest": 1,
  "api": "lines-v1",
  "id": "stops",
  "label": "Stops",
  "description": "See the beads at each stage on a track plan.",
  "icon": "track",
  "version": "0.1.0",
  "permissions": ["rail.view", "selection.read", "lines.read", "beads.read", "beads.open"]
}
```

The four required permissions are rail.view, selection.read, lines.read
and beads.read. They cover one rail item, the selected flow or depot,
its stages and the bead projection below. Optional beads.open lets the
person open a returned bead in Footplate. Optional gpu requests GPU access. Versions are three decimal components, with no leading zeroes,
prerelease or build suffix. Increase the version on every update.

Use up to 48 lowercase ASCII letters, digits and hyphens in the ID. Match
the directory name and avoid the reserved names chat, decisions and timetable.
The short label can have up to 12 characters. Choose track or cabin for the icon.

## Request

Read one UTF-8 JSON object per line of stdin. The example below is one
request, expanded for reading. The limit is 8 MiB including the newline.

```json
{
  "api":"lines-v1", "id":1, "screen":[800,600,1], "dark":true,
  "camera":[1,0,0],
  "data":{"depots":[{"name":"works","flows":[
    {"name":"0","label":"default","landings":[{"bead":"w-0"}],
     "stages":[{"stage":"review","group":"builders","terminal":false,
       "human":false,"lamp":"none","limit":2,"taken":1,
       "beads":[{"bead":"w-1","tone":"none","working":true}]}]}
  ]}]}
}
```

The screen gives the panel width and height in logical pixels and the device
scale. The camera gives zoom relative to fit (0.5 to 8) and the translation
of the fitted centre in logical pixels. For a fitted point p and screen
centre c, draw at `c + (p - c) * zoom + translation`. Y increases downward.
Input may be coalesced. Each camera is absolute.

Data holds a single depot with either all its nonempty flows or just the
selected one. Flow names are local numeric keys, labels are the names to
show. A seat limit or count may be null. Stages follow their served order.
The host omits titles, notes, prompts, credentials and source paths.
When data is null, reuse the last snapshot. The host sends a full snapshot
on a new connection or a selection change.

## Reply

Reply in order. Write a four-byte unsigned little-endian length, that many
bytes of UTF-8 JSON, then exactly width × height × 4 bytes of opaque BGRA,
row by row from the top left. Flush after every reply. Send diagnostics to
stderr. The response must arrive within 15 seconds.

```json
{"api":"lines-v1","id":1,"size":[800,600],
 "wagons":[["w-1",[380,280,40,20]]],"overflow":[],
 "stations":[["review",[400,310]]],"lines":[["default",[80,300]]]}
```

Echo the request ID. Size is in device pixels, computed by rounding each
logical dimension times device scale to the nearest integer, halves up.
Maximum 8192 per side and 16,777,216 total pixels. Use logical panel pixels
for all overlays. A wagon names a bead in the current snapshot and a rectangle
given by left, top, width and height. Footplate owns hover, selection and
opening the bead. Overflow pairs a count with a point. Stations and lines
pair labels with points. Footplate draws the labels and may omit those that
overlap. Always send all four arrays, even if empty. Metadata is limited to
1 MiB and 8192 entries combined. The renderer cannot request yard operations
over this protocol. The executable itself remains trusted local code.

## Optional IOSurface frames on macOS

The first request can include `"transports":["pipe","iosurface"]`. Ignore
it to keep replying with pixels on stdout. To accept, keep the snapshot
and send the usual header with empty arrays and `"transport":"iosurface"`.
Flush without writing pixels. Only this first reply may choose a transport.

The next request has a new ID and three extra fields. For example,
`"surfaces":3,"service":"dev.yardr.footplate.lines.1234.1","slot":0`.
When `surfaces` appears, look up that bootstrap service once. Send an
empty Mach message with a send-once reply right. Footplate checks the
sender PID, sends the three IOSurface send rights in one complex reply
in slot order and closes the service. Import the surfaces and release the
rights. The sandbox allows lookup of that one name and access to
`IOSurfaceRootUserClient` only on launches offering this transport.

Every frame request names the one writable slot. Write opaque BGRA at the
requested device size, respecting the surface stride. Finish GPU work or
unlock the CPU write before replying. Send the usual projection header
with `"surface":0` for slot 0, for example, and no pixel bytes. Wait for
a new grant before writing again. Footplate returns a slot after the last
scene and GPU command using it have let go. A missing, early, out-of-range
or ungranted slot ends the view.

When the device dimensions change, replace the entire ring using the
new request's `surfaces` and `service` fields, even if the service name
is unchanged. Release the old surfaces on replacement and exit.

## Optional animation

Include a `motion` array of logical rectangles `[left, top, width, height]`
for parts of the picture that need another pose. Omit it or send an empty
array for a still frame. Rectangles count toward the 8192-entry limit.
The host sends another request at up to 30 frames per second while an
animated area is visible and the window is in front. The data can be null
and the camera unchanged. Use elapsed time for animation. Reuse the layout
and projected hit targets until the scene or camera changes.

The bead drawer clips the canvas. Keep drawing at the requested dimensions.
The host handles the temporary horizontal offset, hit testing and whether
the drawer covers all animation.
