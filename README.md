# rOsmo360

> 🎄 **An early Christmas gift from Norway: rOsmo360 has reached v1.0!**
>
> It has already become more than I imagined at first. I want to thank the contributors, and the users with their good suggestions, for making rOsmo better.
>
> It is a small product, and I had actually tried several times to make something usable, but failed. With today's modern AI, the border between the impossible and the possible seems to be getting more and more blurred. Finally, the joy of using the operating system you want and the tool you need can be decided more by us, the users and the community, instead of by what the corporations decide for us.
>
> I wish everyone a peaceful holiday. I have more plans, both for rOsmo and for other projects on GitHub.
>
> Holiday greetings from Ole and his crew of Claude agents 🙂

A 360° video player and editor for **DJI Osmo 360** footage, written in Rust. It plays the camera's `.OSV` files directly: it stitches the two fisheye lenses, stabilises with the camera's gyro data and lets you look around freely, without going through DJI Studio. Then you can cut clips together on a timeline, with ordinary videos and photos beside them, keyframe the camera's view, add transitions, cutaways on a second video track, music, colour effects, titles and logos, and export a framed video.

![rOsmo360 editing a mountain hike: a rock tower under the title "Kyrkja, July 2026" with a small logo in the corner, and below it the view angles and the timeline: a text lane and an overlay lane, cuts from four clips with transitions between them, thumbnails and keyframe rows, and a soundtrack lane with its waveform and volume line](docs/screenshot.png)

**New here? Read the [user guide](docs/user-guide.md)**: the whole app, step by step, with screenshots.

Licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

