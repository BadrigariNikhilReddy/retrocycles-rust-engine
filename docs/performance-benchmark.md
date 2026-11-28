# Retrocycles performance benchmark

The controlled comparison was run on 2026-11-28 using an Intel Core
i3-1305U and Intel UHD Graphics. Both clients used a 640x480 window, the
stock square arena, one local player, one AI, installed assets, and three
60-second samples.

| Condition | Average FPS | Median frame | 1% low |
| --- | ---: | ---: | ---: |
| Original, effective refresh lock | 59.99 | 16.67 ms | 51.27 FPS |
| Rust, V-Sync enabled | 59.79 | 16.68 ms | 39.26 FPS |
| Rust, uncapped headroom | 562.61 | 0.92 ms | 75.53 FPS |

The original SDL/OpenGL client remained locked to the desktop refresh even
with its V-Sync and FPS-limit settings disabled. The V-Sync rows are therefore
the matched presentation comparison. The uncapped Rust result measures
headroom and is not evidence that the engine is intrinsically faster because
the rendered scenes are not yet equivalent.

The Rust uncapped profile averaged 0.0022 ms of simulation, 0.379 ms of render
and presentation submission, and 1.325 ms of GPU-completion wait per frame.
It issued approximately 14.7 draw calls and 308 triangles per frame. Collision
queries consumed 32 ms over a 60-second run. About 137,000 allocations and
23 MiB of allocation traffic occurred per run.

The primary measured limit is presentation/GPU synchronization, not simulation
or collision. Rust tail-frame pacing at V-Sync is currently worse than the
original. Status-caption allocation caching, collision scratch-buffer reuse,
and a deadline-based optional limiter are measurable follow-up candidates.
No performance improvement is claimed without a repeated controlled benchmark.
