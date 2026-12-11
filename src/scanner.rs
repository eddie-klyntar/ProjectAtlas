use crate::models::{DependencyInfo, FileCodeStat, LanguageStat, ProjectInfo, ScanSnapshot, TechnologyInfo};
use ignore::{DirEntry, WalkBuilder, WalkState};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering}};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use rayon::prelude::*;
use tokei::{Config, LanguageType, Languages};

#[derive(Debug)]
pub enum ScanEvent {
    Progress(String),
    Complete(Result<ScanSnapshot, String>),
}

#[derive(Debug, Clone)]
struct FileEntry {
    path: PathBuf,
    size: u64,
    modified_unix: Option<u64>,
    modified_nanos: Option<u128>,
    /// False for metadata-only project markers (for example requirements.txt).
    /// Such files affect project identity but are never passed to Tokei.
    analysis_eligible: bool,
}

#[derive(Debug, Clone, Default)]
struct ProjectCandidate {
    markers: BTreeSet<String>,
    discovery_reasons: BTreeSet<String>,
    is_workspace: bool,
    workspace_root: Option<PathBuf>,
    workspace_members: BTreeSet<PathBuf>,
}

#[derive(Debug, Clone)]
struct WorkspaceDeclaration {
    root: PathBuf,
    ecosystem: &'static str,
    members: Vec<String>,
    excludes: Vec<String>,
    member_paths: Vec<PathBuf>,
}

const SKIP_DIRS: &[&str] = &[
    // Version control, dependency stores and generated build output.
    ".git", ".hg", ".svn", "node_modules", "target", "dist", "build", "out",
    ".venv", "venv", "__pycache__", ".idea", ".vs", "bin", "obj", ".gradle",
    ".dart_tool", ".next", ".nuxt", ".turbo", ".cache", "vendor", "pods",
    "deriveddata", ".pytest_cache", ".mypy_cache", ".ruff_cache", "coverage",
    "site-packages", "bower_components", ".parcel-cache", ".svelte-kit",
    ".cargo", ".rustup", ".npm", ".pnpm-store", ".yarn", ".nuget", ".m2",
    ".tox", ".nox", ".stack-work", ".terraform", ".serverless", ".angular",
    // Explicit SDK / language-module caches discovered in broad-drive inventories.
    "phase0cache", "typewriter-phase0cache", "go-modules", "gomodcache", "go-build",
    // IDE distributions and their bundled source stubs are not user workspaces.
    "pycharm", "intellij", "intellij idea", "jetbrains toolbox",
    // Windows/system locations and common non-development bulk directories.
    "system volume information", "$recycle.bin", "windows", "program files",
    "program files (x86)", "programdata", "appdata", "steamapps", "epic games",
];

// Avoid loading giant generated or bundled files into the language analyser.
const MAX_ANALYSED_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_SHEBANG_PROBE_BYTES: u64 = 256 * 1024;
const PROGRESS_EVERY_ENTRIES: usize = 5_000;
const MAX_LOOSE_COLLECTION_FILES: usize = 5_000;
const MAX_LARGEST_FILES_PER_PROJECT: usize = 12;
const SNAPSHOT_SCHEMA_VERSION: u32 = 8;

pub fn scan_roots(
    roots: Vec<PathBuf>,
    previous: Option<ScanSnapshot>,
    tx: &Sender<ScanEvent>,
    cancel: Arc<AtomicBool>,
) -> Result<ScanSnapshot, String> {
    let started = Instant::now();
    let roots = normalize_roots(roots);
    if roots.is_empty() {
        return Err("Add at least one existing folder before scanning.".to_owned());
    }

    // Reuse per-project Tokei results when the filtered project file set and file
    // metadata fingerprint and discovery relationships are unchanged. Schema 8 adds
    // structured dependency and technology intelligence, so earlier snapshots rebuild once.
    let previous_schema_version = previous.as_ref().map(|snapshot| snapshot.schema_version).unwrap_or(0);
    let previous_by_path: HashMap<PathBuf, ProjectInfo> = previous
        .map(|snapshot| snapshot.projects.into_iter().map(|project| (project.path.clone(), project)).collect())
        .unwrap_or_default();

    let worker_count = std::thread::available_parallelism()
        .map(|count| count.get().clamp(1, 12))
        .unwrap_or(4);
    let analysis_pool = rayon::ThreadPoolBuilder::new()
        .num_threads(worker_count)
        .build()
        .map_err(|error| format!("Could not create the analysis worker pool: {error}"))?;

    let mut snapshot = ScanSnapshot {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        scanned_at_unix: now_unix(),
        scanned_roots: roots.clone(),
        worker_threads: worker_count,
        diagnostics_version: 1,
        ..ScanSnapshot::default()
    };
    let mut unique_git_roots = std::collections::HashSet::<PathBuf>::new();
    let total_roots = roots.len();

    for (root_index, root) in roots.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Scan cancelled by user.".to_owned());
        }
        let root_label = root.file_name().and_then(|s| s.to_str())
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| root.display().to_string());
        let _ = tx.send(ScanEvent::Progress(format!(
            "Preparing {root_label} · root {}/{} · {worker_count} CPU workers",
            root_index + 1,
            total_roots
        )));

        if !root.is_dir() {
            snapshot.errors.push(format!("{} is not an accessible directory.", root.display()));
            continue;
        }

        let collected_files = Arc::new(Mutex::new(Vec::<FileEntry>::new()));
        let collected_candidates = Arc::new(Mutex::new(BTreeMap::<PathBuf, ProjectCandidate>::new()));
        let collected_errors = Arc::new(Mutex::new(Vec::<String>::new()));
        let visited_entries = Arc::new(AtomicUsize::new(0));
        let selected_files = Arc::new(AtomicUsize::new(0));
        let prefiltered_files = Arc::new(AtomicUsize::new(0));
        let oversized_files = Arc::new(AtomicUsize::new(0));

        let traversal_started = Instant::now();
        let mut walker_builder = WalkBuilder::new(root);
        walker_builder
            .threads(worker_count)
            // Do not set WalkBuilder::max_filesize here: we need to see the path
            // and metadata for oversized source candidates so they can be counted
            // separately from extension-filtered files, while never opening contents.
            .hidden(false)
            .git_ignore(true)
            .git_global(true)
            .git_exclude(true)
            .follow_links(false)
            .same_file_system(true)
            .filter_entry(|entry| should_visit(entry));

        let files_shared = Arc::clone(&collected_files);
        let candidates_shared = Arc::clone(&collected_candidates);
        let errors_shared = Arc::clone(&collected_errors);
        let visited_shared = Arc::clone(&visited_entries);
        let selected_shared = Arc::clone(&selected_files);
        let prefiltered_shared = Arc::clone(&prefiltered_files);
        let oversized_shared = Arc::clone(&oversized_files);
        let cancel_shared = Arc::clone(&cancel);
        let progress_sender = tx.clone();
        let root_for_progress = root_label.clone();

        walker_builder.build_parallel().run(|| {
            let files = Arc::clone(&files_shared);
            let candidates = Arc::clone(&candidates_shared);
            let errors = Arc::clone(&errors_shared);
            let visited = Arc::clone(&visited_shared);
            let selected = Arc::clone(&selected_shared);
            let prefiltered = Arc::clone(&prefiltered_shared);
            let oversized = Arc::clone(&oversized_shared);
            let cancel = Arc::clone(&cancel_shared);
            let sender = progress_sender.clone();
            let label = root_for_progress.clone();
            let root_index = root_index + 1;
            let total_roots = total_roots;

            Box::new(move |item| {
                if cancel.load(Ordering::Relaxed) {
                    return WalkState::Quit;
                }
                let entry = match item {
                    Ok(entry) => entry,
                    Err(error) => {
                        if let Ok(mut list) = errors.lock() {
                            list.push(error.to_string());
                        }
                        return WalkState::Continue;
                    }
                };

                let visited_now = visited.fetch_add(1, Ordering::Relaxed) + 1;
                if visited_now % PROGRESS_EVERY_ENTRIES == 0 {
                    let indexed = selected.load(Ordering::Relaxed);
                    let _ = sender.send(ScanEvent::Progress(format!(
                        "{label} · {visited_now} entries checked · {indexed} source/manifest inputs queued · root {root_index}/{total_roots}"
                    )));
                }

                if !entry.file_type().map(|kind| kind.is_file()).unwrap_or(false) {
                    return WalkState::Continue;
                }

                let path = entry.path();
                let static_web_entry = path.file_name()
                    .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("index.html"))
                    && looks_like_static_web_project(path, root);
                let marker = marker_for_file(path).or_else(|| {
                    if static_web_entry {
                        Some("HTML entry point".to_owned())
                    } else {
                        None
                    }
                });

                // Reject known non-source formats before requesting file metadata or
                // handing any path to Tokei. requirements.txt is a special case:
                // its filename can identify a Python project, but its contents are
                // deliberately not read or counted as source.
                let metadata_only_manifest = is_metadata_only_manifest(path);
                if is_pre_analysis_excluded(path) && !metadata_only_manifest {
                    prefiltered.fetch_add(1, Ordering::Relaxed);
                    return WalkState::Continue;
                }

                let extension_or_name_match = !metadata_only_manifest && is_tokei_extension_or_name(path);
                if marker.is_none() && !extension_or_name_match && path.extension().is_some() {
                    return WalkState::Continue;
                }
                let Ok(metadata) = entry.metadata() else {
                    return WalkState::Continue;
                };
                let size = metadata.len();

                let language_file = extension_or_name_match ||
                    (path.extension().is_none() && size <= MAX_SHEBANG_PROBE_BYTES
                        && LanguageType::from_shebang(path).is_some());
                if marker.is_none() && !language_file {
                    return WalkState::Continue;
                }

                let analysis_eligible = !metadata_only_manifest
                    && language_file
                    && size <= MAX_ANALYSED_FILE_BYTES;
                if language_file && size > MAX_ANALYSED_FILE_BYTES {
                    oversized.fetch_add(1, Ordering::Relaxed);
                    // A large ordinary source file cannot contribute to project
                    // analysis. Keep an oversized recognised manifest as a
                    // filename-only project marker, but do not create a loose
                    // project from a lone oversized source file.
                    if marker.is_none() {
                        return WalkState::Continue;
                    }
                }

                let file_path = path.to_path_buf();
                let modified_time = metadata.modified().ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
                let modified_unix = modified_time.map(|duration| duration.as_secs());
                // Keep sub-second precision for cache invalidation. Windows file
                // timestamps are finer than whole seconds, and two edits can occur
                // within the same second.
                let modified_nanos = modified_time.map(|duration| duration.as_nanos());
                if let Ok(mut list) = files.lock() {
                    list.push(FileEntry {
                        path: file_path.clone(),
                        size,
                        modified_unix,
                        modified_nanos,
                        analysis_eligible,
                    });
                }
                if let Some(marker_name) = marker {
                    if let Some(parent) = file_path.parent() {
                        if let Ok(mut map) = candidates.lock() {
                            let candidate = map.entry(parent.to_path_buf()).or_default();
                            candidate.markers.insert(marker_name.clone());
                            let file_name = file_path.file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or("project marker");
                            candidate.discovery_reasons.insert(format!("Manifest or project marker: {file_name}"));
                            if static_web_entry {
                                candidate.discovery_reasons.insert("Heuristic evidence: index.html with companion web assets".to_owned());
                            }
                        }
                    }
                }
                selected.fetch_add(1, Ordering::Relaxed);
                WalkState::Continue
            })
        });

        snapshot.traversal_duration_ms = snapshot.traversal_duration_ms.saturating_add(
            traversal_started.elapsed().as_millis().min(u64::MAX as u128) as u64
        );

        if cancel.load(Ordering::Relaxed) {
            return Err("Scan cancelled by user.".to_owned());
        }

        let grouping_started = Instant::now();
        let files = collected_files.lock()
            .map(|mut files| std::mem::take(&mut *files))
            .unwrap_or_default();
        let candidates = collected_candidates.lock()
            .map(|mut candidates| std::mem::take(&mut *candidates))
            .unwrap_or_default();
        let errors = collected_errors.lock()
            .map(|mut errors| std::mem::take(&mut *errors))
            .unwrap_or_default();
        snapshot.errors.extend(errors.into_iter().map(|error| format!("{}: {error}", root.display())));
        snapshot.entries_visited = snapshot.entries_visited.saturating_add(visited_entries.load(Ordering::Relaxed));
        let root_prefiltered = prefiltered_files.load(Ordering::Relaxed);
        let root_oversized = oversized_files.load(Ordering::Relaxed);
        snapshot.prefiltered_files = snapshot.prefiltered_files.saturating_add(root_prefiltered);
        snapshot.oversized_files = snapshot.oversized_files.saturating_add(root_oversized);
        snapshot.excluded_files = snapshot.excluded_files
            .saturating_add(root_prefiltered)
            .saturating_add(root_oversized);

        let mut candidates = candidates;
        discover_heuristic_candidates(root, &files, &mut candidates);
        apply_workspace_relationships(&files, &mut candidates);

        let mut grouped = HashMap::<PathBuf, Vec<FileEntry>>::new();
        let mut loose_files = Vec::<FileEntry>::new();
        for file in files {
            let mut ancestor = file.path.parent();
            let mut owner = None;
            while let Some(directory) = ancestor {
                if candidates.contains_key(directory) {
                    owner = Some(directory.to_path_buf());
                    break;
                }
                if directory == root { break; }
                ancestor = directory.parent();
            }
            if let Some(project_root) = owner {
                grouped.entry(project_root).or_default().push(file);
            } else {
                loose_files.push(file);
            }
        }

        if is_drive_root_path(root) {
            // Never collapse a whole-drive scan into a synthetic root collection.
            snapshot.unassigned_files = snapshot.unassigned_files.saturating_add(loose_files.len());
        } else {
            // Keep loose files in predictable, bounded collections. Files directly
            // below the scan root form one root collection; files under a first-level
            // directory are collected separately under that directory. A docs/assets
            // folder with no primary source code is not turned into a project.
            let mut loose_groups = BTreeMap::<PathBuf, Vec<FileEntry>>::new();
            for file in loose_files {
                let relative = file.path.strip_prefix(root).unwrap_or(&file.path);
                let mut components = relative.components();
                let first = components.next();
                let has_child = components.next().is_some();
                let group_root = match (first, has_child) {
                    (Some(std::path::Component::Normal(name)), true) => root.join(name),
                    _ => root.clone(),
                };
                loose_groups.entry(group_root).or_default().push(file);
            }

            for (collection_root, collection_files) in loose_groups {
                let has_primary_source = collection_files.iter()
                    .any(|file| file.analysis_eligible && is_primary_source_path(&file.path));
                if !has_primary_source || collection_files.len() > MAX_LOOSE_COLLECTION_FILES {
                    snapshot.unassigned_files = snapshot.unassigned_files.saturating_add(collection_files.len());
                    continue;
                }

                let candidate = candidates.entry(collection_root.clone()).or_default();
                candidate.markers.insert("Loose source files".to_owned());
                candidate.discovery_reasons.insert(
                    "Grouped as a loose source collection at the first-level directory boundary".to_owned()
                );
                grouped.entry(collection_root).or_default().extend(collection_files);
            }
        }

        // Move each project's file list into its analysis job rather than cloning it.
        // This keeps peak memory bounded on large inventories.
        let candidate_items: Vec<(PathBuf, ProjectCandidate, Vec<FileEntry>)> = candidates
            .into_iter()
            .map(|(project_path, candidate)| {
                let assigned_files = grouped.remove(&project_path).unwrap_or_default();
                (project_path, candidate, assigned_files)
            })
            .collect();
        snapshot.project_grouping_duration_ms = snapshot.project_grouping_duration_ms.saturating_add(
            grouping_started.elapsed().as_millis().min(u64::MAX as u128) as u64
        );
        let candidate_count = candidate_items.len();
        let completed_projects = AtomicUsize::new(0);
        let reused_projects = AtomicUsize::new(0);
        let progress_sender = tx.clone();
        let root_label_for_analysis = root_label.clone();
        let root_number = root_index + 1;

        let analysis_started = Instant::now();
        let projects_for_root: Vec<ProjectInfo> = analysis_pool.install(|| {
            candidate_items.into_par_iter().filter_map(|(project_path, candidate, assigned_files)| {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                let is_collection = candidate.markers.contains("Loose source files");
                if is_collection && assigned_files.is_empty() {
                    return None;
                }

                let marker_vec: Vec<String> = candidate.markers.iter().cloned().collect();
                let discovery_reasons: Vec<String> = candidate.discovery_reasons.iter().cloned().collect();
                let workspace_members: Vec<PathBuf> = candidate.workspace_members.iter().cloned().collect();
                let fingerprint = fingerprint_project(
                    &assigned_files,
                    &marker_vec,
                    &discovery_reasons,
                    candidate.is_workspace,
                    candidate.workspace_root.as_ref(),
                    &workspace_members,
                );
                let git_root = find_git_root(&project_path);
                let is_git = git_root.is_some();

                if previous_schema_version >= SNAPSHOT_SCHEMA_VERSION {
                    if let Some(previous) = previous_by_path.get(&project_path) {
                    if previous.scan_fingerprint != 0
                        && previous.scan_fingerprint == fingerprint
                        && previous.markers == marker_vec
                    {
                        reused_projects.fetch_add(1, Ordering::Relaxed);
                        let mut reused = previous.clone();
                        reused.is_git = is_git;
                        reused.git_root = git_root;
                        reused.scan_fingerprint = fingerprint;
                        let done = completed_projects.fetch_add(1, Ordering::Relaxed) + 1;
                        if done == 1 || done % 10 == 0 || done == candidate_count {
                            let hits = reused_projects.load(Ordering::Relaxed);
                            let _ = progress_sender.send(ScanEvent::Progress(format!(
                                "{root_label_for_analysis} · analysed {done}/{candidate_count} projects · {hits} reused from cache · root {root_number}/{total_roots}"
                            )));
                        }
                        return Some(reused);
                    }
                    }
                }

                let name = if is_collection {
                    format!("Loose files · {}", project_path.file_name().and_then(|name| name.to_str()).unwrap_or(&root_label_for_analysis))
                } else {
                    project_path.file_name().and_then(|s| s.to_str()).unwrap_or("Project").to_owned()
                };
                let kind = classify_project(&project_path, &marker_vec, &candidate, is_collection, &assigned_files);
                let (dependencies, technologies) = analyse_technology_inventory(&assigned_files);
                let frameworks = technologies.iter().map(|technology| technology.name.clone()).collect();
                let (stats, largest_files) = analyse_project_files(&assigned_files);
                let latest_modified = assigned_files.iter().filter_map(|file| file.modified_unix).max();
                let project_bytes = assigned_files.iter()
                    .filter(|file| file.analysis_eligible)
                    .map(|file| file.size)
                    .fold(0u64, u64::saturating_add);
                let project_files = assigned_files.iter()
                    .filter(|file| file.analysis_eligible)
                    .count();
                let source_code_lines = stats.iter()
                    .filter(|language| is_primary_language(&language.name))
                    .map(|language| language.code_lines)
                    .fold(0usize, usize::saturating_add);
                let dominant_language = stats.iter()
                    .filter(|language| is_primary_language(&language.name) && language.code_lines > 0)
                    .max_by_key(|language| language.code_lines)
                    .map(|language| language.name.clone());

                let project = ProjectInfo {
                    name,
                    path: project_path,
                    kind,
                    markers: marker_vec,
                    discovery_reasons,
                    is_workspace: candidate.is_workspace,
                    workspace_root: candidate.workspace_root,
                    workspace_members,
                    frameworks,
                    dependencies,
                    technologies,
                    is_git,
                    git_root,
                    is_collection,
                    files: project_files,
                    total_bytes: project_bytes,
                    code_lines: source_code_lines,
                    dominant_language,
                    languages: stats,
                    largest_files,
                    last_modified_unix: latest_modified,
                    scan_fingerprint: fingerprint,
                };
                let done = completed_projects.fetch_add(1, Ordering::Relaxed) + 1;
                if done == 1 || done % 10 == 0 || done == candidate_count {
                    let hits = reused_projects.load(Ordering::Relaxed);
                    let _ = progress_sender.send(ScanEvent::Progress(format!(
                        "{root_label_for_analysis} · analysed {done}/{candidate_count} projects · {hits} reused from cache · root {root_number}/{total_roots}"
                    )));
                }
                Some(project)
            }).collect()
        });
        snapshot.analysis_duration_ms = snapshot.analysis_duration_ms.saturating_add(
            analysis_started.elapsed().as_millis().min(u64::MAX as u128) as u64
        );

        if cancel.load(Ordering::Relaxed) {
            return Err("Scan cancelled by user.".to_owned());
        }

        snapshot.cache_hits = snapshot.cache_hits.saturating_add(reused_projects.load(Ordering::Relaxed));
        for project in projects_for_root {
            if let Some(repository_root) = &project.git_root {
                unique_git_roots.insert(repository_root.clone());
            }
            snapshot.projects.push(project);
        }

        let visited = visited_entries.load(Ordering::Relaxed);
        let indexed = selected_files.load(Ordering::Relaxed);
        let _ = tx.send(ScanEvent::Progress(format!(
            "Finished {root_label} · {visited} entries checked · {indexed} source files queued · {reused} project results reused",
            reused = reused_projects.load(Ordering::Relaxed)
        )));
    }

    snapshot.repositories = unique_git_roots.len();
    snapshot.projects.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    // Derive workspace totals from the final project catalogue. This keeps the
    // overview and exported snapshot consistent with the projects actually stored.
    snapshot.total_files = snapshot.projects.iter()
        .map(|project| project.files)
        .fold(0usize, usize::saturating_add);
    snapshot.total_bytes = snapshot.projects.iter()
        .map(|project| project.total_bytes)
        .fold(0u64, u64::saturating_add);
    snapshot.total_code_lines = snapshot.projects.iter()
        .map(|project| project.code_lines)
        .fold(0usize, usize::saturating_add);

    snapshot.languages = aggregate_languages(&snapshot.projects);
    snapshot.framework_counts = aggregate_frameworks(&snapshot.projects);
    snapshot.scan_duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
    let _ = tx.send(ScanEvent::Progress(format!(
        "Scan finished in {:.1}s · {} projects · {} unchanged projects reused · {} extension-filtered · {} oversized analysis inputs skipped · {} CPU workers",
        snapshot.scan_duration_ms as f64 / 1000.0,
        snapshot.projects.len(),
        snapshot.cache_hits,
        snapshot.prefiltered_files,
        snapshot.oversized_files,
        snapshot.worker_threads
    )));
    Ok(snapshot)
}


