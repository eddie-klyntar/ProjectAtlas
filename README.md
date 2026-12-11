# ProjectAtlas

**Explore your code. Understand your ecosystem.**

ProjectAtlas is a local-first Windows desktop application for discovering software projects and analysing the technologies across your development workspace. It is written in Rust and uses egui for its native-rendered interface—no embedded WebView.

## Features

- Discover projects from selected scan roots using common manifests and project signatures.
- Analyse 150+ languages using [Tokei](https://github.com/XAMPPRocky/tokei).
- Compare language presence, dominant language per project, and code-line totals as separate metrics.
- Identify common frameworks and Git repositories.
- Rank the largest source files by code lines.
- Filter non-source assets before analysis, so subtitle, media, document, archive, font, log, generic TXT, and other excluded files are not opened or passed to Tokei.
- Export project inventories to CSV and scan snapshots to JSON.
- Keep scanning local and read-only. ProjectAtlas does not modify, move, or delete scanned files.

## File-analysis policy (0.1.3.3)

Source code, web/markup, configuration, and Markdown files remain eligible for analysis. Subtitle formats, video/audio/image assets, office/PDF documents, archives, fonts, generic `.txt` files, and logs are filtered by extension before file contents are read. The filter is intentionally hard-coded in this release; user-configurable classification rules are a future enhancement.

## Build on Windows

ProjectAtlas currently targets the Rust GNU-LLVM host toolchain:

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnullvm --profile minimal --component rust-analyzer --component clippy --component rustfmt --component rust-mingw
```

Verify that `rustc +stable-x86_64-pc-windows-gnullvm -vV` reports:

```
host: x86_64-pc-windows-gnullvm
```

Set up the required Windows import libraries:

```powershell
Set-ExecutionPolicy -Scope Process Bypass -Force
.\scripts\setup-import-libs.ps1
```

Build the release executable:

```powershell
.\scripts\build.ps1
```

The executable is written to `target\release\project-atlas.exe`.

To copy it into `dist\ProjectAtlas.exe` and remove generated build artifacts afterward:

```powershell
.\scripts\package.ps1 -CleanBuildArtifacts
```

The Rust toolchain and Cargo registry cache are shared across projects. The per-project `target` directory contains generated build outputs and can be cleaned after packaging.

## Current scope

ProjectAtlas is an early-stage observatory, not a complete static-analysis or dependency-resolution suite. Framework detection is signature-based, project recognition uses known manifests and heuristics, and broad scan roots can still take time to enumerate. The scanner uses parallel CPU work and reuses cached analysis for unchanged projects. GPU compute is not currently used for scanning; the GPU-backed OpenGL renderer is for the interface.

## License

MIT. Third-party dependencies retain their respective licenses.
