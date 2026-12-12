use serde::{Deserialize, Serialize};
use crate::themes::ThemeId;
use crate::styles::StyleId;
use crate::typography::TypographyConfig;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanRoot {
    pub path: PathBuf,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    pub roots: Vec<ScanRoot>,
    #[serde(default)]
    pub theme: ThemeId,
    #[serde(default)]
    pub style: StyleId,
    /// Whether the initial welcome guide has been completed. Older configs default to false.
    #[serde(default)]
    pub welcome_completed: bool,
    /// Typography preferences and locally selected system font families.
    #[serde(default)]
    pub typography: TypographyConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LanguageStat {
    pub name: String,
    pub files: usize,
    pub code_lines: usize,
    pub comment_lines: usize,
    pub blank_lines: usize,
    pub bytes: u64,
    pub projects_using: usize,
    pub projects_dominant: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileCodeStat {
    pub path: PathBuf,
    pub language: String,
    pub code_lines: usize,
    pub total_lines: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyInfo {
    pub name: String,
    pub version_requirement: Option<String>,
    pub ecosystem: String,
    pub group: String,
    pub manifest: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechnologyInfo {
    pub name: String,
    pub category: String,
    /// "Declared" when found in a dependency manifest, or "Configured" when
    /// identified by a dedicated project configuration file.
    pub confidence: String,
    /// Human-readable evidence that supports this technology identification.
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub name: String,
    pub path: PathBuf,
    pub kind: String,
    pub markers: Vec<String>,
    /// Human-readable evidence used to identify this project.
    #[serde(default)]
    pub discovery_reasons: Vec<String>,
    /// True when this directory declares one or more member projects.
    #[serde(default)]
    pub is_workspace: bool,
    /// Workspace containing this project, when it was explicitly declared as a member.
    #[serde(default)]
    pub workspace_root: Option<PathBuf>,
    /// Member project directories declared by this workspace.
    #[serde(default)]
    pub workspace_members: Vec<PathBuf>,
    pub frameworks: Vec<String>,
    /// Direct package declarations found in bounded project manifests.
    #[serde(default)]
    pub dependencies: Vec<DependencyInfo>,
    /// Frameworks, runtimes and tools supported by explicit manifest/config evidence.
    #[serde(default)]
    pub technologies: Vec<TechnologyInfo>,
    pub is_git: bool,
    pub git_root: Option<PathBuf>,
    pub is_collection: bool,
    pub files: usize,
    pub total_bytes: u64,
    pub code_lines: usize,
    pub dominant_language: Option<String>,
    pub languages: Vec<LanguageStat>,
    /// Highest-code-line source files within this project, retained for the workspace spotlight.
    #[serde(default)]
    pub largest_files: Vec<FileCodeStat>,
    pub last_modified_unix: Option<u64>,
    /// Stable metadata fingerprint used to reuse unchanged project analysis.
    #[serde(default)]
    pub scan_fingerprint: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanSnapshot {
    #[serde(default)]
    pub schema_version: u32,
    pub scanned_at_unix: u64,
    pub scanned_roots: Vec<PathBuf>,
    pub projects: Vec<ProjectInfo>,
    pub languages: Vec<LanguageStat>,
    pub total_files: usize,
    pub total_bytes: u64,
    pub total_code_lines: usize,
    pub repositories: usize,
    pub framework_counts: Vec<(String, usize)>,
    pub errors: Vec<String>,
    /// Total scan wall-clock duration in milliseconds.
    #[serde(default)]
    pub scan_duration_ms: u64,
    /// Time spent walking selected directory trees, in milliseconds.
    #[serde(default)]
    pub traversal_duration_ms: u64,
    /// Time spent assigning files to detected projects and building the project catalogue.
    #[serde(default)]
    pub project_grouping_duration_ms: u64,
    /// Time spent analysing project files with Tokei and reusing cached project results.
    #[serde(default)]
    pub analysis_duration_ms: u64,
    /// Version of the scan diagnostics fields populated by this snapshot.
    #[serde(default)]
    pub diagnostics_version: u32,
    /// Number of filesystem entries visited during traversal.
    #[serde(default)]
    pub entries_visited: usize,
    /// Files rejected by the extension/category filter before metadata collection.
    #[serde(default)]
    pub prefiltered_files: usize,
    /// Recognised analysis inputs skipped because they exceed the per-file analysis limit.
    #[serde(default)]
    pub oversized_files: usize,
    /// Combined exclusion total retained for backward-compatible snapshots and exports.
    #[serde(default)]
    pub excluded_files: usize,
    /// Source-like files outside recognised project roots (not included in project totals).
    #[serde(default)]
    pub unassigned_files: usize,
    /// Number of unchanged projects reused from the previous snapshot.
    #[serde(default)]
    pub cache_hits: usize,
    /// Maximum worker threads used by traversal and analysis.
    #[serde(default)]
    pub worker_threads: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Projects,
    Languages,
    Frameworks,
    Repositories,
    Settings,
    Typography,
    Welcome,
    WhatsNew,
    About,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Projects => "Projects",
            Self::Languages => "Languages",
            Self::Frameworks => "Frameworks",
            Self::Repositories => "Repositories",
            Self::Settings => "Scan settings",
            Self::Typography => "Typography Studio",
            Self::Welcome => "Getting Started",
            Self::WhatsNew => "What's New",
            Self::About => "About ProjectAtlas",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Overview => "A live map of your development ecosystem.",
            Self::Projects => "Every discovered application, workspace and script collection.",
            Self::Languages => "Language presence, code volume and dominant-language rankings.",
            Self::Frameworks => "Frameworks and tools identified from project manifests.",
            Self::Repositories => "Git repositories found inside your scan roots.",
            Self::Settings => "Choose the folders ProjectAtlas is allowed to inspect.",
            Self::Typography => "A role-based type system for every part of ProjectAtlas.",
            Self::Welcome => "A guided introduction to scanning and understanding your workspace.",
            Self::WhatsNew => "Release history, improvements and fixes.",
            Self::About => "Project details, credits, dependencies and licensing.",
        }
    }
}

#[cfg(test)]
mod app_config_tests {
    use super::*;

    #[test]
    fn legacy_config_defaults_theme_and_welcome_state_without_losing_roots() {
        let config: AppConfig = serde_json::from_str(
            r#"{"roots":[{"path":"D:/Development","enabled":true}]}"#,
        ).unwrap();
        assert_eq!(config.theme, ThemeId::CarbonNight);
        assert_eq!(config.style, StyleId::ClassicDesktop);
        assert_eq!(config.typography.body_family, "Manrope");
        assert_eq!(config.typography.code_family, "Cascadia Code");
        assert!(!config.welcome_completed);
        assert_eq!(config.roots.len(), 1);
        assert!(config.roots[0].enabled);
    }

    #[test]
    fn theme_choice_and_welcome_completion_persist() {
        let config = AppConfig {
            roots: Vec::new(),
            theme: ThemeId::HighContrastLight,
            style: StyleId::TactileButtons,
            welcome_completed: true,
            typography: TypographyConfig {
                display_family: "Apparat".to_owned(),
                body_family: "Manrope".to_owned(),
                metrics_family: "Bahnschrift".to_owned(),
                scale: 1.1,
                ..TypographyConfig::default()
            },
        };
        let json = serde_json::to_string(&config).unwrap();
        let restored: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.theme, ThemeId::HighContrastLight);
        assert_eq!(restored.style, StyleId::TactileButtons);
        assert_eq!(restored.typography.display_family, "Apparat");
        assert_eq!(restored.typography.body_family, "Manrope");
        assert_eq!(restored.typography.scale, 1.1);
        assert!(restored.welcome_completed);
    }
}
