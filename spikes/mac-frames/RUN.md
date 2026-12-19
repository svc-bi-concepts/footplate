# Mac Lines frame proof (footplate-607m)

Run on the M4 with the 5K display at 2× and Rust from the depot's
toolchain file. This workspace uses the private read-only Signalbox
reference at 0911bb8. Set `SIGNALBOX` to its absolute checkout path if it is
outside the yard's usual reference directory. No yard or credentials needed.

    cd spikes/mac-frames
    ./prepare.sh
    cargo build --release
    target/release/mac-frames probe

Preparation links the checkout and the renderer assets beside the binary,
copies the pinned gpui-pre-apple from Cargo's registry into local/apple and
applies bgra.patch there. Run it again after a clean or patch change.
Nothing in the registry, reference checkout or product build is patched.

The probe checks two different child processes. The first applies a deny
default Seatbelt profile after exec and before mapping inherited fd 3.
The host checks every byte the child wrote. Only the host calls shm_open
and shm_unlink. The second receives three send rights and writes a distinct
value to each surface. The host checks them through CoreVideo. This tests
the transports, not the full launcher or GPU sandbox of B2.

## Measure

Use the release binary directly. Leave the display at 2560 × 1440 logical,
the benchmark window visible and the machine otherwise quiet. The last
argument below is seconds **per mode**, 30 by default.

    caffeinate -udi target/release/mac-frames iosurface signal 2200 2 1
    caffeinate -udi python3 matrix.py --smoke
    caffeinate -udi python3 matrix.py
    python3 matrix.py --report target/$(git rev-parse --short HEAD)/frames.jsonl

Commit the tested source before running the full matrix. Each complete
fit/animation pair is checkpointed under target/<short SHA>/ and reused
on restart. Smoke runs never populate that directory. A fresh process
pair per case gives each arm the same starting point. The width picks
1440 × 900 or 2200 × 1400. Scale 1 and 2 control the renderer's device
pixels. The gpui window stays the same logical size on the physical 2×
display and checks its actual size and backing scale in paint.

* `cpu` fills an opaque BGRA gradient with a moving stripe. `signal`
  runs Signalbox's Bevy Renderer on yards/line.json at 09:20 in the dark
  theme. For animation it zooms 5× around the first station and checks for
  readable motion. The fixture lives in the child. There is no live data,
  hit testing, or work to update a yard during the measurements.
* `pipe` sends a length-prefixed JSON header followed by the full BGRA
  payload. `fd` and `iosurface` first exchange an offer and acceptance.
  The child copies the same completed frame to the selected transport
  before replying. Signalbox retains its normal GPU readback in all arms.
  The fd host copies once into owned image storage. Both image arms discard
  the last atlas entry on replacement. The surface arm uses three host-owned
  IOSurface-backed buffers. The host checks the requesting PID and hands
  over send rights once. The child locks and unlocks a specified slot, the
  host validates the reply and samples BGRA directly with CoreVideo/Metal.
  The next request waits for GPU completion and rotates to another slot.
  EOF stops the child, the host waits for it, then drops the window.
* Prime both camera positions before starting. Fit asks once and idles,
  so its percentiles describe one frame. Animation schedules 360 ticks,
  skipping those still occupied by the last frame. Count completed frames,
  requests written and scheduled ticks separately. A final pending frame
  drains before shutdown. A broken exchange or missed Metal callback
  invalidates the case. The Python runner bounds each subprocess lifetime.
* Each `frames` entry holds three durations in ms. The first two start just
  before writing the request and end at the return from gpui's paint call
  (including atlas upload) and at Metal command completion respectively.
  Neither measures physical scanout. The third adds RenderImage construction,
  paint and Metal draw entry through completion, excluding time waiting
  for gpui to schedule the frame. The table shows nearest-rank latency
  percentiles and mean gpui cost.
* Each `samples` entry holds host CPU, host RSS, child CPU and child RSS,
  sampled with ps once per second. CPU is the mean of %cpu readings, where
  100% is one core. RSS in MiB is median of the last five readings / peak.
  The gate uses unrounded paint p95 < 83 ms and host CPU ≤ 27.48% on
  animated 2200 × 1400 at 2×. Check both renderers before choosing an arm.

The display must be awake for gpui to paint. The caffeinate flags above
wake it and prevent idle sleep for that invocation. The session can coalesce
ordinary sleeps by more than half a frame. A one-shot kqueue timer with
NOTE_CRITICAL paces requests without spinning. The raw log's wake_ms holds
lateness at each available tick. The runner rejects a full animation run
with median timer lateness of 10 ms or more.
