<div align="center">
  <img src="snowrust-cover.png" width="100%" alt="SnowRust for Windows 11 x64 — interactive snow for your desktop">
  <p><strong><a href="https://github.com/shinich-cloud/SnowRust/releases/latest/download/SnowRust-Windows-x64.exe">Download for Windows x64 ↓</a></strong> &nbsp; &middot; &nbsp; <a href="https://github.com/shinich-cloud/SnowRust/releases/tag/v12.0.1">Release notes</a> &nbsp; &middot; &nbsp; <a href="#controls">Controls</a> &nbsp; &middot; &nbsp; <a href="#build">Build from source</a></p>
</div>

## SnowRust 12.0.1

Snow gathers on window ledges and pine branches as you work. Minimize a window to watch its snow slide off, shake the tree to scatter flakes, or roll a snowball with your pointer.

The redesigned panel groups snow and tree controls separately. The status badge shows whether the scene is running or paused. Labels stay aligned as you adjust the sliders.

Run **SnowRust-Windows-x64.exe** on Windows 11. No installer required. If an earlier version is running, close it first with <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Q</kbd>.

<img src="snowrust-panel-12-0-1.png" width="100%" alt="SnowRust 12.0.1 settings alongside two snowmen and a decorated tree with snow on its branches">

<sub>Rendered with SnowRust 12.0.1. The mountain wallpaper is for this preview only.</sub>

## Make your first snowman

<img src="snowrust-motion-hd.gif" width="100%" alt="A second snowball settles onto the first, a face appears, and a side impact turns the snowman back into a drift">

1. **Roll.** Let snow gather, then sweep along a snowy edge without clicking. Move away from the edge before starting another ball.
2. **Stack.** Drag the smaller ball just above the larger one and release. The head settles and the eyes follow your pointer. Right-click the head to change outfits.
3. **Rebuild.** Roll a ball into the base from the side. Once the pieces settle, roll a fresh ball from the drift.

## Controls

| Action | Effect |
| --- | --- |
| Briefly brush the snowy edge without clicking | Scatter loose snow |
| Continue along the same edge | Roll one ball and leave a track |
| Drag and gently drop one ball onto another | Build a snowman with two or three balls |
| Drop a heavy ball on a snowman or add a fourth ball | Collapse the stack into a mound and use its snow again |
| Roll into the base from either side | Break the figure into clumps that settle into a drift |
| Drag the body or the tree | Pick it up and move it |
| Drag the head or use Shift + drag | Detach one ball |
| Right-click the head | Cycle outfits |
| Throw a ball hard | Shatter it on impact |
| Ctrl + Alt + S | Freeze the visible scene or resume |
| Ctrl + Alt + Q | Quit |

The overlay uses the primary display. Snow starts gradually, so allow time for a layer to form. The panel controls snowfall, wind, window accumulation and tree height (91 to 308 px). Drag the tree to reposition it. The tree stays behind ordinary windows by default. Turn this off to see it over a maximized app. Full-screen mode still hides the overlay. Changes to the scene while paused take effect on resume.

## Performance

The simulation runs at 120 Hz. The overlay targets 24 FPS during quiet snowfall, 60 FPS for motion and up to 120 FPS while you drag or roll. A detected full-screen app hides the overlay and suspends the simulation after about a quarter of a second. Restoring the desktop resumes the scene. Windowed games may keep the overlay active.

## Build

Use stable Rust with Cargo on Windows x64. For the MSVC toolchain, install Visual Studio Build Tools with Desktop development with C++ and a Windows SDK. No third-party Rust crates are required.

```powershell
cargo test --locked
# Optional hit-test on an interactive Windows desktop
cargo test --locked interactive_targets -- --ignored
cargo build --release --locked
.\target\release\SnowRust.exe
```

Run `build.cmd` instead to test, build and embed the application icon. The resulting EXE runs on its own.

## Source

- `snow.rs` runs the overlay, handles input and resolves collisions.
- `physics.rs` simulates snowfall, rolling, gaze and tree movement.
- `effects.rs` handles displaced snow, landings and ground contact.
- `art.rs` draws the tree, snowballs and faces.
- `ui.rs` draws the settings panel using the embedded `logo.bin`.
- `icon.rs` embeds `logo.ico` into the release executable.

## Tree artwork

[Vecteezy 52934430](https://www.vecteezy.com/png/52934430-decorated-christmas-tree-with-festive-lights-isolated-on) by Vecteezy, embedded as a premultiplied BGRA texture in fir.bgra. The tree artwork is subject to its separate Vecteezy license.