fn read_small_manifest(path: &Path, max_bytes: u64) -> Option<String> {
    let metadata = fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > max_bytes {
        return None;
    }
    fs::read_to_string(path).ok()
}

fn nearest_candidate_ancestor(path: &Path, root: &Path, candidates: &BTreeMap<PathBuf, ProjectCandidate>) -> Option<PathBuf> {
    let mut ancestor = path.parent();
    while let Some(directory) = ancestor {
        if candidates.contains_key(directory) {
            return Some(directory.to_path_buf());
        }
        if directory == root { break; }
        ancestor = directory.parent();
    }
    None
}

fn heuristic_entrypoint(path: &Path) -> Option<(&'static str, PathBuf)> {
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    let reason = match name.as_str() {
        "main.py" => "Python entry point: main.py",
        "app.py" => "Python entry point: app.py",
        "manage.py" => "Django-style entry point: manage.py",
        "main.rs" => "Rust entry point: main.rs",
        "main.go" => "Go entry point: main.go",
        "main.ts" => "TypeScript entry point: main.ts",
        "main.js" => "JavaScript entry point: main.js",
        "index.ts" => "TypeScript entry point: index.ts",
        "index.js" => "JavaScript entry point: index.js",
        "program.cs" => ".NET entry point: Program.cs",
        _ if name.starts_with("vite.config.") || name.starts_with("next.config.")
            || name.starts_with("webpack.config.") || name == "angular.json" =>
            "Build configuration with adjacent source layout",
        _ => return None,
    };
    let parent = path.parent()?;
    let project_root = if parent.file_name().is_some_and(|part| part.to_string_lossy().eq_ignore_ascii_case("src")) {
        parent.parent().unwrap_or(parent).to_path_buf()
    } else {
        parent.to_path_buf()
    };
    Some((reason, project_root))
}

fn discover_heuristic_candidates(
    scan_root: &Path,
    files: &[FileEntry],
    candidates: &mut BTreeMap<PathBuf, ProjectCandidate>,
) {
    let mut evidence = BTreeMap::<PathBuf, BTreeSet<String>>::new();
    let mut source_counts = HashMap::<PathBuf, usize>::new();

    for file in files {
        if !file.analysis_eligible || !is_primary_source_path(&file.path) {
            continue;
        }
        if nearest_candidate_ancestor(&file.path, scan_root, candidates).is_some() {
            continue;
        }
        let mut ancestor = file.path.parent();
        while let Some(directory) = ancestor {
            *source_counts.entry(directory.to_path_buf()).or_default() += 1;
            if directory == scan_root { break; }
            ancestor = directory.parent();
        }
        if let Some((reason, project_root)) = heuristic_entrypoint(&file.path) {
            if project_root.starts_with(scan_root) {
                evidence.entry(project_root).or_default().insert(reason.to_owned());
            }
        }
    }

    let mut inferred = Vec::<(PathBuf, BTreeSet<String>, usize)>::new();
    for (project_root, reasons) in evidence {
        if candidates.contains_key(&project_root) {
            continue;
        }
        if project_root == scan_root
            && candidates.keys().any(|path| path != scan_root && path.starts_with(scan_root))
        {
            continue;
        }

        let source_count = source_counts.get(&project_root).copied().unwrap_or(0);
        if source_count < 2 {
            continue;
        }
        inferred.push((project_root, reasons, source_count));
    }

    for (project_root, reasons, source_count) in inferred {
        let candidate = candidates.entry(project_root).or_default();
        candidate.markers.insert("Heuristic project layout".to_owned());
        candidate.discovery_reasons.extend(reasons);
        candidate.discovery_reasons.insert(format!(
            "Heuristic evidence: {source_count} recognised source files share an entry-point project layout"
        ));
    }
}

fn apply_workspace_relationships(
    files: &[FileEntry],
    candidates: &mut BTreeMap<PathBuf, ProjectCandidate>,
) {
    let declarations = collect_workspace_declarations(files, candidates);
    let mut relationships = Vec::<(PathBuf, PathBuf, &'static str)>::new();

    for declaration in declarations {
        if !candidates.contains_key(&declaration.root) {
            continue;
        }
        if let Some(workspace_candidate) = candidates.get_mut(&declaration.root) {
            workspace_candidate.is_workspace = true;
            workspace_candidate.markers.insert(format!("{} workspace", declaration.ecosystem));
            workspace_candidate.discovery_reasons.insert(format!(
                "Workspace declaration: {} manifest",
                declaration.ecosystem
            ));
        }

        let mut member_paths = BTreeSet::<PathBuf>::new();
        for candidate_path in candidates.keys() {
            if candidate_path == &declaration.root || !candidate_path.starts_with(&declaration.root) {
                continue;
            }
            let Ok(relative) = candidate_path.strip_prefix(&declaration.root) else { continue; };
            let relative = relative.to_string_lossy().replace('\\', "/");
            let excluded = declaration.excludes.iter()
                .any(|pattern| workspace_path_matches(pattern, &relative));
            if !excluded && declaration.members.iter()
                .any(|pattern| workspace_path_matches(pattern, &relative))
            {
                member_paths.insert(candidate_path.clone());
            }
        }
        for explicit_path in &declaration.member_paths {
            if explicit_path != &declaration.root && candidates.contains_key(explicit_path) {
                member_paths.insert(explicit_path.clone());
            }
        }

        if let Some(workspace_candidate) = candidates.get_mut(&declaration.root) {
            workspace_candidate.workspace_members.extend(member_paths.iter().cloned());
        }
        for member in member_paths {
            relationships.push((member, declaration.root.clone(), declaration.ecosystem));
        }
    }

    relationships.sort_by_key(|(member, workspace, _)| (member.components().count(), workspace.components().count()));
    for (member, workspace, ecosystem) in relationships {
        if let Some(candidate) = candidates.get_mut(&member) {
            let replace = candidate.workspace_root.as_ref()
                .map(|current| workspace.components().count() > current.components().count())
                .unwrap_or(true);
            if replace {
                candidate.workspace_root = Some(workspace.clone());
            }
            candidate.discovery_reasons.insert(format!(
                "Declared member of {} workspace: {}",
                ecosystem,
                workspace.display()
            ));
        }
    }
}

fn collect_workspace_declarations(
    files: &[FileEntry],
    candidates: &BTreeMap<PathBuf, ProjectCandidate>,
) -> Vec<WorkspaceDeclaration> {
    let mut declarations = Vec::<WorkspaceDeclaration>::new();

    let mut files_by_candidate = HashMap::<PathBuf, Vec<&FileEntry>>::new();
    for file in files {
        if let Some(parent) = file.path.parent() {
            if candidates.contains_key(parent) {
                files_by_candidate.entry(parent.to_path_buf()).or_default().push(file);
            }
        }
    }

    for (root, root_files) in files_by_candidate {
        for file in root_files {
            let name = file.path.file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();

            match name.as_str() {
                "cargo.toml" => {
                    let Some(text) = read_small_manifest(&file.path, 1024 * 1024) else { continue; };
                    if !has_toml_section(&text, "workspace") { continue; }
                    declarations.push(WorkspaceDeclaration {
                        root: root.clone(),
                        ecosystem: "Cargo",
                        members: toml_array_values(&text, "workspace", "members"),
                        excludes: toml_array_values(&text, "workspace", "exclude"),
                        member_paths: Vec::new(),
                    });
                }
                "package.json" => {
                    let Some(text) = read_small_manifest(&file.path, 1024 * 1024) else { continue; };
                    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { continue; };
                    let Some(workspaces) = json.get("workspaces") else { continue; };
                    let packages = if let Some(array) = workspaces.as_array() {
                        array.iter().filter_map(|value| value.as_str().map(str::to_owned)).collect::<Vec<_>>()
                    } else {
                        workspaces.get("packages")
                            .and_then(serde_json::Value::as_array)
                            .map(|array| array.iter().filter_map(|value| value.as_str().map(str::to_owned)).collect())
                            .unwrap_or_default()
                    };
                    if packages.is_empty() { continue; }
                    declarations.push(WorkspaceDeclaration {
                        root: root.clone(),
                        ecosystem: "Node.js",
                        members: packages,
                        excludes: Vec::new(),
                        member_paths: Vec::new(),
                    });
                }
                "pnpm-workspace.yaml" => {
                    let Some(text) = read_small_manifest(&file.path, 256 * 1024) else { continue; };
                    let packages = yaml_string_list(&text, "packages");
                    if packages.is_empty() { continue; }
                    declarations.push(WorkspaceDeclaration {
                        root: root.clone(),
                        ecosystem: "pnpm",
                        members: packages,
                        excludes: Vec::new(),
                        member_paths: Vec::new(),
                    });
                }
                "go.work" => {
                    let Some(text) = read_small_manifest(&file.path, 256 * 1024) else { continue; };
                    let members = parse_go_work_uses(&text);
                    if members.is_empty() { continue; }
                    declarations.push(WorkspaceDeclaration {
                        root: root.clone(),
                        ecosystem: "Go",
                        members,
                        excludes: Vec::new(),
                        member_paths: Vec::new(),
                    });
                }
                "settings.gradle" | "settings.gradle.kts" => {
                    let Some(text) = read_small_manifest(&file.path, 512 * 1024) else { continue; };
                    let members = parse_gradle_includes(&text);
                    if members.is_empty() { continue; }
                    declarations.push(WorkspaceDeclaration {
                        root: root.clone(),
                        ecosystem: "Gradle",
                        members,
                        excludes: Vec::new(),
                        member_paths: Vec::new(),
                    });
                }
                _ if file.path.extension().is_some_and(|ext| {
                    let extension = ext.to_string_lossy();
                    extension.eq_ignore_ascii_case("sln") || extension.eq_ignore_ascii_case("slnx")
                }) => {
                    let Some(text) = read_small_manifest(&file.path, 1024 * 1024) else { continue; };
                    let member_paths = parse_solution_project_paths(&text, &root);
                    if member_paths.is_empty() { continue; }
                    declarations.push(WorkspaceDeclaration {
                        root: root.clone(),
                        ecosystem: ".NET solution",
                        members: Vec::new(),
                        excludes: Vec::new(),
                        member_paths,
                    });
                }
                "pyproject.toml" => {
                    let Some(text) = read_small_manifest(&file.path, 1024 * 1024) else { continue; };
                    let members = toml_array_values(&text, "tool.uv.workspace", "members");
                    if members.is_empty() { continue; }
                    declarations.push(WorkspaceDeclaration {
                        root: root.clone(),
                        ecosystem: "Python / uv",
                        members,
                        excludes: toml_array_values(&text, "tool.uv.workspace", "exclude"),
                        member_paths: Vec::new(),
                    });
                }
                _ => {}
            }
        }
    }

    declarations
}

fn has_toml_section(text: &str, section: &str) -> bool {
    let expected = format!("[{section}]");
    text.lines().any(|line| line.trim().eq_ignore_ascii_case(&expected))
}

fn toml_array_values(text: &str, section: &str, key: &str) -> Vec<String> {
    let mut in_section = false;
    let mut collecting = false;
    let mut buffer = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if collecting { break; }
            in_section = trimmed[1..trimmed.len() - 1].trim() == section;
            continue;
        }
        if !in_section { continue; }
        if !collecting {
            let Some((found_key, value)) = trimmed.split_once('=') else { continue; };
            if found_key.trim() != key { continue; }
            buffer.push_str(value);
            collecting = true;
        } else {
            buffer.push_str(trimmed);
        }
        if buffer.contains(']') { break; }
    }
    quoted_strings(&buffer)
}

fn yaml_string_list(text: &str, key: &str) -> Vec<String> {
    let mut found = false;
    let mut values = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if !found {
            if trimmed == format!("{key}:") { found = true; }
            continue;
        }
        if !(line.starts_with(' ') || line.starts_with('\t')) && !trimmed.starts_with('-') {
            break;
        }
        if let Some(value) = trimmed.strip_prefix('-') {
            let value = value.trim().trim_matches('"').trim_matches('\'');
            if !value.is_empty() { values.push(value.to_owned()); }
        }
    }
    values
}

