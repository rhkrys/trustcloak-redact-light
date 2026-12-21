# ADR 0002: ffmpeg as a separate program

Status: Accepted (2026-12)

## Context

We need to decode many containers and codecs, encode MP4 and copy audio untouched. ffmpeg does
this best, but it is LGPL (or GPL with some build options), and the app is MIT. Common H.264
encoders bring their own licence and patent questions.

## Decision

- Run **ffmpeg and ffprobe as separate programs** and talk to them over pipes (raw frames on
  stdin/stdout, JSON from ffprobe). Never link ffmpeg libraries into our binaries.
- Start them with an argument list, never through a shell.
- Use an **LGPL build** only. Releases that bundle ffmpeg ship the exact source tarball, the
  build flags, the LGPL text, and the About line "This software uses libraries from the FFmpeg
  project under the LGPLv2.1".
- **No OpenH264 in v1.** Encode with the platform encoder (VideoToolbox on macOS, Media
  Foundation on Windows) or the system ffmpeg / SVT-AV1 on Linux.

## Consequences

- Our code stays MIT; users can swap in their own ffmpeg build.
- Pipe overhead is small compared with detection.
- We must find ffmpeg at run time and give a clear error when it is missing or too old.

## Alternatives

- **Link `libav*` through Rust bindings**: faster, but LGPL linking rules complicate static
  builds and installers.
- **GStreamer**: also LGPL, larger install, less familiar to users.
- **Pure-Rust decoders**: too few codecs today.
