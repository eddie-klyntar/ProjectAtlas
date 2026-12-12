# ProjectAtlas 0.2.1-beta.1

**A local-first development ecosystem observatory built with Rust and egui.**

ProjectAtlas scans folders you explicitly select and inventories discovered projects, languages, frameworks, source files, code-line totals, and Git repositories. It is read-only: it never modifies, moves, or deletes the files it scans.

## ProjectAtlas 0.2.0 — Visual overhaul roadmap

**Status: staged beta programme.** The 25-theme foundation and initial Getting Started page shipped in `0.2.0-beta.1`; the 25-style system and immersive welcome upgrade ship in `0.2.1-beta.1`. Typography, iconography and the final structural redesign remain future milestones. The redesign is intentionally staged: the first four phases establish the visual system while preserving the existing application structure; the fifth phase applies that system to a redesigned dashboard, navigation model and application layout.

The objective is not to ship a collection of recoloured copies. Every theme must have a recognisable visual identity, every style must have a genuinely different component treatment, and the two systems must work independently.

### Welcome experience and guided introduction

Delivered in `0.2.0-beta.1`, the first-run welcome page introduces ProjectAtlas as a native, local-first development observatory. It is an application page rather than a disposable message box, and it remains available through **Getting Started** in the sidebar.

The guide explains the application's purpose and guides new users through the main capabilities:

- Selecting scan roots and understanding scan scope.
- Discovering projects, workspaces and nested project relationships.
- Reading language statistics, dominant-language information and source-file metrics.
- Exploring frameworks, technologies and declared dependencies.
- Using the project catalogue, project profiles, repositories and available exports.
- Understanding scan progress, cancellation, diagnostics and local snapshot behaviour.

The first version uses the active theme, presents scan-scope and read-only guidance, summarises saved roots and snapshots when present, and offers direct actions to configure folders or open the workspace. In 0.2.1-beta.1, Getting Started becomes an immersive native experience with an animated technical hero, a five-step interactive product tour, live theme/style selection and direct links into the workspace. Its completion state remains stored in the existing local configuration and the guide can be reopened at any time.

### The difference between Themes and Styles

Themes and Styles are separate settings and separate design-system layers. They must never be bundled into one preset or treated as synonyms.

**Themes define visual appearance.** They control the colour system and visual treatment: application and surface backgrounds, foregrounds, muted text, accent colours, semantic colours, borders, selection and focus states, and contrast relationships. A theme establishes the atmosphere and visual identity.

**Styles define component construction.** They control the shape and structural treatment of reusable UI elements: corner geometry, border weight, component proportions, padding, spacing, button and input construction, card and panel framing, separators, and other repeatable component rules. A style establishes how the interface is physically composed.

A selected theme must be usable with any selected style. Changing the theme must not silently change component geometry; changing the style must not replace the active palette. The catalogue should avoid near-duplicates that amount to a small accent-colour or corner-radius adjustment.

### Design catalogue: 50 independent presets

The visual system now contains **25 Themes and 25 Styles**: 50 independently selectable design presets. Themes define the colour atmosphere; Styles define the construction of components. They are deliberately different directions, not near-duplicates created by changing one accent or corner radius.

#### Themes — 25 visual identities

| Theme | Visual direction |
|---|---|
| **Carbon Night** | Deep graphite surfaces, quiet off-white text and a restrained electric-teal accent. A neutral, focused dark workspace with clear luminance hierarchy. |
| **Arctic Light** | Cool near-white surfaces, crisp navy text and glacial-blue accents. A bright, clean identity with cool contrast rather than warm paper tones. |
| **Terminal Phosphor** | Near-black foundations, phosphor-green emphasis and carefully limited amber status colours. A terminal-inspired palette with unmistakable luminous signals. |
| **Ember Forge** | Warm charcoal, copper and molten-orange accents with warm neutral text. An industrial, heat-and-metal visual atmosphere. |
| **Deep Current** | Midnight-blue surfaces, oceanic cyan and cool steel-blue secondary tones. A deep blue identity distinct from neutral graphite and green terminal palettes. |
| **Paper Ledger** | Warm ivory and parchment surfaces, ink-like text, and muted archival red and blue accents. A calm, document-oriented light identity. |
| **Mineral Slate** | Stone and blue-grey surfaces with understated mineral-green accents. A low-saturation, natural neutral palette distinct from both Arctic and Paper. |
| **Violet Circuit** | Deep plum and indigo foundations with electric-violet and lilac signals. A high-contrast, deliberately chromatic digital identity. |
| **Solar Brass** | Light sand and pale-gold surfaces, dark bronze text and brass/amber accents. A warm luminous identity, not simply another white theme. |
| **Signal Red** | Strong neutral black-and-white foundations with confident signal-red emphasis and restrained warning/status colours. A direct, high-contrast identity built around one unmistakable signal colour. |
| **Midnight Orchid** | Dark plum, muted violet, lavender and soft silver. A sophisticated purple palette with a quieter character than Violet Circuit. |
| **Verdant Grove** | Forest green, moss, muted sage and warm cream. An earthy green identity with a calm, organic atmosphere. |
| **Ocean Mist** | Pale blue-grey, deep teal and soft aqua. A light, airy counterpoint to the deeper Deep Current palette. |
| **Desert Dusk** | Sandstone, burnt terracotta, dark umber and dusty rose. A warm, grounded palette distinct from Ember Forge. |
| **Sakura Paper** | Blush-white surfaces, muted cherry blossom, dark plum and charcoal. A restrained pink-forward light identity. |
| **Cobalt Lab** | Technical navy, vivid cobalt, ice blue and clean white. A precise, high-energy laboratory palette. |
| **Copper Patina** | Oxidised teal, dark bronze, copper and muted turquoise. An industrial palette with a distinctive aged-metal character. |
| **Monochrome Studio** | Black, white and carefully balanced greys with minimal colour noise. A neutral workspace for users who prefer restraint. |
| **Retro Amber** | Brown-black foundations, amber signals, warm cream and muted gold. An old-school terminal direction without phosphor green. |
| **Moss & Stone** | Warm stone, olive, muted moss and parchment. An understated natural neutral palette, separate from forest green. |
| **Royal Indigo** | Rich indigo, cool lilac, pale silver and deep blue. An elegant, regal palette rather than a cyberpunk treatment. |
| **Crimson Archive** | Warm ivory, ink, burgundy and archival crimson. A document-inspired light palette with a dramatic red accent. |
| **Solar Flare** | Dark slate, bright solar yellow, orange and warm white. A high-energy palette that does not rely on red. |
| **High Contrast Dark** | Near-black surfaces, extremely legible white text, bright yellow focus accents and clear status colours. |
| **High Contrast Light** | White surfaces, near-black text, strong navy accents and clearly separated interface states. |