fn parse_go_work_uses(text: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut in_block = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("use") && trimmed.ends_with('(') {
            in_block = true;
            continue;
        }
        if in_block && trimmed == ")" {
            in_block = false;
            continue;
        }
        if in_block {
            let value = trimmed.trim_matches('"').trim_matches(char::from(96));
            if !value.is_empty() && !value.starts_with("//") { values.push(value.to_owned()); }
        } else if let Some(value) = trimmed.strip_prefix("use ") {
            let value = value.trim().trim_matches('"').trim_matches(char::from(96));
            if !value.is_empty() { values.push(value.to_owned()); }
        }
    }
    values
}

fn parse_gradle_includes(text: &str) -> Vec<String> {
    let mut values = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if !(trimmed.starts_with("include(") || trimmed.starts_with("include ")
            || trimmed.starts_with("includeBuild(") || trimmed.starts_with("includeBuild ")) {
            continue;
        }
        for value in quoted_strings(trimmed) {
            let path = value.trim_start_matches(':').replace(':', "/");
            if !path.is_empty() { values.push(path); }
        }
    }
    values
}

fn parse_solution_project_paths(text: &str, root: &Path) -> Vec<PathBuf> {
    let mut result = BTreeSet::new();
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if ![".csproj", ".fsproj", ".vbproj"].iter().any(|ext| lower.contains(ext)) {
            continue;
        }
        for value in quoted_strings(line) {
            let lower_value = value.to_ascii_lowercase();
            if [".csproj", ".fsproj", ".vbproj"].iter().any(|ext| lower_value.ends_with(ext)) {
                let normalized = value.replace('\\', "/");
                let full = root.join(normalized);
                let project_dir = full.parent().unwrap_or(root).canonicalize()
                    .unwrap_or_else(|_| full.parent().unwrap_or(root).to_path_buf());
                result.insert(project_dir);
                break;
            }
        }
    }
    result.into_iter().collect()
}

fn quoted_strings(text: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut delimiter = None;
    let mut current = String::new();
    let mut characters = text.chars().peekable();

    while let Some(character) = characters.next() {
        if let Some(active) = delimiter {
            if character == active {
                if !current.is_empty() { values.push(std::mem::take(&mut current)); }
                delimiter = None;
            } else if character == '\\'
                && characters.peek().is_some_and(|next| *next == active || *next == '\\')
            {
                current.push(characters.next().unwrap_or(character));
            } else {
                current.push(character);
            }
        } else if character == '"' || character == '\'' {
            delimiter = Some(character);
        }
    }
    values
}

fn workspace_path_matches(pattern: &str, relative_path: &str) -> bool {
    let pattern = pattern.trim().trim_start_matches("./").replace('\\', "/");
    let relative_path = relative_path.trim_start_matches("./").replace('\\', "/");
    if pattern.is_empty() || relative_path.is_empty() { return false; }
    let pattern_parts: Vec<&str> = pattern.split('/').filter(|part| !part.is_empty()).collect();
    let path_parts: Vec<&str> = relative_path.split('/').filter(|part| !part.is_empty()).collect();
    glob_path_parts_match(&pattern_parts, &path_parts)
}

fn glob_path_parts_match(pattern: &[&str], path: &[&str]) -> bool {
    if pattern.is_empty() { return path.is_empty(); }
    if pattern[0] == "**" {
        return glob_path_parts_match(&pattern[1..], path)
            || (!path.is_empty() && glob_path_parts_match(pattern, &path[1..]));
    }
    !path.is_empty()
        && wildcard_segment_matches(pattern[0], path[0])
        && glob_path_parts_match(&pattern[1..], &path[1..])
}

fn wildcard_segment_matches(pattern: &str, value: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let value: Vec<char> = value.chars().collect();
    let (mut pattern_index, mut value_index) = (0usize, 0usize);
    let mut star_index: Option<usize> = None;
    let mut star_value_index = 0usize;

    while value_index < value.len() {
        if pattern_index < pattern.len() && pattern[pattern_index].eq_ignore_ascii_case(&value[value_index]) {
            pattern_index += 1;
            value_index += 1;
        } else if pattern_index < pattern.len() && pattern[pattern_index] == '*' {
            star_index = Some(pattern_index);
            pattern_index += 1;
            star_value_index = value_index;
        } else if let Some(star) = star_index {
            pattern_index = star + 1;
            star_value_index += 1;
            value_index = star_value_index;
        } else {
            return false;
        }
    }
    while pattern_index < pattern.len() && pattern[pattern_index] == '*' {
        pattern_index += 1;
    }
    pattern_index == pattern.len()
}

fn looks_like_static_web_project(index_file: &Path, scan_root: &Path) -> bool {
    let Some(project_dir) = index_file.parent() else { return false; };
    if project_dir == scan_root { return false; }

    // When scanning a whole drive, do not let a top-level Downloads folder or
    // other broad container become one giant web project from a stray index.html.
    if is_drive_root_path(scan_root) && project_dir.parent() == Some(scan_root) {
        return false;
    }

    [
        "style.css", "styles.css", "main.css", "app.css",
        "script.js", "main.js", "app.js", "src", "assets",
    ].iter().any(|name| project_dir.join(name).exists())
}


fn is_drive_root_path(path: &Path) -> bool {
    let value = path.as_os_str().to_string_lossy();
    // Windows canonicalize() commonly returns the extended path form \\?\D:\.
    let value = value.strip_prefix(r"\\?\").unwrap_or(value.as_ref());
    let trimmed = value.trim_end_matches('\\').trim_end_matches('/');
    trimmed.len() == 2 && trimmed.as_bytes().get(1) == Some(&b':')
}

fn is_primary_source_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .and_then(|extension| LanguageType::from_file_extension(&extension))
        .map(|language| is_primary_language(&format!("{language:?}")))
        .unwrap_or(false)
}

fn fingerprint_project(
    files: &[FileEntry],
    markers: &[String],
    discovery_reasons: &[String],
    is_workspace: bool,
    workspace_root: Option<&PathBuf>,
    workspace_members: &[PathBuf],
) -> u64 {
    let mut hash = fingerprint_files(files, markers);
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x100000001b3);
    };
    feed(&[u8::from(is_workspace)]);
    if let Some(root) = workspace_root {
        feed(root.to_string_lossy().as_bytes());
    }
    for member in workspace_members {
        feed(member.to_string_lossy().as_bytes());
    }
    for reason in discovery_reasons {
        feed(reason.as_bytes());
    }
    hash
}

fn fingerprint_files(files: &[FileEntry], markers: &[String]) -> u64 {
    // FNV-1a is deliberately used instead of DefaultHasher so fingerprints remain
    // stable between application launches and can be persisted in snapshot.json.
    let mut hash = 0xcbf29ce484222325u64;
    let mut ordered: Vec<&FileEntry> = files.iter().collect();
    ordered.sort_by(|left, right| left.path.cmp(&right.path));

    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x100000001b3);
    };

    for marker in markers {
        feed(marker.as_bytes());
    }
    for file in ordered {
        feed(file.path.to_string_lossy().as_bytes());
        feed(&file.size.to_le_bytes());
        feed(&file.modified_nanos.unwrap_or(0).to_le_bytes());
        feed(&[u8::from(file.analysis_eligible)]);
    }
    hash
}


// Extensions that are known not to be source, web/markup, configuration, or
// documentation inputs for ProjectAtlas. This check runs before metadata reads
// and before Tokei is given a path.
const PRE_ANALYSIS_EXCLUDED_EXTENSIONS: &[&str] = &[
    // Subtitles and timed text.
    "srt", "vtt", "ass", "ssa", "sub", "sbv", "lrc", "smi", "scc", "stl",
    "ttml", "dfxp", "idx", "sup", "mpl", "cap", "rt", "jss", "aqt",
    // Video.
    "mp4", "m4v", "mkv", "mov", "avi", "webm", "wmv", "flv", "mpeg",
    "mpg", "mpe", "3gp", "3g2", "m2ts", "vob", "ogv",
    // Audio.
    "mp3", "wav", "flac", "aac", "ogg", "oga", "m4a", "wma", "aiff",
    "aif", "opus", "amr", "mid", "midi", "weba",
    // Images and design assets.
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "ico",
    "icns", "heic", "heif", "avif", "raw", "dng", "psd", "ai", "xcf",
    "kra", "blend", "ase", "aseprite",
    // Documents and office exports.
    "pdf", "doc", "docx", "odt", "xls", "xlsx", "ods", "ppt", "pptx",
    "odp", "rtf", "epub",
    // Archives, disk images and packages.
    "zip", "7z", "rar", "tar", "gz", "bz2", "xz", "zst", "lz4", "cab",
    "iso", "dmg", "img", "msi", "appx", "msix", "apk", "aab", "jar", "war",
    // Fonts.
    "ttf", "otf", "woff", "woff2", "eot",
    // Generic text dumps and data exports that are not source inputs.
    "txt", "log", "logs", "out", "err", "trace", "dump", "csv", "tsv",
];

fn extension_lowercase(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
}

fn is_metadata_only_manifest(path: &Path) -> bool {
    path.file_name()
        .and_then(|value| value.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("requirements.txt"))
}

fn is_pre_analysis_excluded(path: &Path) -> bool {
    let name = path.file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("");

    // CMakeLists.txt is a recognised build script, not an arbitrary text file.
    if name.eq_ignore_ascii_case("CMakeLists.txt") {
        return false;
    }
    extension_lowercase(path)
        .is_some_and(|extension| PRE_ANALYSIS_EXCLUDED_EXTENSIONS.contains(&extension.as_str()))
}

fn is_tokei_extension_or_name(path: &Path) -> bool {
    if is_pre_analysis_excluded(path) || is_metadata_only_manifest(path) {
        return false;
    }

    if let Some(extension) = extension_lowercase(path) {
        if LanguageType::from_file_extension(&extension).is_some() {
            return true;
        }
    }

    let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("").to_ascii_lowercase();
    matches!(name.as_str(), "makefile" | "gnumakefile" | "dockerfile" | "containerfile" | "justfile" | "cmakelists.txt")
}

fn normalize_roots(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut clean = Vec::<PathBuf>::new();
    for root in roots {
        let path = root.canonicalize().unwrap_or(root);
        if clean.iter().any(|existing| path.starts_with(existing)) {
            continue;
        }
        clean.retain(|existing| !existing.starts_with(&path));
        clean.push(path);
    }
    clean.sort();
    clean
}

fn should_visit(entry: &DirEntry) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        return !SKIP_DIRS.contains(&name.as_str());
    }
    true
}

fn marker_for_file(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let marker = match name.as_str() {
        "cargo.toml" => "Cargo manifest",
        "pyproject.toml" => "Python project manifest",
        "setup.py" | "setup.cfg" => "Python packaging manifest",
        "requirements.txt" | "uv.lock" | "poetry.lock" => "Python dependency manifest",
        "pipfile" | "pipfile.lock" => "Pipenv manifest",
        "go.mod" | "go.work" => "Go module / workspace",
        "package.json" | "pnpm-workspace.yaml" => "Node.js manifest / workspace",
        "deno.json" | "deno.jsonc" => "Deno manifest",
        "bun.lock" | "bun.lockb" => "Bun lockfile",
        "wails.json" | "wails.toml" => "Wails configuration",
        "project.godot" => "Godot project",
        "cmakelists.txt" => "CMake project",
        "meson.build" => "Meson project",
        "makefile" | "gnumakefile" => "Make project",
        "pubspec.yaml" => "Dart / Flutter manifest",
        "composer.json" => "Composer manifest",
        "gemfile" => "Ruby manifest",
        "mix.exs" => "Elixir manifest",
        "rebar.config" => "Erlang manifest",
        "pom.xml" => "Maven manifest",
        "build.gradle" | "build.gradle.kts" | "settings.gradle" | "settings.gradle.kts" => "Gradle manifest",
        "package.swift" => "Swift package manifest",
        _ if ext == "csproj" => ".NET C# project",
        _ if ext == "fsproj" => ".NET F# project",
        _ if ext == "vbproj" => ".NET Visual Basic project",
        _ if ext == "sln" || ext == "slnx" => ".NET solution",
        _ if ext == "xcodeproj" => "Xcode project",
        _ if ext == "xcworkspace" => "Xcode workspace",
        _ => return None,
    };
    Some(marker.to_owned())
}

fn classify_project(
    project_path: &Path,
    markers: &[String],
    candidate: &ProjectCandidate,
    is_collection: bool,
    files: &[FileEntry],
) -> String {
    if is_collection {
        return "Script / source collection".to_owned();
    }

    let joined = markers.join(" ").to_lowercase();
    if candidate.is_workspace {
        if joined.contains("cargo") { return "Cargo workspace".to_owned(); }
        if joined.contains("node.js") || joined.contains("pnpm") { return "Node.js workspace".to_owned(); }
        if joined.contains("go") { return "Go workspace".to_owned(); }
        if joined.contains(".net") { return ".NET solution workspace".to_owned(); }
        if joined.contains("gradle") { return "Gradle multi-project workspace".to_owned(); }
        if joined.contains("python") { return "Python workspace".to_owned(); }
        return "Software workspace".to_owned();
    }

    if joined.contains("wails") { return "Wails desktop application".to_owned(); }
    if joined.contains("godot") { return "Godot game project".to_owned(); }

    if joined.contains("cargo") {
        let manifest = read_small_manifest(&project_path.join("Cargo.toml"), 1024 * 1024).unwrap_or_default();
        if manifest.to_lowercase().contains("proc-macro = true") {
            return "Rust tooling / procedural macro".to_owned();
        }
        let has_library = project_path.join("src/lib.rs").is_file() || manifest.contains("[lib]");
        let has_application = project_path.join("src/main.rs").is_file()
            || project_path.join("src/bin").is_dir()
            || manifest.contains("[[bin]]");
        return match (has_library, has_application) {
            (true, true) => "Rust library and application".to_owned(),
            (true, false) => "Rust library".to_owned(),
            (false, true) => "Rust application".to_owned(),
            (false, false) => "Rust package".to_owned(),
        };
    }

    if joined.contains("node.js") || joined.contains("deno") || joined.contains("bun") {
        let manifest = read_small_manifest(&project_path.join("package.json"), 1024 * 1024).unwrap_or_default();
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&manifest) {
            if json.get("bin").is_some() {
                return "JavaScript / TypeScript tooling".to_owned();
            }
            let scripts = json.get("scripts").and_then(serde_json::Value::as_object);
            if scripts.is_some_and(|scripts| scripts.contains_key("dev") || scripts.contains_key("start")) {
                return "JavaScript / TypeScript application".to_owned();
            }
            if json.get("exports").is_some() || json.get("main").is_some() {
                return "JavaScript / TypeScript library".to_owned();
            }
        }
        if project_path.join("vite.config.ts").exists()
            || project_path.join("vite.config.js").exists()
            || project_path.join("next.config.js").exists()
            || project_path.join("next.config.ts").exists()
        {
            return "JavaScript / TypeScript application".to_owned();
        }
        return "JavaScript / TypeScript package".to_owned();
    }

    if joined.contains("go module") {
        let has_main_package = files.iter()
            .filter(|file| file.path.extension().is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case("go")))
            .take(32)
            .filter_map(|file| read_small_manifest(&file.path, 256 * 1024))
            .any(|text| text.lines().any(|line| line.trim() == "package main"));
        return if has_main_package { "Go application".to_owned() } else { "Go library / module".to_owned() };
    }

    if joined.contains("python") || joined.contains("pipenv") {
        let manifest = read_small_manifest(&project_path.join("pyproject.toml"), 1024 * 1024).unwrap_or_default();
        if ["main.py", "app.py", "manage.py", "__main__.py"].iter().any(|name| project_path.join(name).is_file()) {
            return "Python application".to_owned();
        }
        if manifest.contains("[project.scripts]") || manifest.contains("[project.gui-scripts]") {
            return "Python tooling / CLI".to_owned();
        }
        if project_path.join("src").is_dir() && (manifest.contains("[build-system]") || project_path.join("setup.py").is_file()) {
            return "Python library".to_owned();
        }
        return "Python project".to_owned();
    }

    if joined.contains(".net") {
        let project_file = files.iter()
            .find(|file| matches!(file.path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase).as_deref(),
                Some("csproj" | "fsproj" | "vbproj")))
            .map(|file| file.path.clone());
        let text = project_file.and_then(|path| read_small_manifest(&path, 512 * 1024)).unwrap_or_default().to_lowercase();
        if text.contains("<packastool>true</packastool>") {
            return ".NET tooling".to_owned();
        }
        if text.contains("<outputtype>exe</outputtype>") || text.contains("<outputtype>winexe</outputtype>") {
            return ".NET application".to_owned();
        }
        if text.contains("<outputtype>library</outputtype>") {
            return ".NET library".to_owned();
        }
        return ".NET project".to_owned();
    }

    if joined.contains("gradle") || joined.contains("maven") {
        let build = read_small_manifest(&project_path.join("build.gradle"), 512 * 1024)
            .or_else(|| read_small_manifest(&project_path.join("build.gradle.kts"), 512 * 1024))
            .unwrap_or_default()
            .to_lowercase();
        if build.contains("java-gradle-plugin") || build.contains("gradleplugin") {
            return "Gradle plugin / tooling project".to_owned();
        }
        if build.contains("com.android.application") || build.contains("application") {
            return "JVM / Android application".to_owned();
        }
        if build.contains("java-library") || build.contains("com.android.library") {
            return "JVM / Android library".to_owned();
        }
        return "JVM / Android project".to_owned();
    }

    if joined.contains("flutter") || joined.contains("dart") {
        return "Dart / Flutter project".to_owned();
    }

    if joined.contains("heuristic project layout") {
        let evidence = candidate.discovery_reasons.iter().cloned().collect::<Vec<_>>().join(" ").to_lowercase();
        if evidence.contains("python entry point") { return "Python application (heuristic)".to_owned(); }
        if evidence.contains("rust entry point") { return "Rust application (heuristic)".to_owned(); }
        if evidence.contains("go entry point") { return "Go application (heuristic)".to_owned(); }
        if evidence.contains("typescript entry point") || evidence.contains("javascript entry point") {
            return "JavaScript / TypeScript application (heuristic)".to_owned();
        }
        if evidence.contains(".net entry point") { return ".NET application (heuristic)".to_owned(); }
        if evidence.contains("web") { return "Web application (heuristic)".to_owned(); }
        return "Heuristically detected project".to_owned();
    }

    project_kind(markers)
}

