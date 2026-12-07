<p align="center">
  <img src="assets/icon.png" width="112" alt="puwdesk icon">
</p>

<h1 align="center">puwdesk</h1>

<p align="center">
  A Windows live wallpaper written in Rust, using Direct3D 11 and DirectComposition.<br>
  First release: <b>v1.0.1</b>.
</p>

<p align="center"><a href="README.md">Tiếng Việt</a> · <b>English</b></p>

## Use

Run `puwdesk-setup-v<version>-x64.exe` to install. The installer lets you pick a folder, add Start Menu and Desktop shortcuts, optionally start with Windows, and registers an uninstall entry in Settings → Apps. Installing into Program Files asks for UAC; other folders do not. Uninstalling keeps your settings in `%LOCALAPPDATA%\PuwDesk`. If you would rather not install, the portable `puwdesk-v<version>-x64.exe` runs as is.

Once `puwdesk.exe` is running, right-click its system tray icon to open settings or quit. Settings support English and Vietnamese. Start with Windows is optional and off by default.

In settings, choose the Floating Garden theme or a local `.mp4` wallpaper. Videos loop without sound and crop from the center to fill the screen without stretching. The app saves the path rather than copying the video, so keep the file in place. MP4/H.264 is recommended. Windows must support the codec; Windows N requires the Media Feature Pack.

Canceling video selection keeps the current wallpaper. The picker runs on its own thread without disabling the settings window.

Animation pauses when a maximized or fullscreen window covers a monitor, when the session locks, or when the display turns off. Regular windows and context menus let the scene keep running.

While running, animation is capped at 60 FPS.
Frame deadlines retain their cadence after small timer delays. The app uses a Windows high-resolution timer without changing the system-wide timer resolution.
Video keeps its original frame cadence within this cap, without interpolation to 60 FPS.

## Floating Garden theme

The floating garden follows the Windows clock for day and night. Clouds drift past moving foliage and a small waterfall. Birds, butterflies and bees appear at random. At night, groups of fireflies fade when the pointer approaches.

Click birds to send them away, or poke a bee repeatedly to summon a swarm. Shaking the tree has a chance to drop one of 100 items, including humorous adult novelty items. Drag or throw an item, or leave it to disappear. The tree stays locked until the item is gone.

The tree compresses and springs back when shaken, shedding a few gently falling leaves. Flower and foliage bases, plus both ends of the waterfall, fade into the scene.

The island bobs slowly, and the tree, flowers, fireflies and dropped items move with it. Clouds cut from the painting drift in a far and a near layer, past two small distant islands. Night brings twinkling stars, the Milky Way, an occasional meteor and, more rarely, a comet. The pond reflects the moon and ripples.

The painting always fits the screen height and sits on the bottom edge, so the island stays whole at 1080p, 2K, 4K and on ultrawide monitors. Wider screens get extra clouds, and the sky widens without stretching them. With Windows reduced motion on, clouds and the island hold still and meteors are skipped.

## Build

Building requires Windows x64, Rust MSVC and the C++ build tools with Windows SDK. Theme files are private; restore `assets/themes/` before building from source.

```powershell
cargo test --locked
cargo run --locked -- --preview --seconds 15
cargo build --release --locked
```

The executable is at `target/x86_64-pc-windows-msvc/release/puwdesk.exe`. Builds use the static CRT so users do not need to install the Visual C++ Redistributable. A runtime check on a clean Windows installation is still pending.

Run `scripts/package.ps1` to produce both the portable executable and the installer in `dist/`.

See the [GitHub content policy](docs/github-content.md) and [dependency licenses](THIRD_PARTY_NOTICES.md).
