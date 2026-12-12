pub const APP_VERSION: &str = "0.2.2-beta.1";

pub struct DependencyCredit {
    pub name: &'static str,
    pub version: &'static str,
    pub purpose: &'static str,
    pub url: &'static str,
}

pub const DIRECT_DEPENDENCIES: &[DependencyCredit] = &[
    DependencyCredit {
        name: "eframe",
        version: "0.38.0",
        purpose: "Native desktop application framework; hosts the egui interface and Glow renderer.",
        url: "https://crates.io/crates/eframe",
    },
    DependencyCredit {
        name: "ignore",
        version: "0.4.35",
        purpose: "Parallel, ignore-aware filesystem traversal with Git ignore support.",
        url: "https://crates.io/crates/ignore",
    },
    DependencyCredit {
        name: "rayon",
        version: "1.12.0",
        purpose: "Data-parallel CPU execution for project-level analysis.",
        url: "https://crates.io/crates/rayon",
    },
    DependencyCredit {
        name: "tokei",
        version: "15.0.0",
        purpose: "Programming-language recognition and language-aware code statistics.",
        url: "https://crates.io/crates/tokei",
    },
    DependencyCredit {
        name: "serde",
        version: "1.0.230",
        purpose: "Typed serialisation and deserialisation of application data.",
        url: "https://crates.io/crates/serde",
    },
    DependencyCredit {
        name: "serde_json",
        version: "1.0.157",
        purpose: "JSON configuration, snapshot persistence and report serialisation.",
        url: "https://crates.io/crates/serde_json",
    },
    DependencyCredit {
        name: "rfd",
        version: "0.18.0",
        purpose: "Native file and folder selection dialogs.",
        url: "https://crates.io/crates/rfd",
    },
    DependencyCredit {
        name: "fontique",
        version: "0.13.0",
        purpose: "Discovers installed system font families and loads selected local font faces for the typography system.",
        url: "https://crates.io/crates/fontique",
    },
    DependencyCredit {
        name: "toml",
        version: "0.9.12",
        purpose: "Structured parsing of Cargo, Python/Pipfile and other TOML project manifests.",
        url: "https://crates.io/crates/toml",
    },
];

pub struct ReleaseEntry {
    pub version: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub summary: &'static str,
    pub changes: &'static [&'static str],
}