fn project_kind(markers: &[String]) -> String {
    let joined = markers.join(" ").to_lowercase();
    if joined.contains("wails") { "Wails desktop application".into() }
    else if joined.contains("godot") { "Godot game project".into() }
    else if joined.contains("python") || joined.contains("pipenv") { "Python project".into() }
    else if joined.contains("go module") { "Go project".into() }
    else if joined.contains("cargo") { "Rust project".into() }
    else if joined.contains("node.js") || joined.contains("deno") || joined.contains("bun") { "JavaScript / TypeScript project".into() }
    else if joined.contains(".net") { ".NET application".into() }
    else if joined.contains("gradle") || joined.contains("maven") { "JVM / Android project".into() }
    else if joined.contains("flutter") || joined.contains("dart") { "Dart / Flutter project".into() }
    else if joined.contains("cmake") || joined.contains("meson") || joined.contains("make project") { "Native / C-family project".into() }
    else if joined.contains("swift") || joined.contains("xcode") { "Apple-platform project".into() }
    else if joined.contains("html") { "Web project".into() }
    else if joined.contains("loose source") { "Script / source collection".into() }
    else { "Software project".into() }
}


#[derive(Clone, Copy)]
struct TechnologyRule {
    ecosystem: &'static str,
    dependency: &'static str,
    name: &'static str,
    category: &'static str,
}

const TECHNOLOGY_RULES: &[TechnologyRule] = &[
    TechnologyRule { ecosystem: "npm", dependency: "react", name: "React", category: "UI framework" },
    TechnologyRule { ecosystem: "npm", dependency: "react-dom", name: "React DOM", category: "UI framework" },
    TechnologyRule { ecosystem: "npm", dependency: "next", name: "Next.js", category: "Web framework" },
    TechnologyRule { ecosystem: "npm", dependency: "vue", name: "Vue", category: "UI framework" },
    TechnologyRule { ecosystem: "npm", dependency: "svelte", name: "Svelte", category: "UI framework" },
    TechnologyRule { ecosystem: "npm", dependency: "@angular/core", name: "Angular", category: "Web framework" },
    TechnologyRule { ecosystem: "npm", dependency: "vite", name: "Vite", category: "Build tool" },
    TechnologyRule { ecosystem: "npm", dependency: "webpack", name: "Webpack", category: "Build tool" },
    TechnologyRule { ecosystem: "npm", dependency: "tailwindcss", name: "Tailwind CSS", category: "Styling" },
    TechnologyRule { ecosystem: "npm", dependency: "electron", name: "Electron", category: "Desktop runtime" },
    TechnologyRule { ecosystem: "npm", dependency: "@tauri-apps/api", name: "Tauri", category: "Desktop framework" },
    TechnologyRule { ecosystem: "npm", dependency: "@tauri-apps/cli", name: "Tauri", category: "Desktop framework" },
    TechnologyRule { ecosystem: "npm", dependency: "solid-js", name: "SolidJS", category: "UI framework" },
    TechnologyRule { ecosystem: "npm", dependency: "astro", name: "Astro", category: "Web framework" },
    TechnologyRule { ecosystem: "npm", dependency: "nuxt", name: "Nuxt", category: "Web framework" },
    TechnologyRule { ecosystem: "npm", dependency: "express", name: "Express", category: "Backend framework" },
    TechnologyRule { ecosystem: "npm", dependency: "fastify", name: "Fastify", category: "Backend framework" },
    TechnologyRule { ecosystem: "npm", dependency: "@nestjs/core", name: "NestJS", category: "Backend framework" },
    TechnologyRule { ecosystem: "npm", dependency: "@remix-run/react", name: "Remix", category: "Web framework" },
    TechnologyRule { ecosystem: "npm", dependency: "vitest", name: "Vitest", category: "Test runner" },
    TechnologyRule { ecosystem: "npm", dependency: "jest", name: "Jest", category: "Test runner" },
    TechnologyRule { ecosystem: "npm", dependency: "playwright", name: "Playwright", category: "Browser testing" },
    TechnologyRule { ecosystem: "cargo", dependency: "eframe", name: "egui / eframe", category: "UI framework" },
    TechnologyRule { ecosystem: "cargo", dependency: "egui", name: "egui", category: "UI framework" },
    TechnologyRule { ecosystem: "cargo", dependency: "iced", name: "Iced", category: "UI framework" },
    TechnologyRule { ecosystem: "cargo", dependency: "slint", name: "Slint", category: "UI framework" },
    TechnologyRule { ecosystem: "cargo", dependency: "tauri", name: "Tauri", category: "Desktop framework" },
    TechnologyRule { ecosystem: "cargo", dependency: "tokio", name: "Tokio", category: "Async runtime" },
    TechnologyRule { ecosystem: "cargo", dependency: "rayon", name: "Rayon", category: "Parallel runtime" },
    TechnologyRule { ecosystem: "cargo", dependency: "bevy", name: "Bevy", category: "Game engine" },
    TechnologyRule { ecosystem: "cargo", dependency: "axum", name: "Axum", category: "Backend framework" },
    TechnologyRule { ecosystem: "cargo", dependency: "actix-web", name: "Actix Web", category: "Backend framework" },
    TechnologyRule { ecosystem: "cargo", dependency: "wgpu", name: "wgpu", category: "Graphics framework" },
    TechnologyRule { ecosystem: "cargo", dependency: "godot", name: "Godot Rust bindings", category: "Game engine binding" },
    TechnologyRule { ecosystem: "go", dependency: "github.com/wailsapp/wails/v2", name: "Wails", category: "Desktop framework" },
    TechnologyRule { ecosystem: "go", dependency: "github.com/gin-gonic/gin", name: "Gin", category: "Backend framework" },
    TechnologyRule { ecosystem: "go", dependency: "github.com/labstack/echo/v4", name: "Echo", category: "Backend framework" },
    TechnologyRule { ecosystem: "go", dependency: "github.com/gofiber/fiber/v2", name: "Fiber", category: "Backend framework" },
    TechnologyRule { ecosystem: "go", dependency: "github.com/go-chi/chi/v5", name: "Chi", category: "Backend framework" },
    TechnologyRule { ecosystem: "go", dependency: "github.com/spf13/cobra", name: "Cobra", category: "CLI framework" },
    TechnologyRule { ecosystem: "go", dependency: "github.com/charmbracelet/bubbletea", name: "Bubble Tea", category: "Terminal UI framework" },
    TechnologyRule { ecosystem: "go", dependency: "fyne.io/fyne/v2", name: "Fyne", category: "UI framework" },
    TechnologyRule { ecosystem: "go", dependency: "gorm.io/gorm", name: "GORM", category: "ORM" },
    TechnologyRule { ecosystem: "pypi", dependency: "django", name: "Django", category: "Web framework" },
    TechnologyRule { ecosystem: "pypi", dependency: "flask", name: "Flask", category: "Web framework" },
    TechnologyRule { ecosystem: "pypi", dependency: "fastapi", name: "FastAPI", category: "Web framework" },
    TechnologyRule { ecosystem: "pypi", dependency: "starlette", name: "Starlette", category: "Web framework" },
    TechnologyRule { ecosystem: "pypi", dependency: "sqlalchemy", name: "SQLAlchemy", category: "ORM" },
    TechnologyRule { ecosystem: "pypi", dependency: "pyside6", name: "PySide6", category: "UI framework" },
    TechnologyRule { ecosystem: "pypi", dependency: "pyqt6", name: "PyQt6", category: "UI framework" },
    TechnologyRule { ecosystem: "pypi", dependency: "kivy", name: "Kivy", category: "UI framework" },
    TechnologyRule { ecosystem: "pypi", dependency: "streamlit", name: "Streamlit", category: "Data app framework" },
    TechnologyRule { ecosystem: "pypi", dependency: "celery", name: "Celery", category: "Task queue" },
    TechnologyRule { ecosystem: "pypi", dependency: "pydantic", name: "Pydantic", category: "Data validation" },
    TechnologyRule { ecosystem: "gradle-plugin", dependency: "org.springframework.boot", name: "Spring Boot", category: "Application framework" },
    TechnologyRule { ecosystem: "gradle-plugin", dependency: "com.android.application", name: "Android Gradle Plugin", category: "Build tool" },
    TechnologyRule { ecosystem: "gradle-plugin", dependency: "com.android.library", name: "Android Gradle Plugin", category: "Build tool" },
    TechnologyRule { ecosystem: "gradle-plugin", dependency: "org.jetbrains.kotlin.jvm", name: "Kotlin", category: "Language plugin" },
    TechnologyRule { ecosystem: "gradle-plugin", dependency: "org.jetbrains.kotlin.android", name: "Kotlin Android", category: "Language plugin" },
    TechnologyRule { ecosystem: "maven", dependency: "org.springframework.boot:spring-boot-starter*", name: "Spring Boot", category: "Application framework" },
    TechnologyRule { ecosystem: "maven", dependency: "org.springframework:spring-context", name: "Spring Framework", category: "Application framework" },
    TechnologyRule { ecosystem: "maven", dependency: "io.ktor:*", name: "Ktor", category: "Backend framework" },
    TechnologyRule { ecosystem: "maven", dependency: "androidx.compose.ui:ui", name: "Jetpack Compose", category: "UI framework" },
    TechnologyRule { ecosystem: "maven", dependency: "com.android.tools.build:gradle", name: "Android Gradle Plugin", category: "Build tool" },
    TechnologyRule { ecosystem: "nuget", dependency: "microsoft.aspnetcore.*", name: "ASP.NET Core", category: "Web framework" },
    TechnologyRule { ecosystem: "nuget", dependency: "microsoft.entityframeworkcore*", name: "Entity Framework Core", category: "ORM" },
    TechnologyRule { ecosystem: "nuget", dependency: "avalonia", name: "Avalonia", category: "UI framework" },
    TechnologyRule { ecosystem: "nuget", dependency: "communitytoolkit.mvvm", name: "CommunityToolkit.Mvvm", category: "MVVM toolkit" },
    TechnologyRule { ecosystem: "pub", dependency: "flutter_riverpod", name: "Riverpod", category: "State management" },
    TechnologyRule { ecosystem: "pub", dependency: "provider", name: "Provider", category: "State management" },
    TechnologyRule { ecosystem: "pub", dependency: "bloc", name: "BLoC", category: "State management" },
];

fn analyse_technology_inventory(files: &[FileEntry]) -> (Vec<DependencyInfo>, Vec<TechnologyInfo>) {
    let mut dependencies = Vec::<DependencyInfo>::new();
    for file in files {
        if file.size > 1024 * 1024 { continue; }
        let Some(file_name) = file.path.file_name().and_then(|name| name.to_str()) else { continue; };
        let lower = file_name.to_ascii_lowercase();
        let is_manifest = matches!(lower.as_str(),
            "package.json" | "cargo.toml" | "pyproject.toml" | "pipfile" | "pom.xml" | "go.mod" |
            "build.gradle" | "build.gradle.kts" | "pubspec.yaml"
        ) || matches!(
            file.path.extension().and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase).as_deref(),
            Some("csproj" | "fsproj" | "vbproj")
        );
        if !is_manifest { continue; }
        let Some(contents) = read_small_manifest(&file.path, 1024 * 1024) else { continue; };
        parse_dependency_manifest(file_name, &contents, &mut dependencies);
    }

    dependencies.sort_by(|a, b| a.ecosystem.cmp(&b.ecosystem)
        .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        .then_with(|| a.group.cmp(&b.group))
        .then_with(|| a.manifest.cmp(&b.manifest)));
    dependencies.dedup_by(|a, b| a.ecosystem == b.ecosystem
        && a.name.eq_ignore_ascii_case(&b.name)
        && a.group == b.group && a.manifest == b.manifest);

    let mut technologies = BTreeMap::<String, TechnologyInfo>::new();
    for dependency in &dependencies {
        for rule in TECHNOLOGY_RULES.iter().filter(|rule| {
            rule.ecosystem == dependency.ecosystem && dependency_matches_rule(&dependency.name, rule.dependency)
        }) {
            record_technology(&mut technologies, rule.name, rule.category, "Declared",
                format!("{} declared in {} ({}){}", dependency.name, dependency.manifest, dependency.group,
                    dependency.version_requirement.as_deref().map(|v| format!(" · {v}")).unwrap_or_default()));
        }
    }
    record_configured_technologies(files, &mut technologies);

    if let Some(pubspec) = files.iter().find(|file| {
        file.path.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("pubspec.yaml"))
    }) {
        if let Some(contents) = read_small_manifest(&pubspec.path, 512 * 1024) {
            if contents.lines().any(|line| line.trim().eq_ignore_ascii_case("sdk: flutter")) {
                record_technology(&mut technologies, "Flutter", "UI framework", "Declared",
                    "Flutter SDK dependency declared in pubspec.yaml".to_owned());
            }
        }
    }
    let technologies = technologies.into_values().collect();
    (dependencies, technologies)
}

fn record_configured_technologies(files: &[FileEntry], technologies: &mut BTreeMap<String, TechnologyInfo>) {
    for file in files {
        let Some(name) = file.path.file_name().and_then(|name| name.to_str()) else { continue; };
        let lower = name.to_ascii_lowercase();
        let configured = match lower.as_str() {
            "project.godot" => Some(("Godot", "Game engine")),
            "wails.json" | "wails.toml" => Some(("Wails", "Desktop framework")),
            "angular.json" => Some(("Angular", "Web framework")),
            "vite.config.js" | "vite.config.ts" | "vite.config.mjs" | "vite.config.mts" | "vite.config.cjs" | "vite.config.cts" => Some(("Vite", "Build tool")),
            "webpack.config.js" | "webpack.config.ts" | "webpack.config.mjs" | "webpack.config.cjs" => Some(("Webpack", "Build tool")),
            "tailwind.config.js" | "tailwind.config.ts" | "tailwind.config.cjs" | "tailwind.config.mjs" => Some(("Tailwind CSS", "Styling")),
            "next.config.js" | "next.config.ts" | "next.config.mjs" | "next.config.mts" => Some(("Next.js", "Web framework")),
            "astro.config.js" | "astro.config.ts" | "astro.config.mjs" => Some(("Astro", "Web framework")),
            "nuxt.config.js" | "nuxt.config.ts" => Some(("Nuxt", "Web framework")),
            "svelte.config.js" | "svelte.config.ts" => Some(("Svelte", "UI framework")),
            _ => None,
        };
        if let Some((technology, category)) = configured {
            record_technology(technologies, technology, category, "Configured",
                format!("Configuration file: {name}"));
        }
    }
}

fn record_technology(
    technologies: &mut BTreeMap<String, TechnologyInfo>,
    name: &str,
    category: &str,
    confidence: &str,
    evidence: String,
) {
    let technology = technologies.entry(name.to_ascii_lowercase()).or_insert_with(|| TechnologyInfo {
        name: name.to_owned(), category: category.to_owned(),
        confidence: confidence.to_owned(), evidence: Vec::new(),
    });
    if technology.confidence != confidence && !technology.confidence.contains(confidence) {
        technology.confidence = format!("{} + {confidence}", technology.confidence);
    }
    if !technology.evidence.contains(&evidence) { technology.evidence.push(evidence); }
}

fn dependency_matches_rule(name: &str, rule: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    let rule = rule.trim().to_ascii_lowercase();
    rule.strip_suffix('*').map(|prefix| name.starts_with(prefix)).unwrap_or(name == rule)
}

fn parse_dependency_manifest(file_name: &str, contents: &str, output: &mut Vec<DependencyInfo>) {
    let lower = file_name.to_ascii_lowercase();
    match lower.as_str() {
        "package.json" => parse_json_dependencies(contents, output),
        "cargo.toml" => parse_cargo_dependencies(contents, output),
        "pyproject.toml" => parse_python_dependencies(contents, output),
        "pipfile" => parse_pipfile_dependencies(contents, output),
        "pom.xml" => parse_maven_dependencies(contents, output),
        "go.mod" => parse_go_dependencies(contents, output),
        "build.gradle" | "build.gradle.kts" => parse_gradle_dependencies(contents, output),
        "pubspec.yaml" => parse_pub_dependencies(contents, output),
        _ if [".csproj", ".fsproj", ".vbproj"].iter().any(|ext| lower.ends_with(ext)) =>
            parse_nuget_dependencies(file_name, contents, output),
        _ => {}
    }
}