Each theme must define a complete, accessible palette, including readable text, disabled states, selections, focus indicators, borders and semantic status colours. The visual identity must remain consistent across every page and control.

#### Styles — 25 component systems

| Style | Structural direction |
|---|---|
| **Neo-Brutalist** | Square block geometry, oversized borders and assertive, clearly separated control surfaces. |
| **Swiss Grid** | Strict alignment, disciplined modular spacing, fine rules and measured component proportions. |
| **Editorial** | Generous margins, deliberate content groupings and pronounced separation between headline and supporting information. |
| **Industrial Panel** | Reinforced frames, utility rails, robust section housings and functional control groupings. |
| **Soft Modular** | Rounded component families, comfortable touch targets and spacious but fully opaque surface groups. |
| **Sharp Utility** | Unrounded utility geometry, restrained outlines and tightly controlled component footprints. |
| **Compact Command** | Dense command-oriented layouts, short controls and compressed vertical rhythm for frequent operation. |
| **Technical Blueprint** | Precisely outlined modules, grid references, annotation-like labels and technical subdivisions. |
| **Instrument Deck** | Segmented control bays, inset readouts, meter housings and dedicated status strips. |
| **Classic Desktop** | Familiar desktop-software conventions, framed panes, conventional controls and practical proportions. |
| **Terminal Matrix** | Rectangular status bands, compact command rows and strongly separated text-led control regions. |
| **Modular Cards** | Consistent self-contained cards, clear nesting and repeatable padding across related information groups. |
| **Data Table** | Row-first information structure, hairline separators, minimal card framing and compact record controls. |
| **Control Room** | Command-centre groupings, high-visibility action clusters and separated status and readout bays. |
| **Outline Minimal** | Unfilled panel surfaces, fine boundary lines and clearly separated controls with almost no ornament. |
| **Tactile Buttons** | Large deliberate hit areas, bevel-like control edges and obvious pressed, active and inactive states. |
| **Ledger Form** | Document-like form rows, underlined input emphasis and orderly field-to-value alignment. |
| **Bento Blocks** | A bold block-based composition with varied module scale and clearly differentiated content zones. |
| **Heavy Frame** | Thick outer boundaries, recessed inner regions and unmistakable separation of interface sections. |
| **Toolbar Cluster** | Compact grouped actions, segmented tool strips and consistent spacing between operational controls. |
| **Grid Notebook** | Notebook-like modules, aligned reading rows and fine grid-inspired separators for structured detail. |
| **Retro Workbench** | Chunky squared housings, prominent control edges and deliberate old-school desktop proportions. |
| **Quiet Minimal** | Large breathing spaces, almost invisible framing and hierarchy carried mainly by alignment. |
| **High-Density Ops** | Maximum useful information per screen, compressed rows and slim, high-frequency operational controls. |
| **Command Rail** | Narrow action rails, vertical section markers and compact segmented navigation and operation groups. |

Styles must define coherent rules for buttons, inputs, cards, panels, tabs, tables, menus, tooltips, badges, dialogs, navigation items and data containers. Each style should be recognisable from its component construction even before a theme's colours are considered.

### The five beta phases

The work will progress through these five phases in order. Each phase establishes and validates one layer before the next begins.

#### Phase 1 — Theme system

Introduce the 25 independent themes and the theme-selection experience in Settings. Establish complete semantic colour tokens for backgrounds, surfaces, text, accents, borders, selection, focus, and status states.

At this stage, the existing sidebar, navigation, page composition, dashboard structure and statistics arrangement remain in place. The `0.2.0-beta.1` Themes milestone delivers the 25-palette catalogue, live theme previews and persistent selection. The purpose is to transform the visual atmosphere without redesigning the application's information architecture.

#### Phase 2 — Style system

Introduce the 25 independent component styles and a separate Style section in Settings. The 0.2.1-beta.1 Styles milestone delivers all 25 structural presets, independent persistence and reusable component rules for geometry, dimensions, spacing, borders, control construction and surface framing.

The selected style must combine with every theme. The existing macro-layout and page hierarchy remain intact; this phase changes how existing components are constructed, not where the application's major sections live.

#### Phase 3 — Typography system

Give typography its own deliberate design pass. Establish a considered type scale and consistent roles for page titles, section headings, body text, supporting descriptions, labels, metadata, code-related text and numerical statistics.

Refine font choices, weights, line heights, letter spacing, alignment and numeric presentation. Typography must improve readability and hierarchy without prematurely rearranging the dashboard or changing the sidebar structure.

#### Phase 4 — Iconography and application identity

Replace and unify the icon system across the application. This includes navigation symbols, toolbar actions, controls, status indicators, empty states and other in-app iconography—not just the main executable icon.