pub const RELEASE_HISTORY: &[ReleaseEntry] = &[
    ReleaseEntry {
        version: APP_VERSION,
        title: "TYPOGRAPHY STUDIO & REFINED WELCOME",
        subtitle: "Role-based type, local font discovery and script-aware fallback",
        summary: "Introduces a real typography system for display, headings, body copy, interface controls, metrics, code and language labels. Selected system fonts are loaded locally on demand, while the native system font provider continues to cover scripts not assigned a dedicated local font.",
        changes: &[
            "Added a Typography Studio with searchable installed font families and independent assignments for display, headings, body, interface, metrics, code and language labels.",
            "Added 13 script profiles covering Devanagari, Arabic, Bengali, Tamil, Telugu, Gujarati, Gurmukhi, Japanese, Korean, Chinese, Hebrew, Cyrillic and Greek, with native system fallback retained.",
            "Added per-role font size and weight, global scale, heading and metric tracking, welcome title effects and optional restrained entrance animation.",
            "Applied semantic font roles to the startup path, page titles, sidebar, welcome guide, metric values, language labels, code specimens and technical paths.",
            "Refined the welcome hero with display typography, subtle fade/slide entrance motion and optional soft shadow, fine outline or clean rendering.",
            "Discover installed system font families and load only selected local faces; font files are not bundled or redistributed.",
            "Persist typography settings in local configuration with defaults that preserve compatibility with older configurations.",
            "Added tests for role defaults, family separation, script specimen profiles and legacy typography configuration.",
        ],
    },
    ReleaseEntry {version:APP_VERSION,title:"25-STYLE SYSTEM & IMMERSIVE WELCOME",subtitle:"Independent component systems and interactive product tour",summary:"Adds 25 independently selectable component styles, extends the design system to 25 themes × 25 styles, and introduces an animated, interactive Getting Started experience.",changes:&[
     "Added 25 structural styles with distinct panel, card, control, spacing, density and button treatments.",
     "Added a unified Appearance Studio with Themes and Styles tabs, independent category dropdowns and live search.",
     "Replaced uneven column stacks with fixed-width row-major grids, consistent preview tiles and bounded internal scrolling for both catalogues.",
     "Style selection persists independently from the active colour theme.",
     "Applied style tokens to native egui controls, panels, cards, navigation, badges and preview components.",
     "Rebuilt Getting Started with an animated native canvas, guided multi-step tour, direct actions and live theme/style personalisation.",
     "Preserved the v0.2.0 theme catalogue, scan roots, snapshots and scanner behaviour.",
    ]},
    ReleaseEntry {version:"0.2.0-beta.1",title:"25-THEME SYSTEM & GUIDED WELCOME",subtitle:"A complete appearance catalogue and first-run introduction",summary:"Introduces 25 independent light and dark themes, a responsive preview gallery, persistent appearance preferences and a guided first-run welcome page that can be reopened later.",changes:&[
     "Added 25 named palettes spanning dark, light, neutral, technical, natural, archival and high-contrast visual directions.",
     "Added a responsive multi-column theme gallery with bounded cards, palette swatches and live selection in Settings.",
     "Saved the selected theme in local configuration and retained compatibility with earlier configuration files.",
     "Applied semantic theme colours across navigation, panels, cards, status states, project details, tags, dialogs and data visualisations.",
     "Adjusted semantic accent text and chart series dynamically to meet contrast floors on light and dark surfaces.",
     "Added catalogue, JSON round-trip, legacy-configuration, accent-contrast and text-contrast regression tests.",
     "Added a first-launch welcome guide covering scan roots, project discovery, metrics, read-only behaviour and local data; the guide remains available from Getting Started.",
     "Preserved the existing dashboard composition, scanner behaviour and scan snapshot schema.",
    ]},
    ReleaseEntry {version:"0.1.9",title:"PARALLEL TRAVERSAL REFINEMENT",
        subtitle: "Lower-contention file inventory collection",
        summary: "Improves large-folder traversal throughput by buffering file metadata per walker worker and merging entries into the shared inventory in bounded batches.",
        changes: &[
            "Collect discovered file metadata in worker-local batches of 256 entries instead of locking the shared inventory once per file.",
            "Flush each worker's final partial batch when traversal ends, including early worker exit after cancellation.",
            "Preserve the existing project grouping, file ownership, filtering, analysis and snapshot results.",
            "Add regression coverage proving full batches and final partial batches are retained exactly once.",
        ],
    },
    ReleaseEntry {
        version: "0.1.8",
        title: "CANCELLABLE SCAN ENGINE",
        subtitle: "Bounded analysis and deterministic project ordering",
        summary: "Refines scan responsiveness and repeatability by analysing source files in bounded batches, checking cancellation between batches, and reporting progress within large projects.",
        changes: &[
            "Split Tokei project analysis into bounded batches constrained by both file count and total input size.",
            "Check cancellation between batches and while extracting dependency and technology evidence so large projects respond more promptly to Stop.",
            "Report source-file analysis progress for projects that exceed one batch.",
            "Make same-name project ordering deterministic by using the project path as a stable tie-breaker.",
            "Added regression coverage for cancellation boundaries, batched statistics and stable catalogue ordering.",
        ],
    },
    ReleaseEntry {
        version: "0.1.7",
        title: "LANGUAGE & FRAMEWORK INTELLIGENCE",
        subtitle: "Current development build",
        summary: "ProjectAtlas now extracts direct dependency declarations and identifies frameworks, runtimes and tools from exact package coordinates or dedicated configuration evidence.",
        changes: &[
            "Added structured direct-dependency inventory for npm/Yarn, Cargo, Python/uv and Pipfile, Go modules, Gradle, Maven POM, .NET project files and Dart pubspec manifests.",
            "Distinguished runtime, development, peer, optional, build, test, indirect and plugin dependency groups where the manifest provides that information.",
            "Replaced raw manifest substring matching with an evidence-based technology registry using exact dependency identifiers and dedicated configuration files.",
            "Added technology categories, declaration/configuration confidence and human-readable evidence to project profiles.",
            "Expanded catalogue search and CSV export to include technologies and dependency declarations.",
            "Added fixture tests for dependency parsers, version requirements, dependency groups, exact-match false-positive prevention and configuration evidence.",
            "Incremented snapshot schema to 8 so earlier snapshots are re-analysed once with dependency and technology intelligence.",
        ],
    },
    ReleaseEntry {
        version: "0.1.6",
        title: "PROJECT DISCOVERY ENGINE",
        subtitle: "Workspace-aware project catalogue",
        summary: "ProjectAtlas recognises declared workspaces and members, improves project classification, and explains the evidence behind manifestless project discovery.",
        changes: &[
            "Added workspace and member detection for Cargo, npm/Yarn package.json workspaces, pnpm, Go workspaces, Gradle multi-project builds, .NET solutions and Python/uv workspaces.",
            "Recorded workspace roots, declared member projects and human-readable discovery reasons without changing nearest-project file ownership.",
            "Improved application/library/tooling classification for Rust, JavaScript/TypeScript, Python, .NET and Gradle projects.",
            "Added heuristic discovery for manifestless projects and partitioned loose source files into bounded directory collections.",
            "Incremented snapshot schema to 7 for workspace and discovery metadata.",
        ],
    },
    ReleaseEntry {
        version: "0.1.5",
        title: "PROJECT CATALOGUE & RELEASE PACKAGING",
        subtitle: "Search, sorting and downloadable releases",
        summary: "Improved the project catalogue and introduced automated Windows and source-code release downloads.",
        changes: &[
            "Added catalogue search across project names, paths, languages, frameworks and manifest evidence.",
            "Added sorting by name, code lines, file count, source size, dominant language and recent modification.",
            "Expanded project profiles and added Open Folder and Copy Path actions.",
            "Added automated Windows release packaging with executable, source ZIP and SHA-256 checksums.",
        ],
    },
    ReleaseEntry {
        version: "0.1.4",
        title: "SCAN DIAGNOSTICS & PROJECT INFORMATION",
        subtitle: "About and release-history pages",
        summary: "Added in-app project information and diagnostic visibility.",
        changes: &[
            "Added scan-phase timings for directory traversal, project grouping and project analysis/cache reuse.",
            "Added an About page with project credits, direct dependency list, upstream links and licence information.",
            "Added the What's New page with in-app release history.",
        ],
    },
    ReleaseEntry {
        version: "0.1.3.4",
        title: "SCANNER STABILISATION",
        subtitle: "Regression coverage and counting consistency",
        summary: "Strengthened the scanner's correctness checks and made file-exclusion statistics more informative.",
        changes: &[
            "Separated extension-filtered files from oversized recognised analysis inputs.",
            "Recalculated workspace file, byte and code-line totals from the final project catalogue.",
            "Added regression tests for supported and excluded extensions, repeat-scan cache reuse, nested projects and loose-source collections.",
            "Preserved compatibility with existing schema-5 snapshots while introducing schema 6.",
        ],
    },
    ReleaseEntry {
        version: "0.1.3.3",
        title: "PRE-ANALYSIS FILE FILTERING",
        subtitle: "Cleaner source statistics",
        summary: "Added an explicit filtering boundary before file metadata collection and Tokei analysis.",
        changes: &[
            "Excluded subtitles, media, documents, archives, fonts, generic text/log files and other non-source assets.",
            "Retained source, web/markup, configuration and Markdown inputs, with filename-only handling for requirements.txt.",
            "Added a visible exclusion count and migrated cached analysis to the new file policy.",
        ],
    },
    ReleaseEntry {
        version: "0.1.3.2",
        title: "OVERVIEW USABILITY & SOURCE FILE SPOTLIGHT",
        subtitle: "Workspace visibility",
        summary: "Improved long-page navigation and added a file-level view of the largest source files.",
        changes: &[
            "Made page content vertically scrollable while keeping the header and status strip visible.",
            "Added a workspace-wide Largest Source Files ranking based on Tokei code lines.",
            "Retained bounded top-file reports per project for predictable snapshot size.",
        ],
    },
    ReleaseEntry {
        version: "0.1.3.1",
        title: "SCANNER PERFORMANCE",
        subtitle: "Parallelism and incremental reuse",
        summary: "Improved the first performance foundation for larger development folders.",
        changes: &[
            "Used parallel filesystem traversal and parallel project-level language analysis.",
            "Reused unchanged project analysis using file-path and metadata fingerprints.",
            "Reduced repeated metadata work and excluded known dependency and SDK caches.",
        ],
    },
];


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_release_is_the_first_whats_new_entry() {
        assert_eq!(RELEASE_HISTORY.first().map(|release| release.version), Some(APP_VERSION));
    }

    #[test]
    fn direct_dependencies_have_versions_and_upstream_links() {
        assert_eq!(DIRECT_DEPENDENCIES.len(), 9);
        assert!(DIRECT_DEPENDENCIES.iter().any(|dependency| {
            dependency.name == "fontique"
                && dependency.version == "0.13.0"
                && dependency.url == "https://crates.io/crates/fontique"
        }));
        for dependency in DIRECT_DEPENDENCIES {
            assert!(!dependency.name.trim().is_empty());
            assert!(!dependency.version.trim().is_empty());
            assert!(!dependency.purpose.trim().is_empty());
            assert!(dependency.url.starts_with("https://crates.io/crates/"));
        }
    }
}
