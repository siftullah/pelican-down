# Instructions for agents

## Always commit and push after a task

When a task is finished, always commit the work and push it to `origin` on the current branch.

1. Run `cargo build` and `cargo test`; fix failures first. If something can't be fixed, say so and don't push broken code.
2. Check `git status` and stage only the files that belong to the task, by name.
3. Never commit passwords, tokens, or Craft Anything's own records and pictures (they are listed in `.gitignore`).
4. Commit with a short message that says what changed, then `git push`.
5. Never force-push, rewrite published history or skip hooks. If a push is refused, report why instead.
6. The app runs on Windows, macOS and Linux. Anything system-specific lives in `src/platform.rs` (and the video helper's downloads in `src/helper.rs`); give every new feature a version for all three, and check that the Windows and Linux builds still compile.
7. A release: raise `version` in `Cargo.toml`, push, then push a tag `v<version>`; the Release workflow builds every package and publishes them. See README.md.
8. If `git` isn't on PATH on Windows, use the copy that comes with GitHub Desktop:
   `%LOCALAPPDATA%\GitHubDesktop\app-*\resources\app\git\cmd\git.exe`.

## Reference projects

The Pelican Suite's look, website and launcher plans draw on two outside projects, Craft Anything
and ArtCraft Launcher. No local copies are kept; the Craft Anything design notes are in this
repository (see "App look" below).

The website in `website/` follows the ArtCraft apps pages (https://getartcraft.com/apps):
near-black `#121316` or warm paper `#f2f1ee`, square edges, Archivo for headlines with one word
in italic Instrument Serif, Inter for text, Geist Mono for numbered labels ("02 / What it does"),
white or black square buttons with uppercase mono labels, a numbered lineup of the suite in each
app's colour, saturated rounded app tiles. Motion: `.reveal` elements rise into view on scroll
(site.js adds `.motion` only when the visitor allows motion), a slow marquee, the parts animation
starts when seen; all of it stops under `prefers-reduced-motion`.

## App look

The app follows the Craft Anything design reference, kept in this repository at
[`docs/craft-anything-design.md`](docs/craft-anything-design.md) (fonts, type scale, spacing, both
themes' colours, UX patterns); read it before changing the look of the app or the website:
Figtree Regular/Medium/Semibold (static instances of the variable font, in `assets/fonts/`, made with
`fonttools varLib.instancer`) and JetBrains Mono; Studio Light and Studio colours in `src/look.rs`
(`accent` is the blue as ink, `brand` the blue that fills a main button); text sizes 12/13/14/16 (13 by default; every other size is a step from it, `look::size`);
corners 6 for controls and 8 for cards, dialogs and menus.

## Pelican Suite identity

- The product family is **Pelican Suite**: **Pelican Launcher**, **Pelican Down**, **Pelican Stats**, and **Pelican Field**.
- Use **Pelican Down** in user-facing text and `pelican-down` for package, binary, bundle, protocol, and file identifiers.
- Final 1024×1024 PNG icons and the naming summary are in `packaging/icon/pelican-suite/`.
- The app's own icons (`browser-addon/icon*.png`, which the window, tray, `.ico`, `.icns` and Linux icon all use) are made from `pelican-suite/pelican-down.png` by `python packaging/icon/make-icons.py`.
- Use the existing engraved ivory-and-black pelican, saturated rounded-square tiles, and assigned colors: indigo for Launcher, blue for Down, green for Stats, and cyan for Field.
- Reuse these assets for product and packaging work. Do not regenerate or overwrite them unless the user explicitly asks.
- **Pelican Nest** and **Pelican Data** were working names; do not reintroduce them.