Redesign the ProjectAtlas application icon and logo treatment as part of the same identity pass. Icons must use consistent sizing, visual weight, alignment and meaning across all themes and styles.

The existing navigation structure remains in place during this phase; its final structural replacement is reserved for Phase 5.

#### Phase 5 — Complete interface and information-architecture overhaul

This is the major structural transformation. Once themes, styles, typography and iconography are established, redesign the application around the new visual system.

The phase includes:

- Replacing the existing sidebar and redesigning the primary navigation experience.
- Reworking the dashboard and Overview page composition.
- Giving important statistics and workspace metrics a stronger, deliberate hierarchy.
- Redesigning how totals, rankings, language breakdowns, project activity and scan diagnostics are presented.
- Rebuilding data visualisations, metric panels, summaries and supporting information layouts.
- Refining project catalogue, project profile, repository and settings page compositions.
- Improving interaction flow, page density, discoverability and the relationship between primary and secondary information.

The dashboard must become more informative and visually compelling, not merely more decorative. Statistics should be easy to interpret, important information should be prominent, and supporting detail should remain accessible without competing with the primary metrics.

### Delivery and design rules

- The five phases are an ordered beta programme within the 0.2.0 visual-overhaul effort, not five unrelated application redesigns.
- Phases 1–4 preserve the existing macro-layout, sidebar and information architecture while progressively replacing the visual design system.
- Phase 5 is the point at which the sidebar, dashboard, page composition and information hierarchy are structurally redesigned.
- Themes and Styles remain independent, separately selectable settings. Every theme/style combination must be coherent and usable.
- All 50 presets must have meaningful, distinguishable identities. Cosmetic near-duplicates do not count as separate presets.
- The welcome experience is part of the 0.2.0 introduction and must be visually polished, informative and replayable.
- Each phase should be implemented and validated as a distinct milestone before progressing to the next. The full overhaul should not be forced into one unreviewable change.

**Implementation note:** ProjectAtlas is a native Rust/egui desktop application, not a WebView application. The visual system will therefore be implemented with native design tokens, theme definitions and reusable egui components rather than a literal CSS layer.

**Roadmap status:** The 25-theme system arrived in `0.2.0-beta.1`; the independent 25-style system and enhanced welcome experience arrive in `0.2.1-beta.1`. Typography, iconography and the complete structural redesign remain subsequent milestones.

---

## What is in 0.2.1-beta.1

- Added 25 independent component styles, bringing the design catalogue to 25 themes × 25 styles.
- Added a unified Appearance Studio with separate Themes and Styles tabs, independent category dropdowns and live search.
- Replaced uneven column stacks with fixed-width row-major grids, consistent preview tiles and bounded internal gallery scrolling. Selecting a theme or style does not change the other setting.
- Added style tokens for panel/card/control geometry, border weight, density, spacing, padding, surface treatment and button construction.
- Applied style tokens to native controls and shared application components, including panels, metric cards, definition cards, badges, navigation and both theme/style preview galleries.
- Rebuilt Getting Started with an animated native technical hero, five interactive tour steps, progress navigation, direct product actions and live theme/style personalisation.
- Kept the welcome guide replayable, with first-run completion and all earlier scan-root/theme configuration preserved.
- Added style-catalogue uniqueness, structural-signature and configuration-persistence regression tests.

---

## What is in 0.2.0-beta.1

- Added 25 independent light and dark theme presets, each with a complete semantic colour palette.
- Added a responsive multi-column theme catalogue with bounded cards, colour swatches, descriptions and dark/light labels in the existing Settings page.
- Theme selection is saved locally and restored on the next launch; existing configuration files without a theme continue to load with Carbon Night as the default.
- Added a first-launch Getting Started page with guided scan-root, project-discovery, metrics, read-only and local-data explanations; it is available again from the sidebar.
- Applied the active palette across navigation, panels, cards, status indicators, dialogs, tags, project details and chart colours.
- Added catalogue, JSON round-trip, legacy-configuration and text-contrast regression tests.
- Adjusted small semantic accent text and chart series dynamically to retain readable contrast across the light and dark palettes.
- The gallery uses a responsive two-to-five-column layout and bounded preview cards. The first-run guide is part of this milestone; its completion flag is backward-compatible with older config files.
- The existing dashboard composition, scanner and scan snapshot format remain unchanged; the Getting Started link is a small addition to the existing sidebar.

---

## What is in 0.1.9

- Parallel directory traversal now batches discovered file metadata in worker-local buffers of 256 entries before appending to the shared inventory, reducing shared-mutex locking on large scans.
- Each worker flushes its final partial batch when it exits, including after cancellation, so queued file records are not lost.
- The change preserves the existing filtering, project grouping, ownership and analysis policies; regression coverage verifies full and partial batch collection.

## What is in 0.1.8

- Tokei analysis is processed in bounded batches limited by both file count and total input size, reducing long uninterruptible work on very large projects.
- Scan cancellation is checked between analysis batches and during dependency / technology extraction; large projects report source-file analysis progress.
- Duplicate project names receive deterministic path-based ordering, keeping snapshots and exports stable.


- Structured direct-dependency inventory for npm/Yarn `package.json`, Cargo `Cargo.toml`, Python `pyproject.toml` / `Pipfile`, Go `go.mod`, Gradle and Maven build files, .NET project files, and Dart `pubspec.yaml`.
- Dependency groups distinguish runtime, development, peer, optional, build, test, indirect, plugin and other manifest-provided roles.
- Framework and tool recognition is based on exact dependency identifiers or dedicated configuration files rather than raw substring matches.
- Technology records include a category, whether the evidence is a dependency declaration or configuration file, and human-readable evidence.
- Project profiles show technologies and declared dependencies; catalogue search and CSV export include both inventories.
- Snapshot schema 8 stores the new inventory and rebuilds older cached project records once.
- TOML parsing is now an explicit direct dependency, with an updated About-page credit.