fn push_dependency(output: &mut Vec<DependencyInfo>, ecosystem: &str, name: &str,
    version: Option<String>, group: &str, manifest: &str) {
    let name = name.trim();
    if name.is_empty() { return; }
    output.push(DependencyInfo {
        name: name.to_owned(),
        version_requirement: version.filter(|value| !value.trim().is_empty()),
        ecosystem: ecosystem.to_owned(), group: group.to_owned(), manifest: manifest.to_owned(),
    });
}

fn parse_json_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(contents) else { return; };
    for (field, group) in [
        ("dependencies", "runtime"), ("devDependencies", "development"),
        ("peerDependencies", "peer"), ("optionalDependencies", "optional"),
    ] {
        let Some(table) = json.get(field).and_then(serde_json::Value::as_object) else { continue; };
        for (name, value) in table {
            push_dependency(output, "npm", name, value.as_str().map(str::to_owned), group, "package.json");
        }
    }
}

fn parse_cargo_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let Ok(value) = toml::from_str::<toml::Value>(contents) else { return; };
    walk_cargo_dependency_tables(&value, "", output);
}

fn walk_cargo_dependency_tables(value: &toml::Value, path: &str, output: &mut Vec<DependencyInfo>) {
    let Some(table) = value.as_table() else { return; };
    for (key, child) in table {
        let child_path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
        let known_dependency_context = path.is_empty() || path == "workspace" || path.starts_with("target.");
        let group = if known_dependency_context {
            match key.as_str() {
                "dependencies" => Some(if path == "workspace" { "workspace" } else { "runtime" }),
                "dev-dependencies" => Some("development"),
                "build-dependencies" => Some("build"),
                _ => None,
            }
        } else {
            None
        };
        if let Some(group) = group {
            if let Some(dependencies) = child.as_table() {
                for (name, value) in dependencies {
                    let version = value.as_str().map(str::to_owned)
                        .or_else(|| value.get("version").and_then(toml::Value::as_str).map(str::to_owned))
                        .or_else(|| value.get("workspace").and_then(toml::Value::as_bool)
                            .filter(|enabled| *enabled).map(|_| "workspace".to_owned()));
                    push_dependency(output, "cargo", name, version, group, "Cargo.toml");
                }
            }
        } else {
            walk_cargo_dependency_tables(child, &child_path, output);
        }
    }
}

fn parse_python_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let Ok(value) = toml::from_str::<toml::Value>(contents) else { return; };
    if let Some(project) = value.get("project") {
        if let Some(items) = project.get("dependencies").and_then(toml::Value::as_array) {
            for item in items.iter().filter_map(toml::Value::as_str) {
                let (name, version) = parse_pep508_requirement(item);
                push_dependency(output, "pypi", &name, version, "runtime", "pyproject.toml");
            }
        }
        if let Some(groups) = project.get("optional-dependencies").and_then(toml::Value::as_table) {
            for (group, items) in groups {
                for item in items.as_array().into_iter().flatten().filter_map(toml::Value::as_str) {
                    let (name, version) = parse_pep508_requirement(item);
                    push_dependency(output, "pypi", &name, version, &format!("optional:{group}"), "pyproject.toml");
                }
            }
        }
    }
    if let Some(groups) = value.get("dependency-groups").and_then(toml::Value::as_table) {
        for (group, items) in groups {
            for item in items.as_array().into_iter().flatten().filter_map(toml::Value::as_str) {
                let (name, version) = parse_pep508_requirement(item);
                push_dependency(output, "pypi", &name, version, &format!("group:{group}"), "pyproject.toml");
            }
        }
    }
    if let Some(poetry) = value.get("tool").and_then(|tool| tool.get("poetry")) {
        for (table_name, group) in [("dependencies", "runtime"), ("dev-dependencies", "development")] {
            if let Some(table) = poetry.get(table_name).and_then(toml::Value::as_table) {
                for (name, specification) in table {
                    if name.eq_ignore_ascii_case("python") { continue; }
                    let version = specification.as_str().map(str::to_owned)
                        .or_else(|| specification.get("version").and_then(toml::Value::as_str).map(str::to_owned));
                    push_dependency(output, "pypi", name, version, group, "pyproject.toml");
                }
            }
        }
        if let Some(groups) = poetry.get("group").and_then(toml::Value::as_table) {
            for (group_name, group_value) in groups {
                if let Some(table) = group_value.get("dependencies").and_then(toml::Value::as_table) {
                    for (name, specification) in table {
                        let version = specification.as_str().map(str::to_owned)
                            .or_else(|| specification.get("version").and_then(toml::Value::as_str).map(str::to_owned));
                        push_dependency(output, "pypi", name, version,
                            &format!("poetry:{group_name}"), "pyproject.toml");
                    }
                }
            }
        }
    }
}

fn parse_pep508_requirement(requirement: &str) -> (String, Option<String>) {
    let value = requirement.trim();
    let end = value.find(|ch: char| ch.is_ascii_whitespace()
        || matches!(ch, '[' | '<' | '>' | '=' | '!' | '~' | ';')).unwrap_or(value.len());
    let name = value[..end].trim().to_owned();
    let version = value[end..].trim();
    (name, if version.is_empty() { None } else { Some(version.to_owned()) })
}

fn parse_pipfile_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let Ok(value) = toml::from_str::<toml::Value>(contents) else { return; };
    for (section, group) in [("packages", "runtime"), ("dev-packages", "development")] {
        if let Some(table) = value.get(section).and_then(toml::Value::as_table) {
            for (name, specification) in table {
                let version = specification.as_str().map(str::to_owned)
                    .or_else(|| specification.get("version").and_then(toml::Value::as_str).map(str::to_owned));
                push_dependency(output, "pypi", name, version, group, "Pipfile");
            }
        }
    }
}

fn parse_maven_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let lower = contents.to_ascii_lowercase();
    let mut cursor = 0usize;
    while let Some(relative) = lower[cursor..].find("<dependency>") {
        let start = cursor + relative;
        let Some(end_relative) = lower[start..].find("</dependency>") else { break; };
        let end = start + end_relative;
        let block = &contents[start..end];
        let group_id = xml_element_text(block, "groupId");
        let artifact_id = xml_element_text(block, "artifactId");
        let version = xml_element_text(block, "version");
        let scope = xml_element_text(block, "scope").unwrap_or_else(|| "compile".to_owned());
        let in_management = lower[..start].rfind("<dependencymanagement")
            .is_some_and(|opening| lower[..start].rfind("</dependencymanagement>")
                .map(|closing| opening > closing).unwrap_or(true));
        if let (Some(group_id), Some(artifact_id)) = (group_id, artifact_id) {
            let group = if in_management { "managed" } else {
                match scope.to_ascii_lowercase().as_str() {
                    "test" => "test",
                    "provided" | "system" => "provided",
                    "runtime" => "runtime",
                    _ => "compile",
                }
            };
            push_dependency(output, "maven", &format!("{group_id}:{artifact_id}"), version, group, "pom.xml");
        }
        cursor = end + "</dependency>".len();
    }
}

fn parse_go_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let mut in_block = false;
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") { continue; }
        if trimmed.starts_with("require (") { in_block = true; continue; }
        if in_block && trimmed == ")" { in_block = false; continue; }
        let requirement = if let Some(rest) = trimmed.strip_prefix("require ") {
            Some(rest)
        } else if in_block { Some(trimmed) } else { None };
        let Some(requirement) = requirement else { continue; };
        let fields: Vec<&str> = requirement.split_whitespace().collect();
        if fields.len() < 2 { continue; }
        let indirect = requirement.contains("// indirect");
        push_dependency(output, "go", fields[0], Some(fields[1].to_owned()),
            if indirect { "indirect" } else { "runtime" }, "go.mod");
    }
}

fn parse_gradle_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") { continue; }
        let lower = trimmed.to_ascii_lowercase();
        let group = [
            ("testimplementation", "test"), ("testcompileonly", "test"),
            ("testruntimeonly", "test"), ("implementation", "runtime"),
            ("api", "api"), ("compileonly", "compile-only"),
            ("runtimeonly", "runtime-only"), ("kapt", "build"), ("ksp", "build"),
        ].iter().find(|(prefix, _)| lower.starts_with(prefix)).map(|(_, group)| *group);
        if let Some(group) = group {
            if let Some(coordinate) = quoted_strings(trimmed).into_iter()
                .find(|value| value.split(':').count() >= 2)
            {
                let parts: Vec<&str> = coordinate.split(':').collect();
                push_dependency(output, "maven", &format!("{}:{}", parts[0], parts[1]),
                    parts.get(2).map(|value| (*value).to_owned()), group, "Gradle build file");
            }
        }
        if lower.contains("id(") || lower.starts_with("id ") {
            if let Some(plugin) = quoted_strings(trimmed).into_iter().next() {
                push_dependency(output, "gradle-plugin", &plugin, None, "plugin", "Gradle settings/build file");
            }
        }
    }
}

fn parse_nuget_dependencies(file_name: &str, contents: &str, output: &mut Vec<DependencyInfo>) {
    let lower = contents.to_ascii_lowercase();
    let mut cursor = 0usize;
    while let Some(relative) = lower[cursor..].find("<packagereference") {
        let start = cursor + relative;
        let Some(end_relative) = contents[start..].find('>') else { break; };
        let end = start + end_relative;
        let tag = &contents[start..=end];
        let name = xml_attribute(tag, "Include").or_else(|| xml_attribute(tag, "Update"));
        let mut version = xml_attribute(tag, "Version");
        if version.is_none() {
            if let Some(close) = lower[end..].find("</packagereference>") {
                version = xml_element_text(&contents[end..end + close], "Version");
            }
        }
        if let Some(name) = name {
            push_dependency(output, "nuget", &name, version, "runtime", file_name);
        }
        cursor = end + 1;
    }
}

fn xml_attribute(tag: &str, attribute: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{}=", attribute.to_ascii_lowercase());
    let index = lower.find(&needle)? + needle.len();
    let rest = tag[index..].trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' { return None; }
    let value = &rest[1..];
    Some(value[..value.find(quote)?].to_owned())
}

fn xml_element_text(contents: &str, element: &str) -> Option<String> {
    let lower = contents.to_ascii_lowercase();
    let start = lower.find(&format!("<{}>", element.to_ascii_lowercase()))?
        + element.len() + 2;
    let end = lower[start..].find(&format!("</{}>", element.to_ascii_lowercase()))? + start;
    Some(contents[start..end].trim().to_owned())
}

fn parse_pub_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let mut section: Option<&str> = None;
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') { continue; }
        if !line.starts_with(' ') && !line.starts_with('\t') {
            section = match trimmed.split_once(':').map(|(key, _)| key.trim()) {
                Some("dependencies") => Some("runtime"),
                Some("dev_dependencies") => Some("development"),
                Some("dependency_overrides") => Some("override"),
                _ => None,
            };
            continue;
        }
        let Some(group) = section else { continue; };
        let Some((name, value)) = trimmed.split_once(':') else { continue; };
        if matches!(name.trim(), "sdk" | "path" | "git" | "hosted") { continue; }
        let version = value.trim().trim_matches('"').trim_matches('\'');
        push_dependency(output, "pub", name.trim(),
            if version.is_empty() { None } else { Some(version.to_owned()) },
            group, "pubspec.yaml");
    }
}


fn analyse_technology_inventory(files: &[FileEntry]) -> (Vec<DependencyInfo>, Vec<TechnologyInfo>) {
    let mut dependencies = Vec::<DependencyInfo>::new();
    for file in files {
        if file.size > 1024 * 1024 { continue; }
        let Some(file_name) = file.path.file_name().and_then(|name| name.to_str()) else { continue; };
        let lower = file_name.to_ascii_lowercase();
        let supported = matches!(lower.as_str(),
            "package.json" | "cargo.toml" | "pyproject.toml" | "pipfile" | "pom.xml" | "go.mod" |
            "build.gradle" | "build.gradle.kts" | "pubspec.yaml")
            || matches!(file.path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase).as_deref(),
                Some("csproj" | "fsproj" | "vbproj"));
        if !supported { continue; }
        if let Some(contents) = read_small_manifest(&file.path, 1024 * 1024) {
            parse_dependency_manifest(file_name, &contents, &mut dependencies);
        }
    }
    dependencies.sort_by(|a, b| a.ecosystem.cmp(&b.ecosystem)
        .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        .then_with(|| a.group.cmp(&b.group))
        .then_with(|| a.manifest.cmp(&b.manifest)));
    dependencies.dedup_by(|a, b| a.ecosystem == b.ecosystem
        && a.name.eq_ignore_ascii_case(&b.name) && a.group == b.group && a.manifest == b.manifest);

    let mut technologies = BTreeMap::<String, TechnologyInfo>::new();
    for dependency in &dependencies {
        for rule in TECHNOLOGY_RULES.iter().filter(|rule| {
            rule.ecosystem == dependency.ecosystem && dependency_matches_rule(&dependency.name, rule.dependency)
        }) {
            record_technology(&mut technologies, rule.name, rule.category, "Declared",
                format!("{} declared in {} ({}){}", dependency.name, dependency.manifest,
                    dependency.group, dependency.version_requirement.as_deref()
                        .map(|v| format!(" · {v}")).unwrap_or_default()));
        }
    }
    record_configured_technologies(files, &mut technologies);
    if let Some(pubspec) = files.iter().find(|file| {
        file.path.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("pubspec.yaml"))
    }) {
        if let Some(contents) = read_small_manifest(&pubspec.path, 512 * 1024) {
            if contents.lines().any(|line| line.trim().eq_ignore_ascii_case("sdk: flutter")) {
                record_technology(&mut technologies, "Flutter", "UI framework", "Declared",
                    "Flutter SDK dependency declared in pubspec.yaml".to_owned());
            }
        }
    }
    for technology in technologies.values_mut() {
        technology.evidence.sort();
    }
    (dependencies, technologies.into_values().collect())
}

fn record_configured_technologies(files: &[FileEntry], technologies: &mut BTreeMap<String, TechnologyInfo>) {
    for file in files {
        let Some(name) = file.path.file_name().and_then(|name| name.to_str()) else { continue; };
        let lower = name.to_ascii_lowercase();
        let config = match lower.as_str() {
            "project.godot" => Some(("Godot", "Game engine")),
            "wails.json" | "wails.toml" => Some(("Wails", "Desktop framework")),
            "angular.json" => Some(("Angular", "Web framework")),
            "vite.config.js" | "vite.config.ts" | "vite.config.mjs" | "vite.config.mts" | "vite.config.cjs" | "vite.config.cts" => Some(("Vite", "Build tool")),
            "webpack.config.js" | "webpack.config.ts" | "webpack.config.mjs" | "webpack.config.cjs" => Some(("Webpack", "Build tool")),
            "tailwind.config.js" | "tailwind.config.ts" | "tailwind.config.cjs" | "tailwind.config.mjs" => Some(("Tailwind CSS", "Styling")),
            "next.config.js" | "next.config.ts" | "next.config.mjs" | "next.config.mts" => Some(("Next.js", "Web framework")),
            "astro.config.js" | "astro.config.ts" | "astro.config.mjs" => Some(("Astro", "Web framework")),
            "nuxt.config.js" | "nuxt.config.ts" => Some(("Nuxt", "Web framework")),
            "svelte.config.js" | "svelte.config.ts" => Some(("Svelte", "UI framework")),
            _ => None,
        };
        if let Some((technology, category)) = config {
            record_technology(technologies, technology, category, "Configured",
                format!("Configuration file: {name}"));
        }
    }
}

fn record_technology(technologies: &mut BTreeMap<String, TechnologyInfo>, name: &str,
    category: &str, confidence: &str, evidence: String) {
    let entry = technologies.entry(name.to_ascii_lowercase()).or_insert_with(|| TechnologyInfo {
        name: name.to_owned(), category: category.to_owned(),
        confidence: confidence.to_owned(), evidence: Vec::new(),
    });
    if entry.confidence != confidence && !entry.confidence.contains(confidence) {
        entry.confidence = format!("{} + {confidence}", entry.confidence);
    }
    if !entry.evidence.contains(&evidence) { entry.evidence.push(evidence); }
}

fn dependency_matches_rule(name: &str, rule: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    let rule = rule.trim().to_ascii_lowercase();
    rule.strip_suffix('*').map(|prefix| name.starts_with(prefix)).unwrap_or(name == rule)
}

fn parse_dependency_manifest(file_name: &str, contents: &str, output: &mut Vec<DependencyInfo>) {
    let lower = file_name.to_ascii_lowercase();
    match lower.as_str() {
        "package.json" => parse_json_dependencies(contents, output),
        "cargo.toml" => parse_cargo_dependencies(contents, output),
        "pyproject.toml" => parse_python_dependencies(contents, output),
        "go.mod" => parse_go_dependencies(contents, output),
        "build.gradle" | "build.gradle.kts" => parse_gradle_dependencies(contents, output),
        "pubspec.yaml" => parse_pub_dependencies(contents, output),
        _ if [".csproj", ".fsproj", ".vbproj"].iter().any(|ext| lower.ends_with(ext)) =>
            parse_nuget_dependencies(file_name, contents, output),
        _ => {}
    }
}

fn push_dependency(output: &mut Vec<DependencyInfo>, ecosystem: &str, name: &str,
    version: Option<String>, group: &str, manifest: &str) {
    let name = name.trim();
    if name.is_empty() { return; }
    output.push(DependencyInfo {
        name: name.to_owned(),
        version_requirement: version.filter(|value| !value.trim().is_empty()),
        ecosystem: ecosystem.to_owned(), group: group.to_owned(), manifest: manifest.to_owned(),
    });
}

