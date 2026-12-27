# What goes on GitHub

[Tiếng Việt](github-content.md)

The public source includes the Rust code (including the installer in `installer/`), the Cargo configuration, tests, build scripts, the app icon, READMEs in six languages, `CONTRIBUTING.md`, `SECURITY.md` and the `.github/` directory (issue templates, automatic builds and test runs on GitHub). Keep `Cargo.lock`, `THIRD_PARTY_NOTICES.md` and the library licences tracked by Git.

The following are ignored by `.gitignore` and kept on the local machine:

| Path | Contents |
| --- | --- |
| `assets/themes/` | Theme images, object atlases and theme shaders |
| `tools/pack-theme/`, `scripts/build-sky-assets.py` | Tools for building and packaging themes; the packaging tool is a separate Cargo workspace, so the app builds without it |
| `assets/pictures/` | Images available in the Background tab on first use |
| `docs/assets/`, `docs/superpowers/`, `docs/releases/` | Reference images, prompts, design documents, internal plans and release notes for the project owner to copy when publishing a release |
| `target/`, `dist/`, `*.log`, `*.mp4` | Build cache, builds, release packages, logs and private videos; the installer is published separately via GitHub Releases |
| `.superpowers/`, `.gitnexus/`, `.codebase-memory/`, `.agents/`, `.codex/` | Local tool data and agent configuration |
| `.env`, `.env.*`, `private/`, `*.pfx`, `*.p12`, `*.pem`, `*.key` | Private environment variables, keys and certificates, where `private/theme.key` is the theme package encryption key; `.env.example` may be tracked |

The existing `licenses/` rule prevents untracked files from being added in that directory. Library licences already tracked by Git remain in the repo and are needed for packaging.

A clone of the public source builds and tests the app. `scripts/package.ps1` only runs on a machine with `tools/pack-theme`, `assets/themes/` and `assets/pictures/`. Users receive compressed, AES-256-GCM-encrypted `.pdtheme` packages with a `.png` preview via the installer. The key is taken from `private/theme.key` at build time and is present in `puwdesk.exe`, so anyone dissecting the app can still trace it; a build from the public source does not have this key and cannot open released packages. The README only uses five screenshots in `docs/images/`: one thumbnail per theme, plus the settings window in two languages. The collision masks in `src/themes/floating_garden/*.bin` are data derived from images (the 16x16 silhouette of a falling object, the 256x144 silhouette of a tree). `src/themes/fishing_island/hit-masks.bin` and `sprites.txt` are likewise the silhouette and position of each image in the atlas. These files are put in the repo so the app builds without the images.

The Git history of `main` has been filtered: no commit contains theme images and shaders, `docs/assets/`, `docs/releases/` or `docs/superpowers/`. The repo uses only one `main` branch.