## Technology inventory scope

The dependency inventory reads bounded project manifests and records direct declarations. It does not resolve transitive dependency graphs, compute a lockfile-resolved dependency tree, or reconcile version conflicts. A recognised technology is reported only when a supported manifest contains a known package coordinate or a dedicated configuration file provides evidence. Unsupported ecosystems remain absent rather than being guessed.

## What is in 0.1.6

- Pre-analysis extension filtering that keeps source, web/markup, configuration and Markdown inputs while skipping subtitles, media, documents, archives, fonts, generic TXT/log files, and other non-source assets before Tokei.
- Separate counts for extension-filtered files and recognised analysis inputs rejected by the 8 MiB analysis limit.
- Scrollable page workspace with a pinned page header and status strip.
- Workspace-wide **Largest Source Files** spotlight, ranked by Tokei code lines.
- Scan-phase diagnostics for directory traversal, project grouping and project analysis/cache reuse.
- In-app **About** and **What's New** pages, including project credits, direct dependencies, licence information and release history.
- Searchable project catalogue with six sort modes and expanded project profiles.
- Project-profile actions to open a project folder in Explorer or copy its path.
- Workspace-aware project discovery for Cargo, npm/Yarn, pnpm, Go, Gradle, .NET solutions and Python/uv workspaces.
- Explicit workspace/member relationships and human-readable discovery explanations in project profiles.
- More accurate application, library and tooling classifications for common project ecosystems.
- Heuristic detection of manifestless projects using entry points and source-layout evidence.
- Loose source collections partitioned by first-level directory; docs-only groups are left unassigned.

- Native desktop GUI built with `eframe` / `egui` (no WebView, no HTML frontend).
- Tokei 15 language analysis (150+ language definitions).
- Language-presence ranking: a project is counted once for every language it contains.
- Dominant-language ranking: each project contributes at most one primary language, selected by Tokei code-line totals.
- Basic project grouping from common manifests and entry points (Rust, Python, Go, JavaScript/TypeScript, Wails, .NET, Gradle/Maven, Godot, Dart/Flutter, C/C++, Swift, Ruby, PHP, Elixir, and others).
- Evidence-based framework and tool recognition from exact dependency declarations and dedicated configuration files, with the supporting evidence shown in each project profile.
- Nested-project ownership: each scanned file is assigned to its nearest detected project root, preventing parent workspaces and nested projects from double-counting the same file.
- Git repository detection by checking `.git` metadata in project ancestors.
- Project catalogue, project profile, language rankings, frameworks, repository list, scan-root settings.
- JSON snapshot and CSV project export.
- Local JSON persistence in the user's application-data directory.

## Important counting rules

1. **Projects using a language**: a project is counted once for every language present. These values overlap and need not sum to the total project count.
2. **Dominant projects**: each project contributes at most one dominant language, selected by the highest Tokei source-code line count. Documentation and common configuration/data formats are excluded; HTML and CSS remain eligible.
3. **Code lines**: Tokei's language-aware count of code lines. It is not the same as total physical lines or file size.
4. **Indexed source footprint**: logical bytes for recognised source, markup, configuration and manifest files. It excludes unrelated binary assets, ignored dependency/build folders and NTFS allocation overhead.

## Scanner exclusions

The scanner uses parallel traversal, respects Git ignore files and skips common generated, system and dependency folders by default, including `.git`, `node_modules`, `target`, `dist`, `build`, `out`, `.venv`, `venv`, `__pycache__`, `.idea`, `.vs`, `bin`, `obj`, `.gradle`, `.dart_tool`, `.next`, `.nuxt`, `.turbo`, `.cache`, `.cargo`, `.rustup`, `.npm`, `.nuget`, `.m2`, `vendor`, `Pods`, Windows system folders and common test/type-check caches. Whole-drive roots require confirmation. Recognised files larger than 8 MiB are excluded from code analysis.

## Windows toolchain: GNU-LLVM host

This project is configured for `x86_64-pc-windows-gnullvm` and `rust-lld`. The GNULLVM target is Tier 2 with host tools. A pure-Rust build can avoid installing a complete external C/C++ toolchain, but the linker still needs Windows import libraries referenced by dependencies. Dependencies that compile native C/C++ may require an additional compatible toolchain.

Official Rust reference: <https://doc.rust-lang.org/rustc/platform-support/windows-gnullvm.html>

