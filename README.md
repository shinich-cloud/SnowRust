<div align="center">
  <img src="logo.png" width="88" alt="SnowRust logo">
  <h1>SnowRust</h1>
  <p>Interactive snowfall for your Windows desktop</p>
  <p><strong>Windows 11 x64 &nbsp; &middot; &nbsp; Rust + Win32 &nbsp; &middot; &nbsp; Portable</strong></p>
  <img src="winter.png" width="460" alt="Snowmen wearing different scarves between two decorated fir trees, before and after snowfall">
  <p><a href="https://github.com/shinich-cloud/SnowRust/releases/latest/download/SnowRust-Windows-x64.exe"><strong>Download SnowRust for Windows &darr;</strong></a> &nbsp; &middot; &nbsp; <a href="#controls">Controls</a> &nbsp; &middot; &nbsp; <a href="#build">Build from source</a></p>
</div>

## Version 10
Snowflakes drift with local air currents. The renderer targets 30 FPS during quiet snowfall and about 60 FPS during interaction. Physics runs at 120 Hz.

## Make your first snowman

Run **SnowRust-Windows-x64.exe**. Snow starts slowly and settles on the primary display and along window edges. Once a layer forms, sweep the pointer through it to roll a snowball. Roll a second one and drop it gently onto the first.

The snowman follows your pointer and looks straight ahead when you move below its face. Right-click its head to try another outfit, or shake the tree to send snow falling from its branches.

**Pause** with <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>S</kbd>. **Exit** with <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Q</kbd>.

## Controls

| Action | Effect |
| --- | --- |
| Sweep the pointer along accumulated snow | Roll a snowball and leave a track |
| Drag and gently drop one ball onto another | Build a snowman with two or three balls |
| Add a fourth ball | Collapse the stack into a mound |
| Drag a snowman or the tree | Pick it up and move it |
| Shift + drag | Detach one ball |
| Right-click the head | Cycle outfits |
| Throw a ball hard | Shatter it on impact |
| Ctrl + Alt + S | Pause or resume |
| Ctrl + Alt + Q | Quit |

The overlay uses the primary display. Snow starts gradually, so allow time for a layer to form. The settings panel controls snowfall, wind, window accumulation and the tree.

## Build

Use stable Rust with Cargo on Windows x64. For the MSVC toolchain, install Visual Studio Build Tools with Desktop development with C++ and a Windows SDK. No third-party Rust crates are required.

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\SnowRust.exe
```

Run `build.cmd` instead to test, build and embed the application icon. The resulting EXE runs on its own.

## Source

- `snow.rs` runs the overlay, handles input and resolves collisions.
- `physics.rs` simulates snowfall, rolling, gaze and tree movement.
- `art.rs` draws the tree, snowballs and faces.
- `ui.rs` draws the settings panel using the embedded `logo.bin`.
- `icon.rs` embeds `logo.ico` into the release executable.