fn parse_json_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(contents) else { return; };
    for (field, group) in [
        ("dependencies", "runtime"), ("devDependencies", "development"),
        ("peerDependencies", "peer"), ("optionalDependencies", "optional"),
    ] {
        if let Some(table) = json.get(field).and_then(serde_json::Value::as_object) {
            for (name, value) in table {
                push_dependency(output, "npm", name, value.as_str().map(str::to_owned), group, "package.json");
            }
        }
    }
}

fn parse_cargo_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    if let Ok(value) = toml::from_str::<toml::Value>(contents) {
        walk_cargo_dependency_tables(&value, "", output);
    }
}

fn walk_cargo_dependency_tables(value: &toml::Value, path: &str, output: &mut Vec<DependencyInfo>) {
    let Some(table) = value.as_table() else { return; };
    for (key, child) in table {
        let child_path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
        let group = match key.as_str() {
            "dependencies" => Some(if path.contains("workspace") { "workspace" } else { "runtime" }),
            "dev-dependencies" => Some("development"),
            "build-dependencies" => Some("build"),
            _ => None,
        };
        if let Some(group) = group {
            if let Some(deps) = child.as_table() {
                for (name, value) in deps {
                    let version = value.as_str().map(str::to_owned)
                        .or_else(|| value.get("version").and_then(toml::Value::as_str).map(str::to_owned))
                        .or_else(|| value.get("workspace").and_then(toml::Value::as_bool)
                            .filter(|enabled| *enabled).map(|_| "workspace".to_owned()));
                    push_dependency(output, "cargo", name, version, group, "Cargo.toml");
                }
            }
        } else {
            walk_cargo_dependency_tables(child, &child_path, output);
        }
    }
}

fn parse_python_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let Ok(value) = toml::from_str::<toml::Value>(contents) else { return; };
    if let Some(project) = value.get("project") {
        if let Some(items) = project.get("dependencies").and_then(toml::Value::as_array) {
            for item in items.iter().filter_map(toml::Value::as_str) {
                let (name, version) = parse_pep508_requirement(item);
                push_dependency(output, "pypi", &name, version, "runtime", "pyproject.toml");
            }
        }
        if let Some(groups) = project.get("optional-dependencies").and_then(toml::Value::as_table) {
            for (group, items) in groups {
                for item in items.as_array().into_iter().flatten().filter_map(toml::Value::as_str) {
                    let (name, version) = parse_pep508_requirement(item);
                    push_dependency(output, "pypi", &name, version, &format!("optional:{group}"), "pyproject.toml");
                }
            }
        }
    }
    if let Some(groups) = value.get("dependency-groups").and_then(toml::Value::as_table) {
        for (group, items) in groups {
            for item in items.as_array().into_iter().flatten().filter_map(toml::Value::as_str) {
                let (name, version) = parse_pep508_requirement(item);
                push_dependency(output, "pypi", &name, version, &format!("group:{group}"), "pyproject.toml");
            }
        }
    }
    if let Some(poetry) = value.get("tool").and_then(|tool| tool.get("poetry")) {
        for (key, group) in [("dependencies", "runtime"), ("dev-dependencies", "development")] {
            if let Some(table) = poetry.get(key).and_then(toml::Value::as_table) {
                for (name, specification) in table {
                    if name.eq_ignore_ascii_case("python") { continue; }
                    let version = specification.as_str().map(str::to_owned)
                        .or_else(|| specification.get("version").and_then(toml::Value::as_str).map(str::to_owned));
                    push_dependency(output, "pypi", name, version, group, "pyproject.toml");
                }
            }
        }
    }
}

fn parse_pep508_requirement(requirement: &str) -> (String, Option<String>) {
    let value = requirement.trim();
    let end = value.find(|ch: char| ch.is_ascii_whitespace()
        || matches!(ch, '[' | '<' | '>' | '=' | '!' | '~' | ';')).unwrap_or(value.len());
    let name = value[..end].trim().to_owned();
    let version = value[end..].trim();
    (name, if version.is_empty() { None } else { Some(version.to_owned()) })
}

fn parse_go_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let mut in_block = false;
    for line in contents.lines() {
        let value = line.trim();
        if value.is_empty() || value.starts_with("//") { continue; }
        if value.starts_with("require (") { in_block = true; continue; }
        if in_block && value == ")" { in_block = false; continue; }
        let requirement = value.strip_prefix("require ").or_else(|| if in_block { Some(value) } else { None });
        let Some(requirement) = requirement else { continue; };
        let fields: Vec<&str> = requirement.split_whitespace().collect();
        if fields.len() < 2 { continue; }
        let indirect = requirement.contains("// indirect");
        push_dependency(output, "go", fields[0], Some(fields[1].to_owned()),
            if indirect { "indirect" } else { "runtime" }, "go.mod");
    }
}

fn parse_gradle_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    for line in contents.lines() {
        let value = line.trim();
        if value.starts_with("//") { continue; }
        let lower = value.to_ascii_lowercase();
        let configuration = [
            ("testimplementation", "test"), ("testcompileonly", "test"),
            ("testruntimeonly", "test"), ("implementation", "runtime"),
            ("api", "api"), ("compileonly", "compile-only"),
            ("runtimeonly", "runtime-only"), ("kapt", "build"), ("ksp", "build"),
        ].iter().find(|(prefix, _)| lower.starts_with(prefix)).map(|(_, group)| *group);
        if let Some(group) = configuration {
            if let Some(coordinate) = quoted_strings(value).into_iter().find(|item| item.split(':').count() >= 2) {
                let parts: Vec<&str> = coordinate.split(':').collect();
                push_dependency(output, "maven", &format!("{}:{}", parts[0], parts[1]),
                    parts.get(2).map(|version| (*version).to_owned()), group, "Gradle build file");
            }
        }
        if lower.starts_with("id(") || lower.starts_with("id ") {
            if let Some(plugin) = quoted_strings(value).into_iter().next() {
                push_dependency(output, "gradle-plugin", &plugin, None, "plugin", "Gradle build file");
            }
        }
    }
}

fn parse_nuget_dependencies(file_name: &str, contents: &str, output: &mut Vec<DependencyInfo>) {
    let lower = contents.to_ascii_lowercase();
    let mut cursor = 0usize;
    while let Some(relative) = lower[cursor..].find("<packagereference") {
        let start = cursor + relative;
        let Some(offset) = contents[start..].find('>') else { break; };
        let end = start + offset;
        let tag = &contents[start..=end];
        let name = xml_attribute(tag, "Include").or_else(|| xml_attribute(tag, "Update"));
        let mut version = xml_attribute(tag, "Version");
        if version.is_none() {
            if let Some(close) = lower[end..].find("</packagereference>") {
                version = xml_element_text(&contents[end..end + close], "Version");
            }
        }
        if let Some(name) = name {
            push_dependency(output, "nuget", &name, version, "runtime", file_name);
        }
        cursor = end + 1;
    }
}

fn xml_attribute(tag: &str, attribute: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let index = lower.find(&format!("{}=", attribute.to_ascii_lowercase()))?;
    let rest = tag[index + attribute.len() + 1..].trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' { return None; }
    let value = &rest[1..];
    Some(value[..value.find(quote)?].to_owned())
}

fn xml_element_text(contents: &str, element: &str) -> Option<String> {
    let lower = contents.to_ascii_lowercase();
    let open = format!("<{}>", element.to_ascii_lowercase());
    let close = format!("</{}>", element.to_ascii_lowercase());
    let start = lower.find(&open)? + open.len();
    let end = lower[start..].find(&close)? + start;
    Some(contents[start..end].trim().to_owned())
}

fn parse_pub_dependencies(contents: &str, output: &mut Vec<DependencyInfo>) {
    let mut section: Option<&str> = None;
    for line in contents.lines() {
        let value = line.trim();
        if value.is_empty() || value.starts_with('#') { continue; }
        if !line.starts_with(' ') && !line.starts_with('\t') {
            section = match value.split_once(':').map(|(key, _)| key.trim()) {
                Some("dependencies") => Some("runtime"),
                Some("dev_dependencies") => Some("development"),
                Some("dependency_overrides") => Some("override"),
                _ => None,
            };
            continue;
        }
        let Some(group) = section else { continue; };
        let Some((name, version)) = value.split_once(':') else { continue; };
        if matches!(name.trim(), "sdk" | "path" | "git" | "hosted") { continue; }
        let version = version.trim().trim_matches('"').trim_matches('\'');
        push_dependency(output, "pub", name.trim(),
            if version.is_empty() { None } else { Some(version.to_owned()) },
            group, "pubspec.yaml");
    }
}

fn analyse_project_files(files: &[FileEntry]) -> (Vec<LanguageStat>, Vec<FileCodeStat>) {
    let analysis_files: Vec<&FileEntry> = files.iter()
        .filter(|file| file.analysis_eligible)
        .collect();
    if analysis_files.is_empty() { return (Vec::new(), Vec::new()); }
    let paths: Vec<PathBuf> = analysis_files.iter().map(|file| file.path.clone()).collect();
    let file_sizes: HashMap<PathBuf, u64> = analysis_files.iter()
        .map(|file| (file.path.clone(), file.size))
        .collect();
    let mut languages = Languages::new();
    languages.get_statistics(&paths, &[], &Config::default());

    let mut result = Vec::new();
    let mut per_file = BTreeMap::<PathBuf, FileCodeStat>::new();
    for (language_type, language) in languages.iter() {
        let name = format!("{language_type:?}");
        let summarised = language.summarise();
        let bytes = language.reports.iter()
            .map(|report| file_sizes.get(&report.name).copied().unwrap_or(0))
            .sum();

        // Preserve file-level Tokei reports. `summarise()` includes embedded
        // language blobs, so a mixed HTML/CSS/JS file still receives one useful
        // physical-file ranking rather than several duplicated rows.
        if is_primary_language(&name) {
            for report in &language.reports {
                let file_stats = report.stats.summarise();
                if file_stats.code == 0 { continue; }
                let file_stat = FileCodeStat {
                    path: report.name.clone(),
                    language: name.clone(),
                    code_lines: file_stats.code,
                    total_lines: file_stats.code + file_stats.comments + file_stats.blanks,
                    bytes: file_sizes.get(&report.name).copied().unwrap_or(0),
                };
                let replace = per_file.get(&report.name)
                    .map(|current| file_stat.code_lines > current.code_lines)
                    .unwrap_or(true);
                if replace {
                    per_file.insert(report.name.clone(), file_stat);
                }
            }
        }

        let stat = LanguageStat {
            name,
            files: language.reports.len(),
            code_lines: summarised.code,
            comment_lines: summarised.comments,
            blank_lines: summarised.blanks,
            bytes,
            projects_using: 0,
            projects_dominant: 0,
        };
        if stat.files > 0 || stat.code_lines > 0 {
            result.push(stat);
        }
    }
    result.sort_by(|a, b| b.code_lines.cmp(&a.code_lines).then_with(|| a.name.cmp(&b.name)));

    let mut largest_files: Vec<FileCodeStat> = per_file.into_values().collect();
    largest_files.sort_by(|a, b| b.code_lines.cmp(&a.code_lines).then_with(|| a.path.cmp(&b.path)));
    largest_files.truncate(MAX_LARGEST_FILES_PER_PROJECT);

    (result, largest_files)
}

fn aggregate_languages(projects: &[ProjectInfo]) -> Vec<LanguageStat> {
    let mut totals = BTreeMap::<String, LanguageStat>::new();
    for project in projects {
        for language in &project.languages {
            let total = totals.entry(language.name.clone()).or_insert_with(|| LanguageStat {
                name: language.name.clone(), ..LanguageStat::default()
            });
            total.files += language.files;
            total.code_lines += language.code_lines;
            total.comment_lines += language.comment_lines;
            total.blank_lines += language.blank_lines;
            total.bytes = total.bytes.saturating_add(language.bytes);
            total.projects_using += 1;
        }
        if let Some(dominant) = &project.dominant_language {
            if let Some(total) = totals.get_mut(dominant) {
                total.projects_dominant += 1;
            }
        }
    }
    let mut result: Vec<LanguageStat> = totals.into_values().collect();
    result.sort_by(|a, b| b.projects_using.cmp(&a.projects_using)
        .then_with(|| b.code_lines.cmp(&a.code_lines))
        .then_with(|| a.name.cmp(&b.name)));
    result
}

fn aggregate_frameworks(projects: &[ProjectInfo]) -> Vec<(String, usize)> {
    let mut counts = BTreeMap::<String, usize>::new();
    for project in projects {
        for framework in &project.frameworks {
            *counts.entry(framework.clone()).or_default() += 1;
        }
    }
    let mut result: Vec<(String, usize)> = counts.into_iter().collect();
    result.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    result
}

fn is_primary_language(name: &str) -> bool {
    !matches!(name.to_lowercase().as_str(),
        "markdown"|"json"|"json5"|"toml"|"yaml"|"xml"|"csv"|"ini"|"properties"|
        "text"|"rst"|"asciidoc"|"git config"|"gitignore"|"editorconfig"|"dotenv"|
        "dockerfile"|"makefile"|"cmake"|"moduledef"|"licenses"
    )
}