### Install the dedicated host toolchain

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnullvm --profile minimal --component rust-analyzer --component clippy --component rustfmt --component rust-mingw
```

Verify the host:

```powershell
rustc +stable-x86_64-pc-windows-gnullvm -vV
```

The output must include:

```text
host: x86_64-pc-windows-gnullvm
```

### Set up the required Windows import libraries

The tested dependency graph requires these GNU-format Windows import libraries:

- `libbcrypt.a`
- `libadvapi32.a`
- `libopengl32.a`
- `libshell32.a`
- `libgdi32.a`

The setup helper downloads the official LLVM-MinGW UCRT x64 release archive, extracts only missing import-library files, verifies the GitHub SHA-256 digest when available, and removes the temporary archive. It does **not** install the LLVM-MinGW compiler, GCC, MSYS2, or a complete MinGW environment.

Run:

```powershell
Set-ExecutionPolicy -Scope Process Bypass -Force
.\scripts\setup-import-libs.ps1
```

The files are placed in:

```text
D:\Tools\ProjectAtlas\gnullvm-import-libs\
```

If you choose another location, update `$ImportLibDir` in `scripts\build.ps1` and `scripts\setup-import-libs.ps1`.

### Build

The standard build command performs the release build only. It does not run `cargo check` first, avoiding an additional development-profile artifact tree.

```powershell
.\scripts\build.ps1
```

To run the scanner and snapshot regression suite on Windows:

```powershell
.\scripts\test.ps1
```

The test runner uses the configured GNULLVM host and import libraries, restores the previous `RUSTFLAGS` value when it exits, and runs `cargo test --locked`. It creates development-profile artifacts under `target\debug`; use the package script's `-CleanBuildArtifacts` option after testing when you want to reclaim that space.

To run the optional development check as well:

```powershell
.\scripts\build.ps1 -Check
```

The release executable is written to `target\release\project-atlas.exe`.

### Package and reclaim build storage

After a successful release build:

```powershell
.\scripts\package.ps1 -CleanBuildArtifacts
```

This copies the executable to `dist\ProjectAtlas.exe` and then runs `cargo clean`, deleting this project's entire `target` directory. It preserves the packaged executable, Cargo's shared registry/source cache, the Rust toolchain, and the separately stored import libraries.

To package without cleaning build outputs, omit `-CleanBuildArtifacts`.

## Storage notes

Cargo's shared cache lives under `%USERPROFILE%\.cargo`; the Rust toolchain lives under `%USERPROFILE%\.rustup`. Those are reusable across projects and should not be deleted for ordinary ProjectAtlas cleanup.

Compiled artifacts live under this project's `target` directory. Debug and release profiles have separate outputs. Use the release-only build command to avoid generating the debug tree during routine packaging, and use `scripts\package.ps1 -CleanBuildArtifacts` after packaging when you want to reclaim all generated build storage.

The development profile disables debug symbols and incremental compilation to keep optional checks smaller. Running `cargo check` or a debug build will still create a `target\debug` directory.

## Current limitations / next milestones

0.1.8 continues the functional foundation, not a full static-analysis suite.

- Dependency inventory covers supported direct declarations only; transitive resolution, lockfile analysis and dependency-version conflict resolution are not implemented.
- Project discovery combines known manifests, workspace declarations and bounded entry-point heuristics. Unsupported workspace manifest formats may still be represented as ordinary projects or loose collections.
- Framework and tool recognition is registry-based. Unknown packages remain in the dependency inventory but are not assigned an inferred framework identity.
- Git detection is repository-presence detection, not commit/branch/status analytics.
- Incremental project-analysis reuse is available; duplicate project comparison and historical time series are not yet implemented.
- Directory traversal is parallel and project statistics are calculated after discovery; a very broad drive scan can still take time because every eligible directory must be enumerated. The incremental cache avoids repeating Tokei analysis for unchanged projects, but it does not eliminate directory enumeration.
- Storage totals are logical file sizes and do not include NTFS allocation overhead, alternate streams, or excluded dependency/build directories.

## Licence

MIT. Third-party crates retain their respective licences.


## 0.1.8 engine refinement

- User-facing application version: `0.1.8`; Cargo package version: `0.1.12`.
- Tokei source analysis now runs in bounded batches (at most 128 files and approximately 32 MiB of input per invocation).
- The Stop action is checked between batches and while processing manifest / technology evidence. A currently running Tokei batch must finish before cancellation is observed.
- Large projects report their source-file analysis progress; duplicate project names are ordered by path for stable snapshots.

## 0.1.7 release and publishing

- Application version: `0.1.7`; Cargo package version: `0.1.11`.
- Direct dependencies are read from supported package manifests; `requirements.txt` remains filename-only project evidence and is deliberately not opened or indexed.
- The Windows Release workflow remains tag-driven. After merge, push `v0.1.7` to publish the Windows executable, source ZIP and SHA-256 checksums.


## 0.1.3 scanning and interface updates

- Parallel directory traversal with periodic progress messages and a cancel action.
- Restricts language analysis to recognised source, markup, configuration and project-manifest files instead of storing every asset in the scanned tree.
- Skips additional dependency stores and common system/cache directories, including `.cargo` and `.rustup`.
- Caps individual analysed files at 8 MiB to avoid spending time on huge generated or bundled files.
- Drive-root scans now require an explicit confirmation; focused development roots are recommended.
- Long scans can be cancelled; an interrupted scan does not overwrite the previous successful snapshot.
- Previous 0.1.2 snapshots are ignored once so the new source-only statistics are rebuilt consistently.
- The empty-state overview has been redesigned around first-run actions and scan-scope guidance.

The file count and byte footprint now describe indexed source/project files, not every binary asset in the directory tree.


## 0.1.3.1 performance update

- Traversal uses up to 12 CPU workers (bounded by the logical processors reported to Rust).
- Project-level Tokei analysis runs in a dedicated Rayon worker pool, allowing independent projects to be analysed concurrently.
- File sizes are reused from traversal metadata; the language-analysis stage no longer performs a second metadata lookup for every Tokei report.
- Unchanged project profiles are reused from the previous snapshot when their sorted file-path / size / modified-time fingerprint and project markers match.
- The first scan after upgrading from 0.1.2 / 0.1.3 will re-analyse projects once because older snapshots do not contain fingerprints. Later scans can reuse unchanged project results.
- The Scan Settings page includes a one-shot **Force full source re-analysis** option. The cache fingerprint uses path, size and sub-second modified-time metadata; use a full re-analysis if a file may have changed without a corresponding metadata change.
- Known local SDK/module caches such as `Typewriter-Phase0Cache`, `go-modules`, `gomodcache`, and `go-build`, plus common IDE distribution folders such as `PyCharm` and `IntelliJ`, are excluded by default. They are dependency stores, not independent projects.
- A whole-drive scan no longer creates one enormous synthetic project from every unowned source-like file. Those files are counted as **unassigned source files** in the scan footprint. Add a narrower folder as a separate root to inventory a collection of loose scripts.
- A broad folder containing more than 5,000 unassigned source-like files is not collapsed into one synthetic project. It is reported as unassigned instead.
- A stray `index.html` at the top level of a drive container (for example, `D:\Downloads`) no longer causes the entire container to be classified as a web project. Static web projects can still be detected when an entry point has nearby CSS, JavaScript, `src`, or `assets` evidence.
- Extended Windows drive-root paths (`\\?\D:\`) are recognised correctly for the whole-drive confirmation and unassigned-file handling.

### CPU and GPU behaviour

ProjectAtlas already uses the OpenGL / Glow renderer for its interface. The GPU can accelerate UI drawing when the graphics driver exposes hardware OpenGL, but this is separate from scanning.

The scanner intentionally uses parallel CPU workers. Directory enumeration, NTFS metadata queries, and opening many small files are filesystem / I/O operations; moving them to a GPU would not make those operations execute on the GPU. Uploading individual source files to GPU memory for Tokei's language-aware parsing would add transfer and dispatch overhead and is not justified by the current workload. No fake GPU-scan toggle is provided.

The current scan acceleration strategy is therefore:

1. Parallel filesystem traversal.
2. Parallel project-level language analysis.
3. Avoided duplicate metadata queries.
4. Reuse of unchanged project analysis across subsequent scans.
5. Explicit exclusion of known dependency caches and broad unowned-file collections.

The GPU remains available to the OpenGL interface renderer. A dedicated GPU-compute backend should only be considered for a future, independently benchmarked task that is genuinely compute-bound (not directory enumeration).

### Upgrade from 0.1.2 / 0.1.3

Extract the 0.1.3.1 source package over the existing `ProjectAtlas` project folder and overwrite source files. Preserve the existing `.cargo` directory, `Cargo.lock`, `target` directory, Rust installation, and `D:\Tools\ProjectAtlas\gnullvm-import-libs` folder. The package version in Cargo is `0.1.4` (the user-facing release label is `0.1.3.1`) so Cargo records the source update as a newer package version.

Build with:

```powershell
Set-ExecutionPolicy -Scope Process Bypass -Force
.\scripts\build.ps1
```

Run with:

```powershell
.\target\release\project-atlas.exe
```

After verifying the application:

```powershell
.\scripts\package.ps1 -CleanBuildArtifacts
```

The first 0.1.3.1 scan after upgrading from 0.1.2 re-analyses old projects once. The following scan can reuse unchanged project analyses. It still walks enabled roots to detect new, removed, or changed files; metadata caching does not eliminate the filesystem enumeration phase.

## 0.1.3.2 usability and file-level code spotlight

- Wrapped page content in a bounded vertical scroll area. The header and status strip remain visible while long pages, including Overview, can scroll normally.
- Added a **Largest Source Files** overview panel, ranked by Tokei non-blank, non-comment code lines. Each row shows the file name, project, path, language, and code-line count; file size and total physical line count are retained in the snapshot for later detail views.
- Each project retains only its top 12 source files by code-line count; the overview combines those bounded lists to show the workspace-wide top 12 without storing an unbounded list of every file.
- File-level reports come from Tokei's own per-file reports. Embedded code blobs are summarised into one physical-file ranking row, and documentation / data-only formats are excluded from this source-code ranking.
- Snapshot schema increments to version 4. The first scan after upgrading re-analyses project files once to populate per-file line counts; subsequent scans can reuse the new cached project results when metadata fingerprints are unchanged.
- Visual changes are intentionally incremental: improved content flow and a structured file spotlight, without introducing a new navigation system or a large collection of extra dashboard widgets.

### Upgrade from 0.1.3.1

Extract this source package over the existing `D:\projectatlas\ProjectAtlas` folder and overwrite source files. Preserve `.cargo`, `Cargo.lock`, `D:\Tools\ProjectAtlas\gnullvm-import-libs`, and existing scan configuration / snapshot data. Build with:

```powershell
Set-ExecutionPolicy -Scope Process Bypass -Force
.\scripts\build.ps1
```

Launch `target\release\project-atlas.exe`, then run **Scan Now** once. That migration scan must re-analyse the projects one time because the previous snapshot does not contain file-level LOC rankings. The previous snapshot is preserved until the new scan completes successfully.

The Rust package version is `0.1.8`; the user-facing application version is `0.1.4`.



## 0.1.3.3 pre-analysis file filtering

- Added an explicit extension-based filter before file metadata collection and before any path is passed to Tokei.
- Subtitles and timed-text formats (`.srt`, `.vtt`, `.ass`, `.ssa`, and related formats) are skipped.
- Video, audio, image/design, document, archive, font, log/dump, generic `.txt`, and CSV/TSV files are skipped without opening their contents.
- Source languages recognised by Tokei remain supported, as do HTML/CSS and other web/markup, JSON, YAML, TOML, INI, and Markdown inputs.
- `requirements.txt` remains a filename-only Python project marker: its contents are not read and it is not passed to Tokei. `CMakeLists.txt` remains an explicit build-script exception.
- Oversized recognised analysis files remain excluded by the existing 8 MiB cap.
- Added a **Pre-filtered files** count to the existing scan-footprint panel.
- Snapshot schema increments to version 5 so older cached project statistics are re-analysed once using the new input policy.

The pre-filter is intentionally hard-coded in 0.1.3.3. User-configurable file-category rules are a later feature; this release is limited to establishing the filtering boundary and preserving current project/language detection behaviour.


## 0.1.3.4 stabilisation and regression coverage

- Snapshot schema increments to version 6. Existing schema-5 snapshots remain readable, but cached project analyses are rebuilt once so the current scan policy is applied consistently.
- Extension/category-filtered files and oversized recognised analysis inputs are now tracked independently. The overview shows separate **Extension-filtered files** and **Oversized analysis inputs** metrics; older snapshots show their legacy combined exclusion count until the first rescan.
- The combined `excluded_files` field remains in the snapshot as a compatibility total, equal to the two new counters for newly completed scans.
- Workspace totals for indexed files, source bytes and primary-language code lines are recalculated from the final project catalogue before the snapshot is saved.
- Expanded filter regression cases cover TypeScript / TSX, HTML, CSS, JSON, YAML, TOML and Markdown, including case-insensitive extensions, alongside subtitle, media, document, archive, font, generic text, log and tabular-export exclusions.
- Added temporary-directory scan tests for filtered and oversized file accounting, repeat-scan cache consistency, nested-project ownership and loose-source collections.
- The pre-analysis filter remains intentionally hard-coded. Custom filtering policies remain outside this release.

The Rust package version is `0.1.7`; the user-facing application version is `0.1.3.4`.


## Credits

- **Aryan** — project creator; concept, product direction, requirements, prioritisation, hands-on testing and final decisions.
- **ChatGPT (OpenAI)** — AI-assisted development collaborator for brainstorming, architecture discussions, code drafting, debugging support and test planning.
- **Open-source authors and maintainers** — acknowledgement for the libraries and wider projects that make ProjectAtlas possible.

ChatGPT is credited as an AI tool, not as a human author or rights holder. Project direction, source review, validation and release decisions remain with the project creator.

## Direct dependencies

Versions below are the versions resolved and pinned in `Cargo.lock`. These are ProjectAtlas's direct dependencies; the lockfile also lists the transitive dependencies they bring in.

| Dependency | Version | Purpose |
|---|---:|---|
| [eframe](https://crates.io/crates/eframe) | 0.38.0 | Native desktop application framework; hosts the egui interface and Glow renderer. |
| [ignore](https://crates.io/crates/ignore) | 0.4.35 | Parallel, ignore-aware filesystem traversal with Git ignore support. |
| [rayon](https://crates.io/crates/rayon) | 1.12.0 | Data-parallel CPU execution for project-level analysis. |
| [tokei](https://crates.io/crates/tokei) | 15.0.0 | Programming-language recognition and language-aware code statistics. |
| [serde](https://crates.io/crates/serde) | 1.0.230 | Typed serialisation and deserialisation of application data. |
| [serde_json](https://crates.io/crates/serde_json) | 1.0.157 | JSON configuration, snapshot persistence and report serialisation. |
| [rfd](https://crates.io/crates/rfd) | 0.18.0 | Native file and folder selection dialogs. |

ProjectAtlas is distributed under the MIT licence. Third-party crates and bundled components retain their respective licences and copyright notices. See the repository's `LICENSE` file and each upstream package for applicable terms.

## 0.1.4 scan diagnostics and project information

- Added per-scan timing measurements for directory traversal, project grouping, and project analysis/cache reuse, alongside total wall-clock scan duration.
- Added the **About ProjectAtlas** page with project details, creator and AI-assistance credits, direct dependency versions, upstream package links and licensing information.
- Added the **What's New** page with in-app release history. Future releases should add their user-visible changes to the `RELEASE_HISTORY` list in `src/release_info.rs`.
- Added scan-phase timings to the Overview scan-footprint panel. Existing snapshots remain readable; phase timings appear after a scan with the new build.
- Cargo package version: `0.1.8`; user-facing application version: `0.1.4`.


## GitHub Release downloads

Version-tagged GitHub Releases are built automatically for Windows x64. Each release workflow runs the regression tests, builds the release executable, checks that the tag matches the application version, and attaches these files to the GitHub Release:

- `ProjectAtlas-<version>-windows-x64.exe` — ready-to-run Windows executable.
- `ProjectAtlas-<version>-source.zip` — versioned source archive created from the tagged Git commit.
- `SHA256SUMS.txt` — SHA-256 checksums for the executable and source archive.

GitHub also provides its standard automatically generated source-code ZIP and TAR.GZ archives for the release tag.

### Publishing a release

After the release PR is merged to `main`, create and push a tag matching `APP_VERSION` in `src/release_info.rs`. For example, after 0.1.5 is merged:

```powershell
git switch main
git pull origin main
git tag v0.1.5
git push origin v0.1.5
```

The `.github/workflows/windows-release.yml` workflow then tests and builds the tagged source on a Windows MSVC runner and publishes the executable, source ZIP and checksums to the GitHub **Releases** section. The local GNULLVM scripts remain the supported build path for the maintainer's own workstation.

## 0.1.5 project catalogue and release packaging

- Added project catalogue search by project name, path, project kind, dominant language, detected language, framework and manifest/discovery marker.
- Added sort options for name, code-line count, indexed file count, source footprint, dominant language and most recent modification.
- Expanded project profiles with last-modified information, repository-root details, language code-volume composition, framework/tool evidence, manifest markers and a largest-source-file shortlist.
- Added **Open Folder** and **Copy Path** actions to project profiles.
- Added a tag-triggered Windows release workflow. It runs `cargo test --locked` and `cargo build --release --locked`, validates the version tag, and attaches a versioned Windows x64 executable, a source ZIP and SHA-256 checksums to the GitHub Release.
- The GitHub Release still includes GitHub's generated source-code ZIP and TAR.GZ archives.
- Cargo package version: `0.1.9`; user-facing application version: `0.1.5`.


## 0.1.6 project discovery engine

### Workspace and monorepo recognition

ProjectAtlas now recognises declared workspace membership for:

- **Rust:** Cargo `[workspace]` members and exclusions.
- **JavaScript / TypeScript:** npm and Yarn-style `package.json` workspaces, including the object-form `workspaces.packages`.
- **pnpm:** `pnpm-workspace.yaml` package patterns.
- **Go:** `go.work` `use` paths.
- **Gradle:** `settings.gradle` and `settings.gradle.kts` `include` declarations.
- **.NET:** project references inside `.sln` and `.slnx` solution files.
- **Python:** uv workspace members in `pyproject.toml`.

A workspace is retained as its own catalogue entry; detected member projects appear separately. Files are still assigned to their nearest detected project root, so workspace membership does not duplicate source counts. Workspace roots expose their member paths, while member profiles identify their parent workspace.

### Project classification and explainable discovery

- Improves application / library / tooling classification for Rust, JavaScript / TypeScript, Python, .NET and Gradle projects using bounded manifest and directory evidence.
- Identifies Godot projects as game projects while allowing independently manifested nested tools to remain separate projects.
- Adds bounded heuristics for manifestless entry points such as `main.py`, `app.py`, `main.rs`, `main.go`, `main.ts`, `main.js`, and `Program.cs`, when a matching source layout provides sufficient supporting files.
- Records human-readable discovery reasons and displays them in the project profile so users can see which manifest, entry point or workspace declaration led to a project being recognised.

### Loose-source boundaries

- Partitions unowned source files into collections by first-level directory, with a separate collection for source files directly under the scan root.
- Keeps each collection below the existing safety limit.
- Does not create a code collection for a docs-only directory.
- Leaves broad drive-level loose files unassigned rather than synthesising a giant project.
- Existing nearest-project file ownership remains in place for nested projects and workspace members.

### Snapshot and validation

- Snapshot schema increments to version 7. Existing snapshots remain readable; the first scan after upgrading rebuilds project discovery metadata once.
- Regression fixtures cover Cargo, Node.js/pnpm, Go, .NET, Gradle and Python/uv workspaces, Rust/Node/.NET/Gradle/Python project classification, nested Godot tooling, manifestless entry points, loose-source boundaries and unique file totals.
- Cargo package version: `0.1.10`; user-facing application version: `0.1.6`.

ProjectAtlas 0.1.6 was published under the `v0.1.6` tag. The tag-triggered Windows Release workflow produced the versioned executable, source ZIP and SHA-256 checksums.

### Current discovery limitations

Workspace members must have a recognised project marker (for example `Cargo.toml`, `package.json`, `go.mod`, `.csproj` or `build.gradle`) to appear as independent members. Workspace globbing is intentionally bounded and is not a complete implementation of each ecosystem's package-manager specification. Heuristic discovery only promotes a directory when supported entry-point and source-layout evidence meet the minimum threshold. Framework/dependency graph resolution remains outside this release.


## 0.2.2 Typography Edition

The Typography Edition is a complete type system rather than a headline-font swap. It gives each semantic role an independent family and hierarchy:

- **Display:** high-character identity for the welcome hero and major product statements.
- **Headings:** clear page, section and component hierarchy.
- **Body:** comfortable long-form reading, explanations and documentation.
- **Interface:** navigation, buttons, filters, settings and compact labels.
- **Metrics:** recognisable numerals for project counts, source volume and code lines.
- **Code:** monospaced paths, identifiers and technical snippets.
- **Language labels:** a consistent identity for language and framework names.

### Local font catalogue

The Typography Studio discovers installed font families and loads only selected font faces into egui. It does not bundle the user's font directory or copy unlicensed font files into ProjectAtlas. If a family is not installed, the corresponding role falls back safely to the default renderer/system font stack.

Initial candidates from the maintainer's font catalogue:

| Role | Preferred family | Alternate / notes |
|---|---|---|
| Display and headings | Apparat | Use available semibold / bold / heavy faces for hierarchy. |
| Body and interface | Manrope | Regular for body, medium for controls, bold for emphasis. |
| Metrics | Bahnschrift | A technical, compact numeral voice. |
| Code and paths | Cascadia Code | Cascadia Mono is an alternate monospaced family. |
| Devanagari | Mangal | Nirmala UI is an alternate candidate. |
| Japanese | Yu Gothic | Use local/system fallback if not installed. |
| Korean | Malgun Gothic | Use local/system fallback if not installed. |
| Chinese | NSimSun | Use local/system fallback if not installed. |
| Other scripts | System fallback by default | Arabic, Bengali, Tamil, Telugu, Gujarati, Gurmukhi, Hebrew, Cyrillic and Greek can be assigned a verified local family in Typography Studio. |

The font list is a family-name inventory, not the font binaries or a licence certificate. ProjectAtlas does not redistribute those fonts. Actual family availability is discovered on the local machine. Glyph coverage is not assumed solely from a family name; the renderer keeps system fallback available for scripts a selected face cannot render.

### Typography controls

- Independent local font selection for each semantic type role, with role-specific size and weight controls.
- Script-specific font choices for Devanagari, Arabic, Bengali, Tamil, Telugu, Gujarati, Gurmukhi, Japanese, Korean, Chinese, Hebrew, Cyrillic and Greek.
- Global typography scale, heading tracking and metric tracking.
- Separate font-size and weight controls for display, headings, body, interface, metrics, code and language labels.
- Welcome title treatment: clean, soft shadow or fine outline.
- Subtle animated entrance motion for welcome hero text, using a restrained fade and upward settle; the rest of the interface remains calm and stable.
- The active font roles now feed the actual native app startup, navigation, page heading, welcome hero, numeric metric, language label and code/path specimens.
- Font catalog refresh for fonts installed while ProjectAtlas is running.
- Backward-compatible local preferences; upgrading does not reset scan roots, snapshots, theme or component style.

### Welcome experience refinement

The Getting Started page receives a more deliberate display hierarchy, refined typography and restrained motion. The existing five-step product tour, scan-root guidance, project-discovery explanation and local-first commitments remain intact.