Ready-made Linux builds, with an install script, an AppImage and a Flatpak, are on the [releases page](https://github.com/ravelund/rOsmo360/releases/latest), and a **Windows** zip as a **beta**; see [Installing](#installing). On an Apple Silicon Mac it builds from source; see [Building](#building).

## Why

I vibed this tool primarily for Linux, since I couldn't find anything close to DJI Studio there. The goal of rOsmo360 is to bring most of DJI Studio's playback and editing to Linux users. It isn't Linux-exclusive, though: it runs on Apple Silicon Macs too (built from source for now), and Windows support is coming soon.

## Features

### Playing

- **Stitching** with DJI's own calibration, read from each clip, keeping each lens's colours as the camera recorded them. Per frame it also:
  - shifts the lenses to line up close subjects, such as the hand on a selfie stick, so they don't ghost;
  - cuts cleanly to one lens where the two see different things (a fist in front of the sky), and blends everywhere else, so sun glare in one lens doesn't draw a line across the landscape;
  - fades each lens out smoothly where DJI's masks hide the selfie stick, so glare leaves no line in the sky.
- **Stabilisation** from the camera's built-in 1 kHz motion data, with rolling-shutter correction:
  - **Horizon**: a level horizon that follows where you point the camera.
  - **Lean**: the camera's own tilt and roll, smoothed: the shake goes, but the picture leans with a motorbike into a bend.
  - **Level**: a level horizon that stays pointing one way in the world while the camera turns.
  - **World lock**: the view stays fixed in the world, tilt included.
- **Free look**: drag to look around, scroll to zoom, and roll the view, or type the view's yaw, pitch, roll and field of view (or drag their names) to frame shots exactly alike.
- **Projections**: little planet (the default, like DJI Studio), perspective and flat equirectangular, and a **correction** that bends perspective any way towards the little planet, for wide shots.
- **Every video mode** of the Osmo 360, 100 fps included; export at the clips' own frame rate or one you pick.
- **Smooth playback** from the low-resolution proxy (`.LRF`), switching to the full-resolution frame when paused. On a fast GPU, or an Apple Silicon Mac, it can stream the full-resolution `.OSV` directly.
- **Hardware decoding** on any GPU vendor: Vulkan Video, VA-API or CUDA on Linux, VideoToolbox on a Mac, with a software fallback.
- **10-bit decoding** (a setting) keeps the Osmo's full 10 bits, for smoother skies and room to grade.
- **D-Log M** recognised from the clip itself (DJI tags it as ordinary BT.709) and turned into normal colours with DJI's LUT, added once to a **LUT library**; any `.cube` LUT works, per cut.
- **Sound**, in sync with the picture, with mute and volume in an Audio panel, and an **audio meter** of the mix (peak and RMS per channel, red past 0 dBFS, the loudest peak held), as the export will mix it.
- **Save photos** of a paused frame: the view as framed, at 3840 px on the long side, or the whole 360° sphere at 7680 × 3840.
- **Aspect lock** (16:9, 9:16, 4:3, 1:1, 2:1) for framing shots; saved views and exports take the same shape.
- **Panels** that open beside the view as you need them: effects, export, audio, settings, a title's text, and file information (right-click anything on the timeline).
- **Themes**: the dark Kanagawa Dragon by default, or any of iced's light and dark themes. Your settings are remembered between runs.

### Editing

- **Timeline** of cuts from one or more clips: split, trim, move and delete them, with undo and redo. Each cut shows thumbnails of its footage, its keyframes sit in rows under it, and the timeline zooms in for fine work. Drag the bar above it to give it, or the picture, more room.
- **Ordinary videos and photos** as cuts beside the Osmo clips: MP4, MOV and the like from a phone, a drone or an action camera (any frame rate, portrait too, and a phone's HDR, brought to normal colours by itself), and JPG, PNG, WebP and other pictures. They work like any cut, framed by pan and zoom keyframes, so a slow push-in over a photo comes free.
- **Keyframes** for the view: where it looks (yaw, pitch, roll), the zoom, and the projection with its correction, so a shot can pan, zoom or morph into a little planet. Each keyframe eases into the next smoothly, at a steady speed, or holds and then cuts. With Auto keyframe on, framing the view while paused keys it by itself. Every kind of keyframe mark drags along the timeline to retime it.
- **Follow the stick**: a keyframe can follow the selfie stick, and so whoever holds it, for a third-person shot that frames you automatically. It works from the camera's motion data, even straight below the camera.
- **Follow a subject by colour**: `rosmo360 track` finds a coloured subject (a friend's jacket, a tent) through a clip, and keyframes can follow it the same way.
- **Stabilisation per cut**: one cut world-locked, the next following the horizon.
- **Transitions** between cuts, picture and sound: a dissolve (crossfade), a dip to black or white, a wipe, a push, a slide, or a spin that whips the 360° view round into the next cut with motion blur. Select a cut in the overlap to frame it on its own.
- **A second video track** over the main one, for cutaways: a cut there covers the main track while it plays, comes in and goes out through a transition of its own, and has its sound mixed over the main track's, which carries on underneath. Turn its opacity down and the main track shows through. Drag cuts between the two tracks.
- **Music**: songs on a lane of their own under the edit, to move, trim, split and crossfade; it fades out by itself where the video ends. A project can start from a song.
- **Sound levels**: one slider for the clips' sound and one for the music, plus volume points over time on the music and on each cut's own sound, to dip the music under talk or tame the wind.
- **Colour effects**, keyframed per cut: exposure (brightening rolls highlights off instead of burning them out), contrast, highlights and shadows, temperature and tint (with a white-balance eyedropper), saturation, vibrance, a vignette, opacity, sharpness and noise reduction, in a side panel with a histogram, after the cut's LUT and its strength (keyframed too, so a LUT can fade in). Plus fades from and to black for the whole edit.
- **Titles and overlays**: a text track and an overlay track above the picture, for titles, captions and logos (PNGs keep their transparency). Text is typed in a panel of its own, with six built-in fonts that look the same on every computer (and your system's), size, colour, alignment, a shadow and an outline. Drag, size and turn items right on the view; their place, effects and opacity are keyframed, so a title can drift and fade.
- **Projects**: save the edit and open it again later, framed as you left it. A cut can carry a short note, shown on the timeline.
- **Export** the edit to MP4 with its sound, from 720p to 4K, in the aspect lock's shape, dithered so skies don't band. It renders on the GPU, about four times faster than the CPU (21 frames a second at 1080p on an RTX 3090).
- **Export for another editor**: a file per cut (`My hike - 001.mp4`, `- 002` …) with the music beside them as WAVs, graded or as shot (D-Log M left in log), and a DaVinci Resolve format (10-bit DNxHR HQX with PCM sound in `.mov`) that Resolve's free Linux version can read.

### Command line

- **Export** a clip with a fixed view or keyframed camera moves, or a whole project, in any shape such as 9:16.
- **Skim clips**: contact sheets of stitched frames (of a clip, or of a project: a row per cut headed with its edit time, the titles drawn in, the music's waveform underneath), and a per-second summary of the camera's motion and the sound level, for one clip or a whole folder.
- **Check an edit** for likely mistakes: cuts out of filming order, repeated footage, crossfades within one scene, pans too fast to follow, music that ends too soon.
- Stitch single frames or whole clips to equirectangular images and MP4 video.

## Requirements

- A DJI Osmo 360 clip (`.OSV`). Keep the `.LRF` proxy file next to it for the smoothest playback, and, for a clip filmed at 50 fps, for opening it in seconds the first time. Ordinary videos and photos can join it in an edit.
- `ffmpeg` and `ffprobe` on your `PATH` (the Flatpak and the Mac build bring their own).
- A GPU with Vulkan support (Linux) or an Apple Silicon Mac, with up-to-date drivers. It plays, decodes and exports.
- On Linux, ALSA for sound (`alsa-lib`, or `libasound2-dev` on Debian/Ubuntu). PipeWire and PulseAudio work through it.
- To build: Rust 1.88 or newer.

Developed and tested on Linux (KDE Plasma, NVIDIA RTX 3090) and on an Apple Silicon Mac (M4 Pro, macOS 27). Windows is in beta: tested in a virtual machine without a GPU, not yet on a real Windows PC.

## Installing

Ready-made builds for x86_64 Linux are on the [releases page](https://github.com/ravelund/rOsmo360/releases/latest). They run on Ubuntu 22.04, Debian 12, Fedora 36 and newer distributions. The install script and the AppImage use `ffmpeg` from the system, with its GPU decoders, so install it from your distribution first; the Flatpak brings its own.

- **Install script**: puts `rosmo360` in `~/.local/bin` and adds rOsmo360 to the application menu.

  ```sh
  curl -fsSL https://github.com/ravelund/rOsmo360/releases/latest/download/install.sh | sh
  ```

  Or download `rosmo360-x86_64-linux.tar.gz`, unpack it and run `./install.sh` in it. `--prefix /usr/local` (as root) installs for all users, and `--uninstall` removes it again.
- **AppImage**: download `rOsmo360-x86_64.AppImage`, make it executable (`chmod +x`) and run it. Without arguments, or given clips or a project, it opens the player. Commands work as with `rosmo360`: `./rOsmo360-x86_64.AppImage export clip.OSV -o out.mp4`.
- **Flatpak**: download `rOsmo360-x86_64.flatpak` and install it; the Freedesktop runtime comes from Flathub.

  ```sh
  flatpak install --user rOsmo360-x86_64.flatpak
  ```

  It brings its own ffmpeg (GPL, with VA-API, Vulkan and NVDEC decoding; built without `scale_cuda`, so exports decode with Vulkan, ~16 rather than ~21 fps at 1080p on an RTX 3090) and needs nothing else from the system. Commands work through `flatpak run io.github.ravelund.rOsmo360 export clip.OSV -o out.mp4`. It sees your files, but has a `/tmp` of its own, and keeps its settings and cache in `~/.var/app/io.github.ravelund.rOsmo360`. The sources of the ffmpeg and x264 inside are in `rOsmo360-flatpak-ffmpeg-sources.tar` on the same release.

**Windows (beta)**: download `rOsmo360-x86_64-windows.zip`, unzip it anywhere and double-click `rosmo360.exe`; dropping a clip or project on it opens that. It brings its own ffmpeg (in the `ffmpeg` folder beside it; GPL, with Direct3D 11, NVDEC and Vulkan decoding), and from a terminal it takes the same commands as on Linux (`rosmo360 export clip.OSV -o out.mp4`). The exe isn't signed, so Windows SmartScreen may warn the first time: **More info → Run anyway**. It's a beta: it has run in a virtual machine without a GPU (slowly, with exports on the CPU) and under Wine, but not yet on a real Windows PC with a graphics card, so GPU decoding there is untested. Reports are welcome in the [issues](https://github.com/ravelund/rOsmo360/issues). The sources of its ffmpeg are in `rOsmo360-windows-ffmpeg-sources.tar` on the same release.

## Building

```sh
cargo build --release
```

The program is `target/release/rosmo360`. `packaging/build-release.sh` builds the release files into `dist/`, inside an Ubuntu 22.04 container (docker), so they run on older distributions too.

The Linux release builds also have **zero-copy decoding** for exports (a test feature in the Export panel). It links ffmpeg's libraries into the program: `cargo build --release --features zero-copy` uses your system's (their development files, the Vulkan headers and libclang are needed), and `packaging/build-linux.sh` builds the release's way, with a small decode-only ffmpeg of its own linked in statically.

On an **Apple Silicon Mac** (with [Rust](https://rustup.rs) and `xcode-select --install`), `sh packaging/macos/build.sh` builds it, fetches a static arm64 ffmpeg (GPL, with VideoToolbox) and makes `target/release/rOsmo360.app` to open from the Finder. There's no signed download for the Mac yet.

For **Windows**, `sh packaging/windows/build.sh` cross-builds on Linux (docker, MinGW): `rosmo360.exe` with its icon, beside an ffmpeg built from pinned sources (GPL, with Direct3D 11, NVDEC and Vulkan decoding), zipped as `target/windows/rOsmo360-x86_64-windows.zip`, with those sources in `rOsmo360-windows-ffmpeg-sources.tar`.

Want to help? See [CONTRIBUTING.md](CONTRIBUTING.md), and [AGENTS.md](AGENTS.md) if you work with an AI coding agent.

## Usage

The **[user guide](docs/user-guide.md)** walks through the whole app with screenshots: watching, projections, stabilisation, the timeline, keyframes, transitions, music, effects, titles and overlays, projects and exporting.

```sh
rosmo360 play                 # opens the player; use Open clips… or Ctrl+O
rosmo360 play clip.OSV        # opens a clip straight away
rosmo360 play a.OSV b.OSV     # several clips, one after another on the timeline
rosmo360 play edit.json       # a saved project
```

In the player:

| Action | How |
|---|---|
| Look around | Drag (right-drag or Q/E rolls) |
| Zoom | Scroll, or `+` / `-` |
| Play / pause | Space |
| Seek | Drag the seek bar, or ← / → for 5 s |
| Step one frame (paused) | `,` and `.` |
| Stabilisation (of the playing cut) / projection | S / P, or the pickers in the top bar |
| Rolling-shutter correction | R, or the Effects panel |
| Mute / volume | M / the speaker opens the Audio panel |
| Settings: theme, 10-bit decoding, Auto keyframe, the view angles row | The cog at the top left, or Ctrl+, |
| What a file is and where it lives | Right-click its cut, song or picture on the timeline: the Info panel, with show in folder and copy path |
| Reset view / fullscreen | 0 / F |
| Type the view | The row under the transport row: Yaw, Pitch, Roll, FOV and Correction (Enter sets one; drag a name sideways, scroll or ↑ / ↓ on a field to nudge it, Shift for finer); Settings can hide it |
| More room for the timeline or the picture | Drag the bar between the view and the transport row; double-click puts it back |
| Keyframe the current view | K, or the ◆+ button (on a keyframe, it updates it) |
| Jump to the previous / next keyframe | `[` / `]`, or click a ◆ in the cut's View row |
| Move / delete a keyframe | Drag its mark (view, effects or motion) / Delete |
| How a keyframe moves on to the next | J cycles, or the Ease picker: smooth (◆), linear (●) or hold (■, stays put then cuts) |
| Make a keyframe follow the selfie stick or a subject | The Follow picker: Fixed, Stick, or Colour track (its mark gets a ring); for a colour track, the eyedropper: drag a box over the subject (a jacket, a tent) and it's tracked to the end of the cut |
| Keep the horizon level and the heading fixed | S to **level**: a keyframe's yaw is then a direction in the world, so a view stays on a summit through a pan |
| Zoom the timeline | Scroll on it (around the pointer), Ctrl+= / Ctrl+−, or the 🔍 buttons and slider; Ctrl+0 or ⟷ shows the whole edit |
| Scroll the zoomed timeline | Shift+scroll or a sideways scroll on it, or drag the bar under it; it follows the playhead while playing |
| Add clips to the edit | The film strip with a plus (Ctrl+O); several at once is fine |
| Split the cut at the playhead | C, or ✂ |
| Trim / move a cut | Drag its edge / drag the cut on the timeline |
| Delete the selected cut | Shift+Delete, or 🗑 |
| Add a cut over the main track (Video 2) | Put the playhead where it should start and click the two stacked frames with a plus; drag it to place it |
| Move a cut to the other video track | Drag it up onto Video 2 or down onto the main track, or select it and press V |
| See the main track through a Video 2 cut | Select it and turn Opacity down in the Effects panel (G) |
| Transition into a cut | Select it and press T (or the transitions button): pick dissolve, dip, wipe, push, slide or spin, its direction and length; or Shift-drag its left edge for a dissolve of any length |
| Frame the cut coming in during a transition | Pause in the overlap and click that cut |
| Add music | The note with a plus (top bar or start screen); it goes after the music already there |
| Move / trim / split / delete a song | Drag it (it snaps edge to edge) / drag its edges / C / Delete, with it selected; Shift-drag onto another song to crossfade them |
| Mix levels | **Clip sound** and **Music** in the Audio panel (the speaker) |
| Volume points | Ctrl+click on the music lane or on a cut; drag them up/down and sideways, Delete removes; K adds one at the playhead with a song or point selected |
| Colour effects and fades | G, or the sliders button: the Effects panel (the cut's LUT and its strength; sliders keyframe the cut's look at the playhead, opacity and LUT strength included; white-balance eyedropper; to all cuts; fades in/out) |
| LUTs | Settings (the cog, Ctrl+,): the LUT library (Add LUT…, ✕ to take one out) and the LUT clips filmed in D-Log M get when added |
| Add a title / a logo or picture | The T with a plus (the Text panel opens at the left) / the picture with a plus; both go in at the playhead, 5 s long |
| Place a title or picture | Paused, select it (on the view or its timeline block), then drag it, a corner to size it, the knob to turn it (Shift: 15° steps); or Across, Down, Size and Rotation in the Effects panel. Each change sets a motion keyframe at the playhead |
| Move / trim / delete a title or picture | Drag its block / its edges on the Text or Overlay lane / Delete |
| Undo / redo | Ctrl+Z / Ctrl+Shift+Z |
| Save / open / new project | Ctrl+S (Ctrl+Shift+S: save as) / Ctrl+Shift+O / Ctrl+N |
| Export the edit | The export button, an arrow out of a tray, or Ctrl+E: the Export panel, with the resolution (720p–2160p), the format (MP4; 10-bit DNxHR HQX and PCM in `.mov`, which DaVinci Resolve's free Linux version can read; or 10-bit HEVC from an NVIDIA card's encoder and PCM in `.mov`) and **A file per cut** ("project - 001" and on, the music as WAVs, for another editor; **Graded** gives them their LUTs and effects); the aspect lock sets the shape, 16:9 when free |

A project saves the cuts with their keyframes, transitions, effects and volume points, the music, the levels, the titles and overlays, the fades and the aspect lock, in the same file `rosmo360 export` renders (see below). Clips in the project's folder are stored by relative path, so the folder can be moved as a whole.

Command-line tools:

```sh
rosmo360 stitch clip.OSV -t 10 -w 4096 --stabilize horizon -o frame.png   # one frame to an equirect PNG
rosmo360 render clip.OSV -s 48 -d 12 -w 3840 --stabilize horizon -o out.mp4   # a span to an equirect MP4
```

Framed video:

```sh
rosmo360 export clip.OSV -s 30 -d 8 --view 40,-10 -a 9:16 -o reel.mp4   # a fixed view: yaw 40°, pitch −10°, vertical
rosmo360 export clip.OSV --reframe moves.json -o reel.mp4                         # keyframed camera moves
rosmo360 export clip.OSV --reframe moves.json --draft -o draft.mp4                # quick, soft draft from the proxy
```

Export stitches on the GPU with the player's shader (any vendor, through wgpu): about 21 frames a second at 1080p on an RTX 3090, four times the CPU stitcher. `--cpu` uses the CPU stitcher instead, as happens anyway without a usable GPU.

Angles are in degrees: yaw turns right, pitch looks up. With stabilisation on (horizon, the default), yaw 0 is straight ahead. A reframe file lists keyframes; each may leave out what stays the same:

```json
{
  "aspect": "9:16",
  "keyframes": [
    {"t": 28, "yaw": -20, "pitch": -5, "fov": 80},
    {"t": 32, "yaw": 100, "pitch": -15, "fov": 70},
    {"t": 34},
    {"t": 37, "projection": "little-planet", "pitch": -90, "fov": 130}
  ]
}
```

Exports are 1080p by default (1920 × 1080, or 1080 × 1920 for 9:16), a good quality for sharing online. `-r` picks `720p`, `1080p`, `1440p` or `2160p` (`4k`), meaning the short side in pixels. `-a` sets the shape (`16:9`, `9:16`, `1:1`, `4:5`, …) when the reframe file doesn't, and `--size 1234x567` gives an exact size.

To join cuts from one or more clips, write a project file and export it. A cut's `input` is an Osmo clip, an ordinary video or a picture (a picture has no length of its own: `"in": 0, "out": 5` shows it for 5 s). Each cut has its own keyframes, in clip time, and may set its own `stabilize` (`off`, `horizon`, `level`, `lock` or `lean`; otherwise `--stabilize`, horizon by default) and a `note`, which the player's timeline shows on the cut. Relative paths are relative to the project file:

```json
{
  "aspect": "9:16",
  "cuts": [
    {"input": "CAM_0037.OSV", "in": 28, "out": 32, "keyframes": [{"t": 28, "yaw": -20}, {"t": 32, "yaw": 60}]},
    {"input": "CAM_0043.OSV", "in": 5, "out": 8, "stabilize": "lock", "note": "the wave"},
    {"input": "CAM_0037.OSV", "in": 34, "out": 37, "keyframes": [{"t": 37, "projection": "little-planet", "pitch": -90}]}
  ]
}
```

A cut may also have:

- `crossfade`: seconds it overlaps the cut before, coming in from it through a transition (the edit is that much shorter);
- `transition`: how it comes in through that overlap: `"dissolve"` (the default, a crossfade), `"dip-black"`, `"dip-white"`, `"wipe-left"`, `"push-left"`, `"slide-left"` (also `-right`, `-up`, `-down`: the way the line or the picture moves) or `"spin-left"` / `"spin-right"` (the way the camera whips round). The sound crossfades whichever it is;
- `volume`: its own sound's level over time, `[{"t": 12, "volume": -10}, …]` in clip time and dB, straight lines between points;
- `effects`: colour keyframes in clip time, each holding the whole look (fields left out are 0, opacity and lut 1): `exposure` (stops, −3…3), `contrast`, `highlights`, `shadows`, `temperature`, `tint`, `saturation`, `vibrance` (−1…1), `vignette` (0…1), `opacity` (0…1, the rest black), `lut` (how much of the cut's LUT, 0…1), `sharpness` and `denoise` (noise reduction; both 0…1, cuts only), and `ease`;
- `lut`: a LUT applied before the effects: the name of one in the player's LUT library (`"DJI Osmo 360 D-Log M to Rec.709 V1"`, kept in rOsmo360's settings folder under `luts/`), or a `.cube` file, relative to the project. A missing one leaves the cut as filmed, with a warning.

On an ordinary video or a picture there's no sphere: a keyframe pans and zooms within the picture. `fov` 90 shows its whole height (and is where a cut without keyframes stays), 45 is a 2× zoom, and 90° of `yaw` or `pitch` moves the view one picture height.

And the edit as a whole: `sound` (the clips' level in dB), `fades` (seconds from and to black) and `music`, songs placed in edit time:

```json
{
  "cuts": [
    {"input": "CAM_0037.OSV", "in": 28, "out": 34,
     "effects": [{"t": 28, "exposure": 0.2, "highlights": -0.3, "vibrance": 0.2}]},
    {"input": "CAM_0043.OSV", "in": 5, "out": 12, "crossfade": 1,
     "volume": [{"t": 8, "volume": 0}, {"t": 9, "volume": -12}]},
    {"input": "CAM_0046.OSV", "in": 3, "out": 10, "crossfade": 0.8, "transition": "spin-right",
     "lut": "DJI Osmo 360 D-Log M to Rec.709 V1",
     "effects": [{"t": 3, "lut": 0}, {"t": 5}]}
  ],
  "sound": {"volume": -6},
  "fades": {"in": 1, "out": 2},
  "music": {
    "volume": -3,
    "clips": [{"input": "song.mp3", "at": 0, "in": 30, "out": 60, "fade_in": 2}],
    "keyframes": [{"t": 4, "volume": 0}, {"t": 5, "volume": -10}]
  }
}
```

A music clip plays `in` to `out` of its song from `at` in the edit; two may overlap partly, which crossfades them. Its `keyframes` are volume points in edit time, in dB on top of `volume`. The export ends with the last cut, fading out music that runs on.

A second video track goes in `video`, a list holding one track whose `cuts` are cuts like the main track's, each placed at `at` seconds in the edit and covering the main track while it plays:

```json
{
  "cuts": [{"input": "CAM_0037.OSV", "in": 0, "out": 30}],
  "video": [{"cuts": [
    {"input": "phone.mp4", "at": 8, "in": 2, "out": 6, "crossfade": 0.6, "out_crossfade": 0.6, "out_transition": "dip-black"},
    {"input": "CAM_0043.OSV", "at": 18, "in": 5, "out": 9, "effects": [{"t": 5, "opacity": 0.5}]}
  ]}]
}
```

`crossfade` and `transition` are how such a cut comes in over the main track, `out_crossfade` and `out_transition` how it goes out to it again (the same styles; left out, it cuts). The main track's sound carries on under it and its own is mixed over that, fading with its transitions. The edit is as long as the main track: a cut reaching past its end is cut off. Two of its cuts may overlap partly, which is a transition between them (the later one's `transition`). With `opacity` under 1 in its `effects` the main track shows through it; under such a cut a transition on the main track becomes a plain cut, and a spin in or out of it a dissolve. Clips export writes these cuts after the main track's, as `edit - V2 001.mp4` and on.

Titles go in `text` and pictures in `overlays`, each a list of lanes (the first lowest; text over the overlays) holding items one after another, in edit time like music:

```json
{
  "overlays": [{"items": [
    {"input": "logo.png", "at": 0, "in": 0, "out": 40,
     "motion": [{"t": 0, "x": 0.92, "y": 0.1, "size": 0.12}], "effects": [{"t": 0, "opacity": 0.85}]}
  ]}],
  "text": [{"items": [
    {"text": {"content": "Kyrkja\nJuly 2026", "font": "Bebas Neue", "size": 0.13, "colour": "#ffffff",
              "align": "centre", "shadow": true, "outline": {"colour": "#000000", "width": 0.05}},
     "at": 0.5, "in": 0, "out": 6,
     "motion": [{"t": 0, "x": 0.5, "y": 0.3}, {"t": 6, "x": 0.5, "y": 0.28, "size": 1.08}],
     "effects": [{"t": 0, "opacity": 0}, {"t": 0.8, "opacity": 1}, {"t": 5.2, "opacity": 1}, {"t": 6, "opacity": 0}]}
  ]}]
}
```

An item shows from `at` in the edit for `out − in` seconds. Its `motion` keyframes, in its own time from `in`, give its centre (`x`, `y`, 0…1 across and down the frame), `size` (1: a picture fits the frame, text is as big as its own `size`, a share of the frame's height) and `rotation` (degrees clockwise), eased like camera keyframes; left-out fields are their defaults (the centre, 1, 0). `effects` are as for cuts. Text takes `content`, `font` (the built-in Inter, Montserrat, Bebas Neue, Playfair Display, Caveat and Permanent Marker, or a system font; a missing one falls back to Inter), `size`, `colour`, `bold`, `align` (`left`, `centre`, `right`), `shadow` and `outline`. Clips export leaves titles and overlays out.

```sh
rosmo360 export edit.json -o edit.mp4
rosmo360 export edit.json --clips --handles 1 -o clips/      # a file per cut: "edit - 001.mp4", … with 1 s extra either side, the music as WAVs
rosmo360 export edit.json --clips --graded -o clips/         # the same, with the cuts' LUTs and colour effects
rosmo360 export edit.json --format resolve -o edit.mov       # 10-bit DNxHR HQX + PCM, for DaVinci Resolve on Linux
rosmo360 export edit.json --format hevc -o edit.mov          # 10-bit HEVC on an NVIDIA GPU's encoder + PCM
rosmo360 export edit.json --fps 30 -o edit.mp4               # at 30 fps whatever the clips' rate (100 fps clips: a third of the frames)
```

`--format resolve` exists because DaVinci Resolve's free version on Linux reads neither H.264/H.265 nor AAC. DNxHR is an editing format, so the files are large: about 28 MB a second at 1080p. Exports decode at 8 bits unless `ROSMO360_10BIT=1` is set, the command line's version of the player's 10-bit setting; MP4s are dithered down to 8 bits either way.

`--format hevc` encodes on the GPU (ffmpeg's `hevc_nvenc`, so it needs an NVIDIA card and an ffmpeg built with NVENC), which takes the encoding off the CPU: at 2160p50 the H.264 encoder kept about 19 cores busy, NVENC leaves the export using about 6, so several exports can run side by side. It keeps 10 bits like `resolve`, in far smaller files (around 33 Mbit/s, 4 MB a second, at 2160p50), for editors that read H.265, such as DaVinci Resolve Studio.

`t` is the clip time in seconds; `projection` is `perspective`, `little-planet` or `equirect`; `correction` (0–1) bends the mapping from perspective (0) to the little planet's (1), and defaults to the projection's own; `ease` (how a keyframe moves on to the next) is `smooth` (the default), `linear` or `hold`. Perspective and little planet morph smoothly into each other.

Instead of `yaw` and `pitch`, a keyframe can say `"follow": "stick"`: it then looks along the selfie stick, at whoever holds it, plus `offset_yaw` and `offset_pitch` (degrees). For a third-person shot from above and behind, try `{"t": 30, "follow": "stick", "offset_pitch": 25, "fov": 100}`. Following carries on to the next keyframes until one gives its own `yaw` and `pitch`.

To follow something else, track it by colour first, then give the track's file as `follow` (relative to the project or reframe file):

```sh
rosmo360 track clip.OSV --colour "#e8641e" -s 12 -d 15 > friend.csv   # --near YAW,PITCH where it starts, if it isn't the biggest patch of that colour
```

```json
{"t": 12, "follow": "friend.csv", "offset_pitch": 10, "fov": 80}
```

The CSV has, every 0.1 s, the subject's direction in the camera, its yaw and pitch as world directions (as in `--stabilize level` and `scan`'s heading) and its size; empty rows where it was lost. Pick a colour that stands out: the sky, grass and rock won't do.

Skimming a clip:

```sh
rosmo360 info clip.OSV                      # length, frame rate, recording time, kind (osv, video, picture) and colour (normal, D-Log M), as JSON
rosmo360 preview clip.OSV -o sheet.png      # 24 moments on one contact sheet, marked with time and yaw
rosmo360 preview clip.OSV --reframe moves.json -o check.png   # the framing at each keyframe
rosmo360 preview edit.json -o check.png      # a project: a row per cut, framed as the export (--every N for more)
rosmo360 preview edit.json --tile 200 --columns 6 -o check.png   # a long edit on one readable sheet
rosmo360 scan clip.OSV > scan.csv           # per second: heading, tilt, turning, shake, loudness
rosmo360 scan clip.OSV --image > scan.csv   # and open sky, skyline height, views out to the horizon
rosmo360 scan ~/Videos/Hike -o scans/        # a CSV per clip in a folder, four at a time
rosmo360 check edit.json                    # likely mistakes in an edit, a line each
```

A project's sheet heads each row with the cut's edit time, number, clip and in–out points (`2:16.4 #23 0036 18.0-25.0`), labels each tile with its edit and clip time, draws the titles and overlays, and runs the music's waveform under each row. `check` lists cuts out of the order they were filmed in, a cut repeating footage the cut before shows, crossfades between cuts of one clip seconds apart, pans over 30°/s (`--fast-pan`; it says whether the keyframes or the camera's own turning make them), cuts under a second, and music ending before the edit or running far past it.

Clips' telemetry and thumbnails, and songs' waveforms, are cached in `~/.cache/rosmo360`, so a clip opens in a fraction of a second after the first time (a 13-minute 50 fps clip from a USB hard disk: 8 s the first time with its `.LRF` beside it, where the motion data is read from, 128 s without; then 0.4 s). `rosmo360 cache add FOLDER` caches a folder's clips ahead of time, `rosmo360 cache move FOLDER` keeps the cache elsewhere (or set `ROSMO360_CACHE` for one run), `rosmo360 cache` shows where it is and its size, `rosmo360 cache clear [--older-than DAYS]` empties it, and `--no-cache` on any command bypasses it.

`rosmo360 --help` lists everything, including `rig` (calibration as JSON), `imu` (motion data as CSV) and `seam` (seam quality report).

## Roadmap

- Osmo 360 photos as cuts, looked around in like a frozen clip.
- Picture-in-picture video on the overlay track.
- 360° metadata on equirectangular exports, so YouTube and VR players show them as 360° video.
- Smooth full-resolution playback on modest hardware, and faster 10-bit exports (zero-copy decoding).
- Windows out of beta, once it's been tested on real PCs with a GPU; a signed Windows exe and a signed macOS download.
- LUTs chosen by camera for ordinary videos (a DJI Action's or a phone's log).

## License

rOsmo360 is licensed under either of

- the [MIT License](LICENSE-MIT), or
- the [Apache License, Version 2.0](LICENSE-APACHE),

at your option. Unless you state otherwise, any contribution you submit for inclusion in rOsmo360 is dual-licensed as above, without any additional terms or conditions.

The Linux release binaries contain parts of [FFmpeg](https://ffmpeg.org) (its libavformat, libavcodec and libavutil, built without GPL parts) under the LGPL 2.1 or later, for zero-copy decoding; their licence is included with each build and their source is `rOsmo360-linux-ffmpeg-sources.tar` on the release page.

The built-in fonts in [`fonts/`](fonts/) keep their own licences (the SIL Open Font License 1.1, and Apache 2.0 for Permanent Marker), included beside each font and with every release; see [`fonts/README.md`](fonts/README.md).

The Vibing with Ravelund logo ([`vibewithravelund-lowres-corrected.jpg`](vibewithravelund-lowres-corrected.jpg)) and the screenshots ([`docs/screenshot.png`](docs/screenshot.png) and those in [`docs/guide/`](docs/guide/)) are not covered by these licences; all rights reserved.

## Support

rOsmo360 is free, and it always will be. If you find it useful and feel like buying me a coffee, you can do that through [PayPal](https://www.paypal.com/donate/?hosted_button_id=78BF2LSB8FGR8). Thank you! ☕

## Credits

Made by **Vibing with Ravelund**, 2026. rOsmo360 was built through AI-assisted ("vibe") coding with Claude.

It stands on the shoulders of:

- [telemetry-parser](https://github.com/AdrianEddy/telemetry-parser) by Adrian Eddy, which reads the camera's calibration and motion data;
- [iced](https://iced.rs) (GUI), [wgpu](https://wgpu.rs) (GPU rendering), [cosmic-text](https://github.com/pop-os/cosmic-text) (drawing titles), [cpal](https://github.com/RustAudio/cpal) (sound) and [rfd](https://github.com/PolyMeilex/rfd) (file dialogs);
- the fonts Inter, Montserrat, Bebas Neue, Playfair Display, Caveat and Permanent Marker, by their designers, as published on [Google Fonts](https://fonts.google.com);
- [FFmpeg](https://ffmpeg.org), used as an external program for decoding.

rOsmo360 is an independent project. It is not affiliated with or endorsed by DJI. DJI, Osmo and DJI Studio are trademarks of SZ DJI Technology Co., Ltd.
