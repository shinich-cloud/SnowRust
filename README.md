<div align="center">
  <img src="logo.png" width="88" alt="SnowRust logo">
  <h1>SnowRust</h1>
  <p>Interactive snowfall for your Windows desktop</p>
  <p><strong>Windows 11 x64 &nbsp; &middot; &nbsp; Rust + Win32 &nbsp; &middot; &nbsp; Portable</strong></p>
  <img src="winter.png" width="906" alt="Settings and two sample scenes rendered with SnowRust">
  <p><a href="https://github.com/shinich-cloud/SnowRust/releases/latest/download/SnowRust-Windows-x64.exe"><strong>Download SnowRust 12 for Windows x64</strong></a> &nbsp; &middot; &nbsp; <a href="#controls">Controls</a> &nbsp; &middot; &nbsp; <a href="#build">Build from source</a></p>
</div>

## Version 12

Flakes build up on the branches and fall as the tree sways. Minimizing a window sheds its snow. Drag a ball over another one and release to stack them, even after a fast diagonal move. The tree drops into place, rebounds and settles. Window snow follows rounded corners and sheds small clumps from the ends. Sweep along a ledge to guide one snowball through uneven snow. Brief pauses keep the same ball under control. When you stop, it coasts. A side impact breaks a snowman into chunks that settle into a drift you can roll again.

The simulation runs at 120 Hz. The overlay targets 24 FPS during quiet snowfall, 60 FPS for motion and up to 120 FPS while you drag or roll. A detected full-screen app hides the overlay and suspends the simulation after about a quarter of a second. Restoring the desktop resumes the scene. Windowed games may keep the overlay active.

<img src="impact.png" width="900" alt="A snowman breaking into clumps and settling into a drift after a side impact">

## Make your first snowman

Close earlier versions with Ctrl + Alt + Q. Run **SnowRust-Windows-x64.exe**. Snow starts slowly and settles on the primary display and along window edges. Once a layer forms, sweep the pointer through it to roll a snowball. Move away from the edge to start another ball. Hold it just above the first and release gently. The head settles into place and the face appears.

The snowman follows your pointer and looks straight ahead when you move below its face. Right-click its head to try another outfit, or shake the tree to send snow falling from its branches.

**Pause** with <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>S</kbd>. **Exit** with <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Q</kbd>.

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

The overlay uses the primary display. Snow starts gradually, so allow time for a layer to form. The panel controls snowfall, wind, window accumulation, tree height (91 to 308 px). Drag the tree to reposition it. The tree stays behind ordinary windows by default. Turn this off to see it over a maximized app. Full-screen mode still hides the overlay. Changes to the scene while paused take effect on resume.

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
