<p align="center">
  <img src="https://raw.githubusercontent.com/shinich-cloud/SnowRust/v12.0.4/docs/images/snowrust.png" width="100%" alt="SnowRust — Interactive snow for your desktop on Windows 11 x64">
</p>

<p align="center">
  <strong><a href="https://github.com/shinich-cloud/SnowRust/releases/latest/download/SnowRust-Windows-x64.exe">Download for Windows x64 ↓</a></strong>
  &nbsp; · &nbsp; <a href="https://github.com/shinich-cloud/SnowRust/releases/tag/v12.0.4">What’s new in 12.0.4</a>
  &nbsp; · &nbsp; <a href="#controls">Controls</a>
  &nbsp; · &nbsp; <a href="#build-from-source">Build from source</a>
</p>

**SnowRust** adds interactive snowfall to your Windows desktop. Snow collects along the tops of windows, piles up above the taskbar and settles on pine branches. Minimize a window to watch the snow slide off, or shake the tree to scatter it.

## Quick start

1. [Download the standalone EXE](https://github.com/shinich-cloud/SnowRust/releases/latest/download/SnowRust-Windows-x64.exe) and open it on **Windows 11 x64**. No installation is needed.
2. Give the first flakes time to settle on your primary display. Adjust **Snowfall** and **Wind** to taste.
3. Minimize the panel to keep the snow falling. Open the EXE again to bring the panel back.

| Pause or resume | Quit SnowRust |
| :---: | :---: |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>S</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Q</kbd> |

## Build a snowman

<img src="https://raw.githubusercontent.com/shinich-cloud/SnowRust/v12.0.4/docs/images/snowman.gif" width="100%" alt="A pointer lifts a smaller snowball onto a larger one, changes the snowman’s hat and rolls another ball into the base. The pieces settle into a drift.">

1. **Roll.** Sweep along a snowy edge **without clicking**. Once a ball forms, move the pointer away from the edge before rolling a second, smaller ball.
2. **Stack.** Drag the smaller ball just above the larger one and release gently. The face appears and the eyes follow your pointer.
3. **Dress up.** Right-click the head to cycle through outfits. Try a third ball for a taller snowman.
4. **Start again.** Roll a ball into the base from either side. Once the pieces settle, you can roll fresh snowballs from the drift.

## Settings

<img src="https://raw.githubusercontent.com/shinich-cloud/SnowRust/v12.0.4/docs/images/desktop.png" width="100%" alt="SnowRust settings with Snowfall at 40%, Wind at 25% and Tree height turned up to 308 px, alongside two snowmen and a decorated pine">

<sub>Preview rendered with SnowRust 12.0.4. The tree is set to its maximum height here. The illustrated background is for the previews only. SnowRust keeps your wallpaper.</sub>

| Setting | On launch | What it does |
| --- | ---: | --- |
| **Snowfall** | 40% | Sets how many flakes enter the scene. At 0%, flakes already in the air finish falling. |
| **Wind** | 25% | Adjusts how far flakes drift sideways. |
| **Snow on windows** | On | Lets snow collect on window ledges. |
| **Show tree** | On | Shows the decorated pine. Drag it to move it. |
| **Tree height** | 189 px | Resizes the tree from 91 to 308 px. |
| **Keep tree behind windows** | On | Turn this off to bring the tree in front of ordinary windows. |

**Pause** freezes the visible scene. You can still move the panel and adjust the sliders. **Clear snowmen** removes balls, figures and settling mounds while keeping the snow layer. If paused, resume to see the change.

## Controls

| Gesture | Result |
| --- | --- |
| Brush a snowy edge briefly | Scatter loose snow |
| Keep sweeping along the edge | Roll a ball and leave a track |
| Drag the body | Move the whole snowman |
| Drag the head or hold <kbd>Shift</kbd> while dragging a ball | Detach one ball |
| Right-click the head | Change outfits |
| Right-click a loose ball or body segment | Break that ball into snow |
| Throw a ball hard | Shatter it on impact |
| Drop a heavy ball on a snowman or add a fourth ball | Collapse the stack into a mound |
| Drag the tree back and forth | Shake snow from the branches |

## How it runs

SnowRust simulates motion at **120 Hz**. The overlay targets **24 FPS** during quiet snowfall, **60 FPS** during motion and up to **120 FPS** while dragging or rolling. A slider redraws its own row independently of the snow animation.

When a video or game fills the primary display, SnowRust hides the entire overlay and suspends the simulation. The player controls stay clickable. Exit full screen to bring the scene back. If you paused it manually, it stays paused. Windowed games and videos can keep the overlay active.

## Troubleshooting

<details>
<summary><strong>Snow scatters, but a ball never forms.</strong></summary>

Wait for a thicker layer. Keep the pointer close to the edge and sweep farther along it without holding a mouse button. Leave the edge between attempts.

</details>

<details>
<summary><strong>The tree disappeared or the snow stopped.</strong></summary>

Check the pause badge and **Show tree**. If a window covers the tree, turn off **Keep tree behind windows**. If a full-screen app is open, return to the desktop first.

</details>

<details>
<summary><strong>Can I use a second monitor or change resolution?</strong></summary>

SnowRust uses the primary display. To move the scene to another monitor, quit SnowRust, make that monitor primary in Windows and reopen the app. Changing the resolution of the current primary display keeps the scene and settings.

</details>

<details>
<summary><strong>How do I update or remove SnowRust?</strong></summary>

Quit SnowRust before replacing the EXE with the [latest release](https://github.com/shinich-cloud/SnowRust/releases/latest). Each launch starts with the default settings. To remove the app, quit and delete the executable.

</details>

[Report a bug](https://github.com/shinich-cloud/SnowRust/issues/new) with the SnowRust version, Windows build, resolution, display scaling and steps to reproduce it. For games, include the window mode.

## Build from source

Use stable Rust and Cargo on Windows x64. For MSVC, install Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. SnowRust uses the Rust standard library and Windows APIs with no third-party Rust crates.

```powershell
git clone https://github.com/shinich-cloud/SnowRust.git
cd SnowRust
.\build.cmd
.\target\release\SnowRust.exe
```

The build script runs the standard tests, builds the release executable and embeds the app icon. For a release build without the icon step, run `cargo build --release --locked`.

<details>
<summary><strong>Run checks and benchmarks</strong></summary>

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

# Compare full and partial panel redraws at 100%, 125%, 150% and 200%
cargo test --locked render_panel -- --ignored

# Measure drawing and masking without desktop compositing
cargo test --release --locked benchmark -- --ignored --nocapture --test-threads=1

# Run the full suite on an interactive Windows desktop
cargo test --release --locked -- --include-ignored --test-threads=1
```

The full suite creates temporary windows to check focus, hit targets, full-screen detection and snow falling from a minimized window. The benchmarks measure individual operations. They do not measure end-to-end input latency or desktop FPS.

</details>

<details>
<summary><strong>Explore the source</strong></summary>

| File | Responsibility |
| --- | --- |
| [snow.rs](snow.rs) | Win32 overlay, input, window tracking and collisions |
| [physics.rs](physics.rs) | Snowfall, rolling, gaze and tree movement |
| [effects.rs](effects.rs) | Displaced snow, landings and ground contact |
| [art.rs](art.rs) | Tree, snowballs, faces and accessories |
| [ui.rs](ui.rs) | Settings panel, sliders and embedded logo |
| [icon.rs](icon.rs) | Windows executable icon resources |

</details>

## Artwork

The decorated tree uses [Vecteezy artwork 52934430](https://www.vecteezy.com/png/52934430-decorated-christmas-tree-with-festive-lights-isolated-on) by Vecteezy, embedded as a premultiplied BGRA texture in `fir.bgra`. The tree artwork is subject to its separate Vecteezy license.
