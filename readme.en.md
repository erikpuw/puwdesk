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

Download the installer, `puwdesk-setup-v<version>-x64.exe`, from [Releases](../../releases/latest). It lets you pick a folder, add Start Menu and Desktop shortcuts, optionally start with Windows, and registers an uninstall entry in Settings → Apps. Installing into Program Files asks for UAC; other folders do not. Uninstalling keeps your settings in `%LOCALAPPDATA%\PuwDesk`.

Requires Windows 10/11 x64 and a graphics driver with Direct3D 11 support. The Visual C++ Redistributable is not needed.

The installer is not code signed, so Windows SmartScreen may warn when you open it. Only download it from this repository's Releases page.

## Use

Right-click the system tray icon to open settings or quit. Settings are available in English and Vietnamese. Start with Windows is optional and off by default.

The settings window is dark and has four sections: Video, Pictures, Theme and General. General holds the language, Start with Windows and the quit button.

In Video, click "Add video..." to put an `.mp4` or `.mkv` file on the list. Each video has a preview picture; click it to switch the wallpaper right away. "Remove from list" only takes the selected video out of puwdesk and leaves the file alone. On the keyboard, Space picks a video, Delete removes it and Esc closes the window. To go back to Floating Garden, click its picture in Theme.

"Add folder..." lists every usable file in a folder at once. It does not search subfolders or change the current wallpaper. A file with exactly the same content as one on the list is skipped, even under another name. Files you put in the folder later are not listed until you add the folder again.

Videos loop without sound and crop from the center to fill the screen without stretching. The app saves the path instead of copying the video, so keep the file where it is. MP4 or MKV with H.264 is recommended. Windows must support the codec; Windows N requires the Media Feature Pack. Canceling the video picker keeps the current wallpaper. The picker runs on its own thread, so the settings window stays responsive.

Pictures works the same way as Video and takes `.jpg`, `.jpeg` and `.png` files. Pictures are turned the way the camera recorded. puwdesk draws a picture once and then rests, so it uses almost no CPU or GPU.

The "Display" box in Pictures applies to every picture:

- Fill (default) covers the screen, keeps the proportions and crops the rest.
- Fit shows the whole picture with black bars in the empty space.
- Stretch covers the screen and may distort the picture.
- Center keeps the original size in the middle. Small pictures get black borders and large ones lose their edges.

Animation pauses when a maximized or fullscreen window covers a monitor, when the session locks, or when the display turns off. Regular windows and context menus leave the scene running.

Animation is capped at 60 FPS. Frame timing keeps its cadence after small timer delays; the app uses a Windows high-resolution timer and does not change the system-wide timer resolution. Video keeps the file's own frame rate within this cap, without interpolating up to 60 FPS.

## Floating Garden theme

The floating garden follows the Windows clock for day and night. Clouds drift past swaying foliage and a small waterfall. Birds, butterflies and bees appear at random. A bird lands on the grass, hops about and pecks for worms before it flies off. At night, groups of fireflies fade when the pointer comes near.

Click a bird to send it away, or poke a bee repeatedly to summon a swarm. Shaking the tree has a chance to drop one of 100 items, some of them adult joke items. You can drag or throw an item, or leave it to disappear on its own. The tree can't be shaken again until the item is gone.

When shaken, the tree springs back and sheds a few leaves. The bases of flowers and foliage, and both ends of the waterfall, are softened to blend into the scene.

The island bobs slowly, and the tree, flowers, fireflies and dropped items move with it. Clouds cut from the painting drift in a far and a near layer, past two small distant islands. Night brings twinkling stars, the Milky Way, an occasional meteor and, more rarely, a comet. The pond reflects the moon and ripples.

The weather changes on a cycle that runs on your computer; nothing is fetched online. Clear, windy, rainy and stormy spells each last 8 to 20 minutes and blend into the next over about a minute. Wind bends the tree and plants, blows leaves away and speeds up the clouds. Rain greys the sky, streaks down and rings the pond, and the birds, butterflies, bees and fireflies take shelter. Storms add distant lightning; the sky brightens only gently, and strikes are at least 25 seconds apart.

The painting always fits the screen height and sits on the bottom edge, so the island stays whole at 1080p, 2K, 4K and on ultrawide monitors. Wider screens get extra clouds, and the sky widens without stretching them. With Reduce motion turned on in the app's settings, clouds and the island hold still, meteors are skipped, and rain and lightning are left out; rain only darkens the sky.

## Build

Requires Windows x64, Rust MSVC and the Microsoft C++ Build Tools with the Windows SDK.

The app does not embed artwork. Each theme is a `.pdtheme` pack (BC7 textures with mipmaps and compiled shaders) that the app reads from the `themes` folder next to `puwdesk.exe`. A `.png` with the same name sits beside each pack as its preview in settings. If the pack is missing, the app says so, and video and picture wallpapers keep working.

A fresh clone builds and tests the app as is. Only the theme packs need the original art and shaders in `assets/themes/`, which are not in this repository. `pack-theme` writes the pack into `themes` beside the build output, so `cargo run` finds it:

```powershell
cargo test --locked
cargo test --locked -p puwdesk_setup
cargo run --release --locked -p puwdesk_pack
cargo run --release --locked -- --preview --seconds 15
```

The executable is at `target/x86_64-pc-windows-msvc/release/puwdesk.exe`. Builds link the CRT statically. Running on a freshly installed Windows machine has not been tested yet.

`scripts/package.ps1` packs the themes, runs the tests, builds the release, checks which DLLs the executables load, and puts the installer in `dist/`. The installer source is in `installer/`; the theme packer is in `tools/pack-theme/`.

See also the [GitHub content policy](docs/github-content.md) (Vietnamese).

## License

The source code is licensed under [MIT](LICENSE). Licenses for bundled dependencies are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and the `licenses/` folder.
