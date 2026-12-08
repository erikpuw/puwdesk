<p align="center">
  <img src="assets/icon.png" width="112" alt="puwdesk icon">
</p>

<h1 align="center">puwdesk</h1>

<p align="center">
  A Windows live wallpaper written in Rust, using Direct3D 11 and DirectComposition.<br>
  First release: <b>v1.0.1</b>.
</p>

<p align="center"><a href="README.md">Tiếng Việt</a> · <b>English</b></p>

## Install

Download from [Releases](../../releases/latest). There are two files:

- `puwdesk-setup-v<version>-x64.exe` is the installer. It lets you pick a folder, add Start Menu and Desktop shortcuts, optionally start with Windows, and registers an uninstall entry in Settings → Apps. Installing into Program Files asks for UAC; other folders do not. Uninstalling keeps your settings in `%LOCALAPPDATA%\PuwDesk`.
- `puwdesk-v<version>-x64.exe` is the portable build. It runs without installing.

Requires Windows 10/11 x64 and a graphics driver with Direct3D 11 support. The Visual C++ Redistributable is not needed.

The files are not code signed, so Windows SmartScreen may warn when you open them. Only download them from this repository's Releases page.

## Use

Right-click the system tray icon to open settings or quit. Settings are available in English and Vietnamese. Start with Windows is optional and off by default.

In settings, choose the Floating Garden theme or a local `.mp4` wallpaper. Videos loop without sound and crop from the center to fill the screen without stretching. The app saves the path instead of copying the video, so keep the file where it is. MP4/H.264 is recommended. Windows must support the codec; Windows N requires the Media Feature Pack. Canceling the video picker keeps the current wallpaper. The picker runs on its own thread, so the settings window stays responsive.

Animation pauses when a maximized or fullscreen window covers a monitor, when the session locks, or when the display turns off. Regular windows and context menus leave the scene running.

Animation is capped at 60 FPS. Frame timing keeps its cadence after small timer delays; the app uses a Windows high-resolution timer and does not change the system-wide timer resolution. Video keeps the file's own frame rate within this cap, without interpolating up to 60 FPS.

## Floating Garden theme

The floating garden follows the Windows clock for day and night. Clouds drift past swaying foliage and a small waterfall. Birds, butterflies and bees appear at random. At night, groups of fireflies fade when the pointer comes near.

Click a bird to send it away, or poke a bee repeatedly to summon a swarm. Shaking the tree has a chance to drop one of 100 items, some of them adult joke items. You can drag or throw an item, or leave it to disappear on its own. The tree can't be shaken again until the item is gone.

When shaken, the tree springs back and sheds a few leaves. The bases of flowers and foliage, and both ends of the waterfall, are softened to blend into the scene.

The island bobs slowly, and the tree, flowers, fireflies and dropped items move with it. Clouds cut from the painting drift in a far and a near layer, past two small distant islands. Night brings twinkling stars, the Milky Way, an occasional meteor and, more rarely, a comet. The pond reflects the moon and ripples.

The painting always fits the screen height and sits on the bottom edge, so the island stays whole at 1080p, 2K, 4K and on ultrawide monitors. Wider screens get extra clouds, and the sky widens without stretching them. With Reduce motion turned on in the app's settings, clouds and the island hold still and meteors are skipped.

## Build

Requires Windows x64, Rust MSVC and the Microsoft C++ Build Tools with the Windows SDK.

Theme images and shaders in `assets/themes/` are not in this repository, so a fresh clone does not build on its own. Copy that folder in before building. Release users don't need it because the assets are embedded in the `.exe`.

```powershell
cargo test --locked
cargo test --locked -p puwdesk_setup
cargo run --locked -- --preview --seconds 15
cargo build --release --locked
```

The executable is at `target/x86_64-pc-windows-msvc/release/puwdesk.exe`. Builds link the CRT statically. Running on a freshly installed Windows machine has not been tested yet.

`scripts/package.ps1` runs the tests, builds the release, checks which DLLs the executables load, and puts the portable build and the installer in `dist/`. The installer source is in `installer/`.

See also the [GitHub content policy](docs/github-content.md) (Vietnamese).

## License

The source code is licensed under [MIT](LICENSE). Licenses for bundled dependencies are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and the `licenses/` folder.