fn find_git_root(path: &Path) -> Option<PathBuf> {
    path.ancestors().find(|ancestor| ancestor.join(".git").exists()).map(Path::to_path_buf)
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_secs()).unwrap_or(0)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_analysis_filter_keeps_source_web_config_and_markdown_files() {
        for path in [
            "main.py", "main.rs", "server.go", "script.PS1", "frontend.css", "frontend.ts",
            "component.tsx", "index.html", "manifest.json", "config.yaml", "settings.toml",
            "README.md", "Makefile", "CMakeLists.txt",
        ] {
            let path = Path::new(path);
            assert!(!is_pre_analysis_excluded(path), "unexpected exclusion: {}", path.display());
            assert!(is_tokei_extension_or_name(path), "expected Tokei input: {}", path.display());
        }
        for path in ["frontend.mts", "frontend.cts", "component.TSX", "page.HTML",
            "theme.CSS", "data.JSON", "config.YAML", "project.TOML", "guide.MD"] {
            assert!(!is_pre_analysis_excluded(Path::new(path)), "unexpected exclusion: {path}");
            assert!(is_tokei_extension_or_name(Path::new(path)), "expected Tokei input: {path}");
        }
    }

    #[test]
    fn pre_analysis_filter_rejects_subtitles_media_documents_and_generic_text() {
        for path in [
            "captions.srt", "captions.vtt", "subtitles.ass", "subtitles.ssa", "captions.sub",
            "movie.mp4", "clip.mkv", "song.mp3", "recording.wav", "photo.png", "cover.webp",
            "scan.pdf", "book.docx", "archive.zip", "archive.7z", "font.woff2", "notes.txt",
            "debug.log", "export.csv", "tabular.tsv",
        ] {
            let path = Path::new(path);
            assert!(is_pre_analysis_excluded(path), "expected exclusion: {}", path.display());
            assert!(!is_tokei_extension_or_name(path), "excluded path reached Tokei: {}", path.display());
        }
    }

    #[test]
    fn requirements_txt_is_metadata_only_and_never_sent_to_tokei() {
        let path = Path::new("requirements.txt");
        assert!(is_metadata_only_manifest(path));
        assert!(is_pre_analysis_excluded(path));
        assert!(!is_tokei_extension_or_name(path));
        assert_eq!(marker_for_file(path).as_deref(), Some("Python dependency manifest"));
    }

    #[test]
    fn drive_roots_are_detected_without_treating_normal_folders_as_roots() {
        assert!(is_drive_root_path(Path::new(r"D:\")));
        assert!(is_drive_root_path(Path::new(r"C:\")));
        assert!(is_drive_root_path(Path::new(r"\\?\D:\")));
        assert!(!is_drive_root_path(Path::new(r"D:\Projects")));
    }

    #[test]
    fn project_fingerprint_is_stable_and_changes_with_file_metadata() {
        let file = FileEntry {
            path: PathBuf::from(r"D:\Projects\App\main.rs"),
            size: 128,
            modified_unix: Some(100),
            modified_nanos: Some(100_000_000_123),
            analysis_eligible: true,
        };
        let first = fingerprint_files(std::slice::from_ref(&file), &["Cargo manifest".to_owned()]);
        let second = fingerprint_files(std::slice::from_ref(&file), &["Cargo manifest".to_owned()]);
        assert_eq!(first, second);

        let changed_size = FileEntry { size: 129, ..file.clone() };
        let third = fingerprint_files(&[changed_size], &["Cargo manifest".to_owned()]);
        assert_ne!(first, third);

        let changed_timestamp = FileEntry { modified_nanos: Some(100_000_000_124), ..file };
        let fourth = fingerprint_files(&[changed_timestamp], &["Cargo manifest".to_owned()]);
        assert_ne!(first, fourth);
    }

    #[test]
    fn recognises_common_project_manifests() {
        assert_eq!(marker_for_file(Path::new("/workspace/app/Cargo.toml")).as_deref(), Some("Cargo manifest"));
        assert_eq!(marker_for_file(Path::new("/workspace/app/go.mod")).as_deref(), Some("Go module / workspace"));
        assert_eq!(marker_for_file(Path::new("/workspace/app/pyproject.toml")).as_deref(), Some("Python project manifest"));
        assert_eq!(marker_for_file(Path::new("/workspace/app/package.json")).as_deref(), Some("Node.js manifest / workspace"));
        assert_eq!(marker_for_file(Path::new("/workspace/downloads/index.html")), None);
    }

    #[test]
    fn dominant_language_excludes_docs_and_configuration_but_keeps_markup() {
        assert!(is_primary_language("Python"));
        assert!(is_primary_language("HTML"));
        assert!(is_primary_language("CSS"));
        assert!(is_primary_language("PowerShell"));
        assert!(!is_primary_language("Markdown"));
        assert!(!is_primary_language("JSON"));
        assert!(!is_primary_language("TOML"));
    }

    #[test]
    fn parses_npm_dependencies_by_group_and_matches_exact_package_names() {
        let manifest = r#"{
            "dependencies": {"react": "^19.0.0", "preact": "^10.0.0", "express": "^5"},
            "devDependencies": {"vite": "^6", "vitest": "^3"},
            "peerDependencies": {"@angular/core": "^19"}
        }"#;
        let mut dependencies = Vec::new();
        parse_json_dependencies(manifest, &mut dependencies);
        assert_eq!(dependencies.len(), 5);
        assert!(dependencies.iter().any(|dependency| dependency.name == "react" && dependency.group == "runtime"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "vite" && dependency.group == "development"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "@angular/core" && dependency.group == "peer"));

        let mut technologies = BTreeMap::new();
        for dependency in &dependencies {
            for rule in TECHNOLOGY_RULES.iter().filter(|rule| {
                rule.ecosystem == dependency.ecosystem && dependency_matches_rule(&dependency.name, rule.dependency)
            }) {
                record_technology(&mut technologies, rule.name, rule.category, "Declared", dependency.name.clone());
            }
        }
        assert!(technologies.contains_key("react"));
        assert!(technologies.contains_key("vite"));
        assert!(technologies.contains_key("angular"));
        assert!(!technologies.contains_key("preact"), "similar package names must not create false positives");
    }

    #[test]
    fn parses_cargo_runtime_development_and_target_dependencies() {
        let manifest = r#"
[dependencies]
tokio = "1.38"
eframe = { version = "0.28", features = ["glow"] }

[dev-dependencies]
proptest = "1.5"

[target.'cfg(target_os = "windows")'.dependencies]
windows = "0.58"
"#;
        let mut dependencies = Vec::new();
        parse_cargo_dependencies(manifest, &mut dependencies);
        assert!(dependencies.iter().any(|dependency| dependency.name == "tokio" && dependency.group == "runtime"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "eframe" && dependency.version_requirement.as_deref() == Some("0.28")));
        assert!(dependencies.iter().any(|dependency| dependency.name == "proptest" && dependency.group == "development"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "windows"));
    }

    #[test]
    fn parses_python_pep508_and_optional_dependency_groups() {
        let manifest = r#"
[project]
dependencies = ["FastAPI>=0.110", "SQLAlchemy[asyncio]>=2", "pre-commit"]

[project.optional-dependencies]
dev = ["pytest>=8"]

[tool.poetry.dependencies]
python = "^3.12"
pydantic = "^2.0"

[tool.poetry.group.dev.dependencies]
ruff = "^0.9"
"#;
        let mut dependencies = Vec::new();
        parse_python_dependencies(manifest, &mut dependencies);
        assert!(dependencies.iter().any(|dependency| dependency.name == "FastAPI" && dependency.version_requirement.as_deref() == Some(">=0.110")));
        assert!(dependencies.iter().any(|dependency| dependency.name == "SQLAlchemy" && dependency.group == "runtime"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "pytest" && dependency.group == "optional:dev"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "pydantic" && dependency.group == "runtime"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "ruff" && dependency.group == "poetry:dev"));
        assert!(!dependencies.iter().any(|dependency| dependency.name == "python"));
    }

    #[test]
    fn parses_pipfile_and_maven_direct_dependency_declarations() {
        let pipfile = r#"
[packages]
django = ">=5"
requests = "*"

[dev-packages]
pytest = ">=8"
"#;
        let mut python = Vec::new();
        parse_pipfile_dependencies(pipfile, &mut python);
        assert!(python.iter().any(|dependency| dependency.name == "django" && dependency.group == "runtime"));
        assert!(python.iter().any(|dependency| dependency.name == "pytest" && dependency.group == "development"));

        let pom = r#"<project><dependencies>
            <dependency><groupId>org.springframework.boot</groupId><artifactId>spring-boot-starter-web</artifactId><version>3.3.0</version></dependency>
            <dependency><groupId>org.junit.jupiter</groupId><artifactId>junit-jupiter</artifactId><version>5.10</version><scope>test</scope></dependency>
        </dependencies><dependencyManagement><dependencies>
            <dependency><groupId>org.springframework.boot</groupId><artifactId>spring-boot-dependencies</artifactId><version>3.3.0</version><type>pom</type></dependency>
        </dependencies></dependencyManagement></project>"#;
        let mut java = Vec::new();
        parse_maven_dependencies(pom, &mut java);
        assert!(java.iter().any(|dependency| dependency.name == "org.springframework.boot:spring-boot-starter-web" && dependency.group == "compile"));
        assert!(java.iter().any(|dependency| dependency.name == "org.junit.jupiter:junit-jupiter" && dependency.group == "test"));
        assert!(java.iter().any(|dependency| dependency.name == "org.springframework.boot:spring-boot-dependencies" && dependency.group == "managed"));
    }

    #[test]
    fn parses_go_direct_and_indirect_dependencies() {
        let manifest = r#"
module example.test/service

go 1.23

require (
    github.com/gin-gonic/gin v1.10.0
    github.com/example/helper v0.2.0 // indirect
)
require github.com/spf13/cobra v1.8.0
"#;
        let mut dependencies = Vec::new();
        parse_go_dependencies(manifest, &mut dependencies);
        assert!(dependencies.iter().any(|dependency| dependency.name == "github.com/gin-gonic/gin" && dependency.group == "runtime"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "github.com/example/helper" && dependency.group == "indirect"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "github.com/spf13/cobra"));
    }

    #[test]
    fn parses_gradle_coordinates_and_dotnet_package_references() {
        let gradle = r#"
plugins { id("org.springframework.boot") version "3.3.0" }
dependencies {
    implementation("org.springframework.boot:spring-boot-starter-web:3.3.0")
    testImplementation("org.junit.jupiter:junit-jupiter:5.10")
}
"#;
        let mut dependencies = Vec::new();
        parse_gradle_dependencies(gradle, &mut dependencies);
        assert!(dependencies.iter().any(|dependency| dependency.name == "org.springframework.boot:spring-boot-starter-web" && dependency.version_requirement.as_deref() == Some("3.3.0")));
        assert!(dependencies.iter().any(|dependency| dependency.name == "org.junit.jupiter:junit-jupiter" && dependency.group == "test"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "org.springframework.boot" && dependency.group == "plugin"));

        let csproj = r#"<Project><ItemGroup><PackageReference Include="Avalonia" Version="11.0.0" /><PackageReference Include="Microsoft.EntityFrameworkCore"><Version>8.0.1</Version></PackageReference></ItemGroup></Project>"#;
        let mut nuget = Vec::new();
        parse_nuget_dependencies("App.csproj", csproj, &mut nuget);
        assert!(nuget.iter().any(|dependency| dependency.name == "Avalonia" && dependency.version_requirement.as_deref() == Some("11.0.0")));
        assert!(nuget.iter().any(|dependency| dependency.name == "Microsoft.EntityFrameworkCore" && dependency.version_requirement.as_deref() == Some("8.0.1")));
    }

    #[test]
    fn parses_pub_dependencies_without_treating_sdk_keys_as_packages() {
        let manifest = r#"
name: sample
dependencies:
  flutter:
    sdk: flutter
  flutter_riverpod: ^2.5.0
dev_dependencies:
  flutter_test:
    sdk: flutter
  mocktail: ^1.0.0
"#;
        let mut dependencies = Vec::new();
        parse_pub_dependencies(manifest, &mut dependencies);
        assert!(dependencies.iter().any(|dependency| dependency.name == "flutter"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "flutter_riverpod" && dependency.group == "runtime"));
        assert!(dependencies.iter().any(|dependency| dependency.name == "mocktail" && dependency.group == "development"));
        assert!(!dependencies.iter().any(|dependency| dependency.name == "sdk"));
    }

    #[test]
    fn technology_detection_uses_manifest_and_configuration_evidence() {
        let workspace = TestWorkspace::new();
        workspace.write("web/package.json", r#"{"dependencies":{"react":"^19"},"devDependencies":{"vite":"^6"}}"#);
        workspace.write("web/vite.config.ts", "export default {};\n");
        workspace.write("web/src/main.ts", "export const app = true;\n");
        workspace.write("web/src/view.ts", "export const view = true;\n");

        let snapshot = scan_test_workspace(workspace.path(), None);
        let project = snapshot.projects.iter()
            .find(|project| project.path == workspace.path().join("web"))
            .expect("manifest-backed web project should be discovered");
        assert!(project.dependencies.iter().any(|dependency| dependency.name == "react"));
        assert!(project.dependencies.iter().any(|dependency| dependency.name == "vite"));
        let react = project.technologies.iter().find(|technology| technology.name == "React").unwrap();
        let vite = project.technologies.iter().find(|technology| technology.name == "Vite").unwrap();
        assert!(react.confidence.contains("Declared"));
        assert!(react.evidence.iter().any(|evidence| evidence.contains("package.json")));
        assert!(vite.confidence.contains("Declared") && vite.confidence.contains("Configured"));
        assert!(vite.evidence.iter().any(|evidence| evidence.contains("vite.config.ts")));
        assert!(project.frameworks.contains(&"React".to_owned()));
        assert!(project.frameworks.contains(&"Vite".to_owned()));

        let second = scan_test_workspace(workspace.path(), Some(snapshot.clone()));
        assert_eq!(second.cache_hits, 1);
        let cached = second.projects.iter().find(|item| item.path == project.path).unwrap();
        assert_eq!(cached.dependencies.len(), project.dependencies.len());
        assert_eq!(cached.technologies.len(), project.technologies.len());
        assert_eq!(cached.technologies, project.technologies);

        let mut schema_seven = snapshot.clone();
        schema_seven.schema_version = 7;
        let rebuilt = scan_test_workspace(workspace.path(), Some(schema_seven));
        assert_eq!(rebuilt.cache_hits, 0, "schema-seven snapshots must be re-analysed for dependency intelligence");
    }

    #[test]
    fn requirements_txt_is_not_opened_as_a_dependency_inventory() {
        let mut dependencies = Vec::new();
        parse_dependency_manifest("requirements.txt", "Django>=5\nFastAPI>=0.1\n", &mut dependencies);
        assert!(dependencies.is_empty());
    }

    #[test]
    fn technology_registry_recognises_gradle_plugins_without_substring_scanning() {
        let mut dependencies = Vec::new();
        parse_gradle_dependencies(
            r#"plugins { id("org.springframework.boot") version "3.3.0" }"#,
            &mut dependencies,
        );
        let mut technologies = BTreeMap::new();
        for dependency in &dependencies {
            for rule in TECHNOLOGY_RULES.iter().filter(|rule| {
                rule.ecosystem == dependency.ecosystem && dependency_matches_rule(&dependency.name, rule.dependency)
            }) {
                record_technology(&mut technologies, rule.name, rule.category, "Declared", dependency.name.clone());
            }
        }
        assert!(technologies.contains_key("spring boot"));
    }

    #[test]
    fn language_presence_and_dominance_are_separate_metrics() {
        let mut first = ProjectInfo::default();
        first.dominant_language = Some("Go".to_owned());
        first.languages = vec![
            LanguageStat { name: "Python".to_owned(), code_lines: 20, ..LanguageStat::default() },
            LanguageStat { name: "Go".to_owned(), code_lines: 200, ..LanguageStat::default() },
        ];
        let mut second = ProjectInfo::default();
        second.dominant_language = Some("Python".to_owned());
        second.languages = vec![
            LanguageStat { name: "Python".to_owned(), code_lines: 80, ..LanguageStat::default() },
        ];

        let totals = aggregate_languages(&[first, second]);
        let python = totals.iter().find(|language| language.name == "Python").unwrap();
        let go = totals.iter().find(|language| language.name == "Go").unwrap();
        assert_eq!(python.projects_using, 2);
        assert_eq!(python.projects_dominant, 1);
        assert_eq!(go.projects_using, 1);
        assert_eq!(go.projects_dominant, 1);
    }

    #[test]
    fn classifies_wails_before_its_underlying_languages() {
        let markers = vec!["Go module".to_owned(), "Wails configuration".to_owned()];
        assert_eq!(project_kind(&markers), "Wails desktop application");
    }

    struct TestWorkspace {
        path: PathBuf,
    }

    impl TestWorkspace {
        fn new() -> Self {
            static NEXT_ID: std::sync::atomic::AtomicUsize =
                std::sync::atomic::AtomicUsize::new(0);
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "projectatlas-stabilisation-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create test workspace");
            let path = path.canonicalize().expect("canonicalize test workspace");
            Self { path }
        }

        fn write(&self, relative: &str, contents: &str) -> u64 {
            let path = self.path.join(relative);
            fs::create_dir_all(path.parent().expect("test file parent"))
                .expect("create test file parent");
            fs::write(&path, contents).expect("write test file");
            fs::metadata(path).expect("read test file metadata").len()
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TestWorkspace {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn scan_test_workspace(root: &Path, previous: Option<ScanSnapshot>) -> ScanSnapshot {
        let (tx, _rx) = std::sync::mpsc::channel();
        scan_roots(
            vec![root.to_path_buf()],
            previous,
            &tx,
            Arc::new(AtomicBool::new(false)),
        )
        .expect("test scan should complete")
    }

    #[test]
    fn real_scan_separates_filtered_and_oversized_files_and_keeps_totals_consistent() {
        let workspace = TestWorkspace::new();
        let app = workspace.path().join("app");

        let accepted = [
            ("app/Cargo.toml", "[package]\nname = \"filter-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
            ("app/src/main.rs", "fn main() { println!(\"hello\"); }\n"),
            ("app/frontend.ts", "export const answer: number = 42;\n"),
            ("app/component.tsx", "export const Card = () => <div>Card</div>;\n"),
            ("app/index.html", "<!doctype html><html><body><h1>Hello</h1></body></html>\n"),
            ("app/style.css", "body { color: navy; }\n"),
            ("app/data.json", "{\"enabled\": true}\n"),
            ("app/config.yaml", "enabled: true\n"),
            ("app/settings.toml", "enabled = true\n"),
            ("app/README.md", "# Fixture project\n"),
        ];
        let expected_bytes = accepted.iter()
            .copied()
            .map(|(path, contents)| {
                let full_path = workspace.path().join(path);
                fs::create_dir_all(full_path.parent().unwrap()).unwrap();
                fs::write(&full_path, contents).unwrap();
                contents.as_bytes().len() as u64
            })
            .fold(0u64, u64::saturating_add);

        let filtered = [
            "captions.srt", "captions.vtt", "subtitles.ass", "subtitles.ssa",
            "movie.mp4", "audio.mp3", "cover.png", "manual.pdf", "spec.docx",
            "archive.zip", "font.woff2", "notes.txt", "trace.log", "export.csv",
        ];
        for relative in filtered.iter().copied() {
            workspace.write(&format!("app/{relative}"), "this must never reach Tokei\n");
        }

        let oversized_path = app.join("oversized.rs");
        fs::create_dir_all(oversized_path.parent().unwrap()).unwrap();
        let oversized = fs::File::create(&oversized_path).unwrap();
        oversized.set_len(MAX_ANALYSED_FILE_BYTES + 1).unwrap();

        let first = scan_test_workspace(workspace.path(), None);
        assert_snapshot_totals_match_projects(&first);
        assert_eq!(first.diagnostics_version, 1);
        let measured_phases = first.traversal_duration_ms
            .saturating_add(first.project_grouping_duration_ms)
            .saturating_add(first.analysis_duration_ms);
        assert!(measured_phases <= first.scan_duration_ms);
        let project = first.projects.iter()
            .find(|project| project.path == app)
            .expect("manifest-backed project should be discovered");

        assert_eq!(first.projects.len(), 1);
        assert_eq!(project.files, accepted.len());
        assert_eq!(project.total_bytes, expected_bytes);
        assert_eq!(first.total_files, accepted.len());
        assert_eq!(first.total_bytes, expected_bytes);
        assert_eq!(first.prefiltered_files, filtered.len());
        assert_eq!(first.oversized_files, 1);
        assert_eq!(first.excluded_files, filtered.len() + 1);
        assert_eq!(
            project.code_lines,
            project.languages.iter()
                .filter(|language| is_primary_language(&language.name))
                .map(|language| language.code_lines)
                .fold(0usize, usize::saturating_add)
        );
        assert_eq!(first.total_code_lines, project.code_lines);
        assert!(project.largest_files.iter().all(|file| {
            let file_name = file.path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            !filtered.contains(&file_name) && file_name != "oversized.rs"
        }));

        // An unchanged second scan must produce the same user-visible totals while
        // reusing the cached project analysis.
        let mut schema_six_snapshot = first.clone();
        schema_six_snapshot.schema_version = 6;
        let migrated = scan_test_workspace(workspace.path(), Some(schema_six_snapshot));
        assert_eq!(migrated.cache_hits, 0, "schema-six projects must be re-evaluated under discovery schema seven");

        let second = scan_test_workspace(workspace.path(), Some(first.clone()));
        assert_eq!(second.cache_hits, 1);
        assert_eq!(second.projects.len(), first.projects.len());
        assert_eq!(second.total_files, first.total_files);
        assert_eq!(second.total_bytes, first.total_bytes);
        assert_eq!(second.total_code_lines, first.total_code_lines);
        assert_eq!(second.prefiltered_files, first.prefiltered_files);
        assert_eq!(second.oversized_files, first.oversized_files);
        assert_eq!(second.projects[0].files, first.projects[0].files);
        assert_eq!(second.projects[0].total_bytes, first.projects[0].total_bytes);
    }

    #[test]
    fn nested_project_files_are_owned_by_the_nearest_project_root() {
        let workspace = TestWorkspace::new();
        workspace.write(
            "apps/desktop/Cargo.toml",
            "[package]\nname = \"desktop-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        );
        workspace.write("apps/desktop/src/main.rs", "fn main() {}\n");
        workspace.write("apps/desktop/tools/web/package.json", "{\"name\":\"web-fixture\"}\n");
        workspace.write("apps/desktop/tools/web/src/main.ts", "export const value = 1;\n");

        let snapshot = scan_test_workspace(workspace.path(), None);
        assert_snapshot_totals_match_projects(&snapshot);
        let desktop_path = workspace.path().join("apps/desktop");
        let web_path = desktop_path.join("tools/web");
        let desktop = snapshot.projects.iter()
            .find(|project| project.path == desktop_path)
            .expect("outer project should be discovered");
        let web = snapshot.projects.iter()
            .find(|project| project.path == web_path)
            .expect("nested project should be discovered");

        assert_eq!(snapshot.projects.len(), 2);
        assert_eq!(desktop.files, 2, "outer project must not absorb nested files");
        assert_eq!(web.files, 2, "nested project must own its files");
        assert_eq!(snapshot.total_files, 4);
    }

    #[test]
    fn loose_source_files_are_partitioned_by_first_level_directory() {
        let workspace = TestWorkspace::new();
        workspace.write("scripts/build.py", "print('build')\n");
        workspace.write("scripts/cleanup.rs", "fn main() {}\n");
        workspace.write("tools/one.py", "print('one')\n");
        workspace.write("tools/two.py", "print('two')\n");
        workspace.write("docs/README.md", "# Notes\n");

        let snapshot = scan_test_workspace(workspace.path(), None);
        assert_snapshot_totals_match_projects(&snapshot);
        let scripts = workspace.path().join("scripts");
        let tools = workspace.path().join("tools");
        let script_collection = snapshot.projects.iter()
            .find(|project| project.path == scripts)
            .expect("scripts should form their own loose collection");
        let tool_collection = snapshot.projects.iter()
            .find(|project| project.path == tools)
            .expect("tools should form their own loose collection");

        assert_eq!(snapshot.projects.len(), 2);
        assert!(script_collection.is_collection);
        assert!(tool_collection.is_collection);
        assert_eq!(script_collection.files, 2);
        assert_eq!(tool_collection.files, 2);
        assert_eq!(snapshot.total_files, 4);
        assert_eq!(snapshot.unassigned_files, 1, "docs-only folders must not be absorbed into code collections");
    }

    #[test]
    fn discovers_declared_workspaces_and_keeps_member_files_separate() {
        let workspace = TestWorkspace::new();

        // Cargo workspace with a library crate and an executable crate.
        workspace.write("rust/Cargo.toml", "[workspace]\nmembers = [\"crates/*\", \"apps/*\"]\nresolver = \"2\"\n");
        workspace.write("rust/crates/core/Cargo.toml", "[package]\nname = \"core-fixture\"\nversion = \"0.1.0\"\n");
        workspace.write("rust/crates/core/src/lib.rs", "pub fn shared() {}\n");
        workspace.write("rust/apps/cli/Cargo.toml", "[package]\nname = \"cli-fixture\"\nversion = \"0.1.0\"\n");
        workspace.write("rust/apps/cli/src/main.rs", "fn main() {}\n");

        // npm / Yarn-style workspaces and pnpm workspace metadata.
        workspace.write("node/package.json", "{\"private\":true,\"workspaces\":[\"apps/*\",\"packages/*\"]}\n");
        workspace.write("node/pnpm-workspace.yaml", "packages:\n  - \"apps/*\"\n  - \"packages/*\"\n");
        workspace.write("node/apps/web/package.json", "{\"name\":\"web\",\"scripts\":{\"dev\":\"vite\"}}\n");
        workspace.write("node/apps/web/src/main.ts", "export const app = true;\n");
        workspace.write("node/apps/web/src/app.ts", "export const render = () => 1;\n");
        workspace.write("node/packages/shared/package.json", "{\"name\":\"shared\",\"exports\":\"./src/index.ts\"}\n");
        workspace.write("node/packages/shared/src/index.ts", "export const shared = 1;\n");
        workspace.write("node/packages/shared/src/helpers.ts", "export const helper = 2;\n");

        // Go multi-module workspace.
        workspace.write("go/go.work", "go 1.23\nuse (\n ./cmd/api\n ./lib/shared\n)\n");
        workspace.write("go/cmd/api/go.mod", "module example.test/api\n\ngo 1.23\n");
        workspace.write("go/cmd/api/main.go", "package main\nfunc main() {}\n");
        workspace.write("go/cmd/api/routes.go", "package main\nfunc routes() {}\n");
        workspace.write("go/lib/shared/go.mod", "module example.test/shared\n\ngo 1.23\n");
        workspace.write("go/lib/shared/shared.go", "package shared\nfunc Value() int { return 1 }\n");
        workspace.write("go/lib/shared/extra.go", "package shared\nfunc Extra() int { return 2 }\n");

        // .NET solution and member projects.
        workspace.write("dotnet/Super.sln", "Microsoft Visual Studio Solution File\nProject(\"GUID\") = \"App\", \"App\\App.csproj\", \"APPGUID\"\nEndProject\nProject(\"GUID\") = \"Shared\", \"Shared\\Shared.csproj\", \"SHAREGUID\"\nEndProject\n");
        workspace.write("dotnet/App/App.csproj", "<Project><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup></Project>\n");
        workspace.write("dotnet/App/Program.cs", "class Program { static void Main() {} }\n");
        workspace.write("dotnet/App/Service.cs", "class Service {}\n");
        workspace.write("dotnet/Shared/Shared.csproj", "<Project><PropertyGroup><OutputType>Library</OutputType></PropertyGroup></Project>\n");
        workspace.write("dotnet/Shared/Types.cs", "class SharedType {}\n");
        workspace.write("dotnet/Shared/Helpers.cs", "class Helpers {}\n");

        // Gradle multi-project build.
        workspace.write("jvm/settings.gradle.kts", "rootProject.name = \"fixture\"\ninclude(\":app\", \":core\")\n");
        workspace.write("jvm/app/build.gradle.kts", "plugins { id(\"application\") }\n");
        workspace.write("jvm/app/src/App.java", "class App {}\n");
        workspace.write("jvm/app/src/Runner.java", "class Runner {}\n");
        workspace.write("jvm/core/build.gradle.kts", "plugins { id(\"java-library\") }\n");
        workspace.write("jvm/core/src/Core.java", "class Core {}\n");
        workspace.write("jvm/core/src/More.java", "class More {}\n");

        // Python / uv workspace.
        workspace.write("python/pyproject.toml", "[tool.uv.workspace]\nmembers = [\"packages/*\"]\n");
        workspace.write("python/packages/util/pyproject.toml", "[project]\nname = \"util-fixture\"\nversion = \"0.1.0\"\n\n[build-system]\nrequires = [\"setuptools\"]\nbuild-backend = \"setuptools.build_meta\"\n");
        workspace.write("python/packages/util/src/util/__init__.py", "def value(): return 1\n");
        workspace.write("python/packages/util/src/util/helpers.py", "def helper(): return 2\n");

        // A Godot game remains a game project while a nested, independently
        // manifested developer tool remains its own project.
        workspace.write("godot/project.godot", "config_version=5\n");
        workspace.write("godot/scripts/game.gd", "extends Node\n");
        workspace.write("godot/scripts/player.gd", "extends CharacterBody2D\n");
        workspace.write("godot/tools/converter/Cargo.toml", "[package]\nname = \"converter\"\nversion = \"0.1.0\"\n");
        workspace.write("godot/tools/converter/src/lib.rs", "pub fn convert() {}\n");
        workspace.write("godot/tools/converter/src/helpers.rs", "pub fn helper() {}\n");

        let snapshot = scan_test_workspace(workspace.path(), None);
        assert_snapshot_totals_match_projects(&snapshot);

        let find_project = |relative: &str| {
            let path = workspace.path().join(relative);
            snapshot.projects.iter().find(|project| project.path == path)
                .unwrap_or_else(|| panic!("project was not discovered: {}", path.display()))
        };

        for (root, expected_members) in [
            ("rust", 2usize),
            ("node", 2),
            ("go", 2),
            ("dotnet", 2),
            ("jvm", 2),
            ("python", 1),
        ] {
            let project = find_project(root);
            assert!(project.is_workspace, "{} should be recognised as a workspace", root);
            assert_eq!(project.workspace_members.len(), expected_members, "{} member count", root);
            assert!(!project.discovery_reasons.is_empty(), "{} should explain its discovery", root);
        }

        assert_eq!(find_project("rust").kind, "Cargo workspace");
        assert_eq!(find_project("rust/crates/core").kind, "Rust library");
        assert_eq!(find_project("rust/apps/cli").kind, "Rust application");
        assert_eq!(find_project("node").kind, "Node.js workspace");
        assert_eq!(find_project("node/apps/web").kind, "JavaScript / TypeScript application");
        assert_eq!(find_project("node/packages/shared").kind, "JavaScript / TypeScript library");
        assert_eq!(find_project("go/cmd/api").kind, "Go application");
        assert_eq!(find_project("go/lib/shared").kind, "Go library / module");
        assert_eq!(find_project("dotnet").kind, ".NET solution workspace");
        assert_eq!(find_project("dotnet/App").kind, ".NET application");
        assert_eq!(find_project("dotnet/Shared").kind, ".NET library");
        assert_eq!(find_project("jvm").kind, "Gradle multi-project workspace");
        assert_eq!(find_project("jvm/app").kind, "JVM / Android application");
        assert_eq!(find_project("jvm/core").kind, "JVM / Android library");
        assert_eq!(find_project("python").kind, "Python workspace");
        assert_eq!(find_project("python/packages/util").kind, "Python library");
        assert_eq!(find_project("godot").kind, "Godot game project");

        let rust_member = find_project("rust/crates/core");
        let expected_rust_workspace = workspace.path().join("rust");
        assert_eq!(rust_member.workspace_root.as_deref(), Some(expected_rust_workspace.as_path()));
        let godot_tool = find_project("godot/tools/converter");
        assert_eq!(godot_tool.kind, "Rust library");
        assert!(godot_tool.workspace_root.is_none());

        // Every Tokei-eligible fixture file contributes to exactly one project.
        let expected_indexed = [
            "rust/Cargo.toml", "rust/crates/core/Cargo.toml", "rust/crates/core/src/lib.rs",
            "rust/apps/cli/Cargo.toml", "rust/apps/cli/src/main.rs",
            "node/package.json", "node/pnpm-workspace.yaml", "node/apps/web/package.json",
            "node/apps/web/src/main.ts", "node/apps/web/src/app.ts", "node/packages/shared/package.json",
            "node/packages/shared/src/index.ts", "node/packages/shared/src/helpers.ts",
            "go/go.work", "go/cmd/api/go.mod", "go/cmd/api/main.go", "go/cmd/api/routes.go",
            "go/lib/shared/go.mod", "go/lib/shared/shared.go", "go/lib/shared/extra.go",
            "dotnet/Super.sln", "dotnet/App/App.csproj", "dotnet/App/Program.cs", "dotnet/App/Service.cs",
            "dotnet/Shared/Shared.csproj", "dotnet/Shared/Types.cs", "dotnet/Shared/Helpers.cs",
            "jvm/settings.gradle.kts", "jvm/app/build.gradle.kts", "jvm/app/src/App.java",
            "jvm/app/src/Runner.java", "jvm/core/build.gradle.kts", "jvm/core/src/Core.java",
            "jvm/core/src/More.java", "python/pyproject.toml", "python/packages/util/pyproject.toml",
            "python/packages/util/src/util/__init__.py", "python/packages/util/src/util/helpers.py",
            "godot/project.godot", "godot/scripts/game.gd", "godot/scripts/player.gd",
            "godot/tools/converter/Cargo.toml", "godot/tools/converter/src/lib.rs",
            "godot/tools/converter/src/helpers.rs",
        ].iter().filter(|path| is_tokei_extension_or_name(Path::new(path))).count();

        assert_eq!(snapshot.total_files, expected_indexed);
        assert_eq!(snapshot.projects.len(), 19);

        // A second unchanged workspace scan should reuse the complete project
        // graph, including member lists and discovery explanations.
        let second = scan_test_workspace(workspace.path(), Some(snapshot.clone()));
        assert_eq!(second.cache_hits, snapshot.projects.len());
        assert_eq!(second.total_files, snapshot.total_files);
        assert_eq!(second.total_bytes, snapshot.total_bytes);
        assert_eq!(second.total_code_lines, snapshot.total_code_lines);
        for previous in &snapshot.projects {
            let current = second.projects.iter()
                .find(|project| project.path == previous.path)
                .expect("cached workspace project should remain present");
            assert_eq!(current.is_workspace, previous.is_workspace);
            assert_eq!(current.workspace_root, previous.workspace_root);
            assert_eq!(current.workspace_members, previous.workspace_members);
            assert_eq!(current.discovery_reasons, previous.discovery_reasons);
        }
    }

    #[test]
    fn manifestless_entry_points_create_explainable_projects() {
        let workspace = TestWorkspace::new();
        workspace.write("python-tool/main.py", "print('hello')\n");
        workspace.write("python-tool/helpers.py", "def helper(): return 1\n");
        workspace.write("rust-tool/src/main.rs", "fn main() {}\n");
        workspace.write("rust-tool/src/helpers.rs", "pub fn helper() {}\n");

        let snapshot = scan_test_workspace(workspace.path(), None);
        assert_snapshot_totals_match_projects(&snapshot);

        let python = snapshot.projects.iter()
            .find(|project| project.path == workspace.path().join("python-tool"))
            .expect("manifestless Python project should be discovered");
        let rust = snapshot.projects.iter()
            .find(|project| project.path == workspace.path().join("rust-tool"))
            .expect("manifestless Rust project should be discovered");

        assert_eq!(python.kind, "Python application (heuristic)");
        assert_eq!(rust.kind, "Rust application (heuristic)");
        assert!(!python.discovery_reasons.is_empty());
        assert!(!rust.discovery_reasons.is_empty());
        assert!(python.discovery_reasons.iter().any(|reason| reason.contains("main.py")));
        assert!(rust.discovery_reasons.iter().any(|reason| reason.contains("main.rs")));
        assert_eq!(snapshot.projects.len(), 2);
    }

    #[test]
    fn schema_five_snapshots_keep_the_legacy_exclusion_total_until_rescan() {
        let json = r#"{
            "schema_version": 5,
            "scanned_at_unix": 0,
            "scanned_roots": [],
            "projects": [],
            "languages": [],
            "total_files": 0,
            "total_bytes": 0,
            "total_code_lines": 0,
            "repositories": 0,
            "framework_counts": [],
            "errors": [],
            "excluded_files": 17
        }"#;
        let snapshot: ScanSnapshot = serde_json::from_str(json)
            .expect("schema-five snapshot should remain readable");
        assert_eq!(snapshot.schema_version, 5);
        assert_eq!(snapshot.excluded_files, 17);
        assert_eq!(snapshot.prefiltered_files, 0);
        assert_eq!(snapshot.oversized_files, 0);
        assert_eq!(snapshot.diagnostics_version, 0);
        assert_eq!(snapshot.traversal_duration_ms, 0);
        assert_eq!(snapshot.project_grouping_duration_ms, 0);
        assert_eq!(snapshot.analysis_duration_ms, 0);
        assert_eq!(SNAPSHOT_SCHEMA_VERSION, 8);

        let legacy_project: ProjectInfo = serde_json::from_str(
            r#"{"name":"Legacy","path":"D:/Legacy","kind":"Rust project","markers":[],"frameworks":[],"is_git":false,"git_root":null,"is_collection":false,"files":1,"total_bytes":24,"code_lines":2,"dominant_language":"Rust","languages":[],"last_modified_unix":null}"#
        ).expect("legacy project records without discovery metadata should remain readable");
        assert!(legacy_project.discovery_reasons.is_empty());
        assert!(!legacy_project.is_workspace);
        assert!(legacy_project.workspace_root.is_none());
        assert!(legacy_project.workspace_members.is_empty());
        assert!(legacy_project.dependencies.is_empty());
        assert!(legacy_project.technologies.is_empty());
    }

    fn assert_snapshot_totals_match_projects(snapshot: &ScanSnapshot) {
        assert_eq!(
            snapshot.total_files,
            snapshot.projects.iter().map(|project| project.files).sum::<usize>()
        );
        assert_eq!(
            snapshot.total_bytes,
            snapshot.projects.iter().map(|project| project.total_bytes).sum::<u64>()
        );
        assert_eq!(
            snapshot.total_code_lines,
            snapshot.projects.iter().map(|project| project.code_lines).sum::<usize>()
        );
    }

}
