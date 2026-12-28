<div align="center">
  <img src="snowrust-cover-12-0-2.png" width="100%" alt="SnowRust for Windows 11 x64 — interactive snow for your desktop">
  <p><strong><a href="https://github.com/shinich-cloud/SnowRust/releases/latest/download/SnowRust-Windows-x64.exe">Download for Windows x64 ↓</a></strong> &nbsp; &middot; &nbsp; <a href="https://github.com/shinich-cloud/SnowRust/releases/tag/v12.0.3">Release notes</a> &nbsp; &middot; &nbsp; <a href="#controls">Controls</a> &nbsp; &middot; &nbsp; <a href="#build">Build from source</a></p>
</div>

## SnowRust 12.0.3

Snow gathers on window ledges and pine branches as you work. Minimize a window to watch its snow slide off, shake the tree to scatter flakes, or roll a snowball with your pointer.

<img src="snowrust-panel-12-0-1.png" width="100%" alt="SnowRust 12.0.2 settings alongside two snowmen and a decorated tree with snow on its branches">

<sub>Rendered with SnowRust 12.0.2. The mountain wallpaper is for this preview only.</sub>

## Quick start

1. [Download SnowRust-Windows-x64.exe](https://github.com/shinich-cloud/SnowRust/releases/latest/download/SnowRust-Windows-x64.exe) for **Windows 11 x64**. No installer is required.
2. Open the EXE. Snow starts slowly on the primary display. Minimize the panel to keep the scene running.
3. Press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>S</kbd> to freeze or resume the scene. Press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Q</kbd> to quit.

**Updating?** Quit SnowRust before replacing the EXE. Launching it while it is running brings the existing panel forward.

## Make your first snowman

<img src="snowrust-motion-hd.gif" width="100%" alt="A second snowball settles onto the first, a face appears, and a side impact turns the snowman back into a drift">

1. **Roll.** Let snow gather, then sweep along a snowy edge without clicking. Move away from the edge before starting another ball.
2. **Stack.** Drag the smaller ball just above the larger one and release. The head settles and the eyes follow your pointer. Right-click the head to change outfits.
3. **Rebuild.** Roll a ball into the base from the side. Once the pieces settle, roll a fresh ball from the drift.

## Settings

The badge beside **SnowRust** shows whether the scene is running or paused. Each launch starts with these defaults.

| Setting | Default | What it changes |
| --- | ---: | --- |
| Snowfall | 40% | Controls the number of flakes in the air. |
| Wind | 25% | Changes how far flakes drift sideways. |
| Snow on windows | On | Lets snow settle along window tops. |
| Show tree | On | Shows the decorated tree. Drag it to move it. |
| Tree height | 189 px | Resizes the tree from 91 to 308 px. |
| Keep tree behind windows | On | Turn this off to see the tree over ordinary windows. |

**Clear snowmen** removes balls, snowmen and settling mounds while keeping the snow layer. If paused, resume to see the change.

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
| Right-click a loose ball or a body segment | Break that ball into snow |
| Throw a ball hard | Shatter it on impact |
| Ctrl + Alt + S | Freeze the visible scene or resume |
| Ctrl + Alt + Q | Quit |

## Performance

Dragging a slider updates its row independently of the snowfall frame rate, even while the scene is paused. Moving a slider alone no longer increases the overlay frame rate. SnowRust keeps the current scene and settings when the primary display changes resolution.

The simulation runs at 120 Hz. The overlay targets 24 FPS during quiet snowfall, 60 FPS for motion and up to 120 FPS while you drag or roll. A detected full-screen app hides the overlay and suspends the simulation after about a quarter of a second. Restoring the desktop resumes the scene. Windowed games may keep the overlay active.

## Troubleshooting

| Symptom | What to try |
| --- | --- |
| Snow scatters but no ball forms | Wait for a layer to build up, then sweep farther along the same edge without clicking. |
| The tree disappeared | Check **Show tree** and turn off **Keep tree behind windows** if a window covers it. |
| Snow stopped during a game | Return to the desktop and check the pause badge. Full-screen detection temporarily hides the overlay. |
| The panel is minimized | Launch the EXE again to bring it forward. |
| No snow on the second monitor | SnowRust uses the primary display only. Quit, change the primary display in Windows and reopen SnowRust. |

[Report a bug](https://github.com/shinich-cloud/SnowRust/issues/new) with your SnowRust version, Windows build, screen resolution, display scaling and steps to reproduce it. For games, include the window mode.

## Build

Use stable Rust with Cargo on Windows x64. For the MSVC toolchain, install Visual Studio Build Tools with Desktop development with C++ and a Windows SDK. No third-party Rust crates are required.

```powershell
cargo test --locked
# Check label stability at 100%, 125%, 150% and 200% scale
cargo test --locked render_panel -- --ignored
# Measure panel drawing time without desktop compositing
cargo test --release --locked slider_benchmark -- --ignored --nocapture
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

[Vecteezy 52934430](https://www.vecteezy.com/png/52934430-decorated-christmas-tree-with-festive-lights-isolated-on) by Vecteezy, embedded as a premultiplied BGRA texture in `fir.bgra`. The tree artwork is subject to its separate Vecteezy license.
