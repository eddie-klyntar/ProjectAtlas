use crate::models::{AppConfig, FileCodeStat, LanguageStat, Page, ProjectInfo, ScanRoot, ScanSnapshot};
use crate::scanner::{self, ScanEvent};
use crate::release_info::{APP_VERSION, DIRECT_DEPENDENCIES, RELEASE_HISTORY};
use eframe::egui::{self, Align, Color32, FontId, Frame, Layout, RichText, CornerRadius, Stroke, Vec2};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::thread;

const BG: Color32 = Color32::from_rgb(11, 16, 26);
const SIDEBAR: Color32 = Color32::from_rgb(15, 23, 36);
const PANEL: Color32 = Color32::from_rgb(22, 32, 48);
const PANEL_HI: Color32 = Color32::from_rgb(31, 45, 65);
const BORDER: Color32 = Color32::from_rgb(48, 65, 88);
const TEXT: Color32 = Color32::from_rgb(230, 237, 247);
const MUTED: Color32 = Color32::from_rgb(169, 184, 204);
const BLUE: Color32 = Color32::from_rgb(87, 164, 255);
const CYAN: Color32 = Color32::from_rgb(58, 204, 208);
const GREEN: Color32 = Color32::from_rgb(81, 197, 153);
const AMBER: Color32 = Color32::from_rgb(235, 177, 91);
const PURPLE: Color32 = Color32::from_rgb(170, 132, 255);
const RED: Color32 = Color32::from_rgb(235, 111, 123);

pub struct ProjectAtlasApp {
    pub config: AppConfig,
    pub snapshot: Option<ScanSnapshot>,
    pub page: Page,
    pub search: String,
    pub new_root: String,
    pub status: String,
    pub scanning: bool,
    receiver: Option<Receiver<ScanEvent>>,
    scan_cancel: Option<Arc<AtomicBool>>,
    selected_project: Option<PathBuf>,
    project_sort: ProjectSort,
    language_sort: LanguageSort,
    show_drive_scan_warning: bool,
    force_full_reanalysis: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProjectSort {
    Name,
    CodeLines,
    Files,
    Size,
    DominantLanguage,
    RecentlyModified,
}

impl ProjectSort {
    fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::CodeLines => "Code lines",
            Self::Files => "File count",
            Self::Size => "Source size",
            Self::DominantLanguage => "Dominant language",
            Self::RecentlyModified => "Recently modified",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LanguageSort {
    Projects,
    Lines,
    Dominant,
}

impl Default for ProjectAtlasApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectAtlasApp {
    pub fn new() -> Self {
        let config = load_config();
        let snapshot = load_snapshot();
        Self {
            config,
            snapshot,
            page: Page::Overview,
            search: String::new(),
            new_root: String::new(),
            status: "Ready · Add a scan root to begin".to_owned(),
            scanning: false,
            receiver: None,
            scan_cancel: None,
            selected_project: None,
            project_sort: ProjectSort::Name,
            language_sort: LanguageSort::Projects,
            show_drive_scan_warning: false,
            force_full_reanalysis: false,
        }
    }

    fn add_root(&mut self, path: PathBuf) {
        if !path.is_dir() {
            self.status = "That location is not an accessible folder.".to_owned();
            return;
        }
        let path = path.canonicalize().unwrap_or(path);
        if self.config.roots.iter().any(|root| root.path == path) {
            self.status = "That scan root is already in the list.".to_owned();
            return;
        }
        self.config.roots.push(ScanRoot { path, enabled: true });
        self.config.roots.sort_by(|a, b| a.path.cmp(&b.path));
        save_config(&self.config);
        self.status = "Scan root added.".to_owned();
    }

    fn start_scan(&mut self, allow_drive_root: bool) {
        if self.scanning { return; }
        let roots: Vec<PathBuf> = self.config.roots.iter()
            .filter(|root| root.enabled)
            .map(|root| root.path.clone())
            .collect();
        if roots.is_empty() {
            self.status = "Add and enable at least one scan root first.".to_owned();
            self.page = Page::Settings;
            return;
        }
        let broad_roots: Vec<String> = roots.iter()
            .filter(|path| is_drive_root(path))
            .map(|path| path.display().to_string())
            .collect();
        if !allow_drive_root && !broad_roots.is_empty() {
            self.show_drive_scan_warning = true;
            self.status = "Review the whole-drive scan scope before continuing.".to_owned();
            return;
        }
        let previous_snapshot = if self.force_full_reanalysis { None } else { self.snapshot.clone() };
        self.force_full_reanalysis = false;
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.scan_cancel = Some(Arc::clone(&cancel));
        self.receiver = Some(rx);
        self.scanning = true;
        self.status = "Preparing parallel CPU scan · unchanged-project reuse enabled…".to_owned();
        thread::spawn(move || {
            let result = scanner::scan_roots(roots, previous_snapshot, &tx, cancel);
            let _ = tx.send(ScanEvent::Complete(result));
        });
    }

    fn request_cancel_scan(&mut self) {
        if let Some(cancel) = &self.scan_cancel {
            cancel.store(true, Ordering::Relaxed);
            self.status = "Cancellation requested · stopping the directory walk…".to_owned();
        }
    }

    fn poll_scan(&mut self) {
        let mut completed = None;
        if let Some(receiver) = &self.receiver {
            while let Ok(event) = receiver.try_recv() {
                match event {
                    ScanEvent::Progress(message) => {
                        let cancel_requested = self.scan_cancel.as_ref()
                            .map(|flag| flag.load(Ordering::Relaxed))
                            .unwrap_or(false);
                        if !cancel_requested {
                            self.status = message;
                        }
                    }
                    ScanEvent::Complete(result) => completed = Some(result),
                }
            }
        }
        if let Some(result) = completed {
            self.scanning = false;
            self.receiver = None;
            self.scan_cancel = None;
            match result {
                Ok(snapshot) => {
                    self.status = format!(
                        "Scan complete · {} projects · {} languages · {} files · {} reused · {:.1}s",
                        snapshot.projects.len(),
                        snapshot.languages.len(),
                        snapshot.total_files,
                        snapshot.cache_hits,
                        snapshot.scan_duration_ms as f64 / 1000.0
                    );
                    save_snapshot(&snapshot);
                    self.snapshot = Some(snapshot);
                }
                Err(error) if error == "Scan cancelled by user." => self.status = "Scan cancelled · previous snapshot preserved".to_owned(),
                Err(error) => self.status = format!("Scan failed · {error}"),
            }
        }
    }

    fn choose_folder(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_folder() {
            self.add_root(path);
        }
    }

    fn export_json(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            self.status = "There is no scan to export yet.".to_owned();
            return;
        };
        let Some(path) = rfd::FileDialog::new().set_file_name("projectatlas-scan.json").save_file() else { return; };
        let export_result = serde_json::to_vec_pretty(snapshot)
            .map_err(|error| error.to_string())
            .and_then(|bytes| fs::write(path, bytes).map_err(|error| error.to_string()));
        match export_result {
            Ok(()) => self.status = "JSON report exported.".to_owned(),
            Err(error) => self.status = format!("Export failed · {error}"),
        }
    }

    fn export_projects_csv(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            self.status = "There is no scan to export yet.".to_owned();
            return;
        };
        let Some(path) = rfd::FileDialog::new().set_file_name("projectatlas-projects.csv").save_file() else { return; };
        let mut csv = String::from("name,kind,path,git,files,size_bytes,code_lines,dominant_language,frameworks,technologies,dependencies\n");
        for project in &snapshot.projects {
            let technologies = project.technologies.iter()
                .map(|technology| format!("{} [{}]", technology.name, technology.confidence))
                .collect::<Vec<_>>().join("; ");
            let dependencies = project.dependencies.iter()
                .map(|dependency| format!("{} {} ({})", dependency.name,
                    dependency.version_requirement.as_deref().unwrap_or("version unspecified"),
                    dependency.group))
                .collect::<Vec<_>>().join("; ");
            let row = [
                csv_cell(&project.name),
                csv_cell(&project.kind),
                csv_cell(&project.path.display().to_string()),
                project.is_git.to_string(),
                project.files.to_string(),
                project.total_bytes.to_string(),
                project.code_lines.to_string(),
                csv_cell(project.dominant_language.as_deref().unwrap_or("")),
                csv_cell(&project.frameworks.join("; ")),
                csv_cell(&technologies),
                csv_cell(&dependencies),
            ].join(",");
            csv.push_str(&row);
            csv.push('\n');
        }
        match fs::write(path, csv) {
            Ok(()) => self.status = "Project CSV exported.".to_owned(),
            Err(error) => self.status = format!("Export failed · {error}"),
        }
    }

    fn render_sidebar(&mut self, parent_ui: &mut egui::Ui) {
        egui::Panel::left("atlas-sidebar")
            .exact_size(232.0)
            .resizable(false)
            .frame(Frame::new().fill(SIDEBAR).inner_margin(egui::Margin::same(18)))
            .show(parent_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("◈").size(27.0).color(CYAN).strong());
                    ui.vertical(|ui| {
                        ui.label(RichText::new("PROJECTATLAS").size(16.0).strong().color(TEXT));
                        ui.label(RichText::new("DEVELOPMENT OBSERVATORY").size(9.0).strong().color(MUTED));
                    });
                });
                ui.add_space(32.0);
                ui.label(RichText::new("WORKSPACE").size(9.0).strong().color(MUTED));
                ui.add_space(7.0);
                self.nav_item(ui, Page::Overview, "◫", "Overview");
                self.nav_item(ui, Page::Projects, "▦", "Projects");
                self.nav_item(ui, Page::Languages, "⌘", "Languages");
                self.nav_item(ui, Page::Frameworks, "⬡", "Frameworks");
                self.nav_item(ui, Page::Repositories, "⑂", "Repositories");
                ui.add_space(22.0);
                ui.label(RichText::new("CONFIGURATION").size(9.0).strong().color(MUTED));
                ui.add_space(7.0);
                self.nav_item(ui, Page::Settings, "⚙", "Scan settings");
                ui.add_space(18.0);
                ui.label(RichText::new("INFORMATION").size(9.0).strong().color(MUTED));
                ui.add_space(7.0);
                self.nav_item(ui, Page::WhatsNew, "✦", "What's New");
                self.nav_item(ui, Page::About, "ⓘ", "About ProjectAtlas");
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new("LOCAL-FIRST  ·  READ-ONLY").size(8.5).color(MUTED));
                    ui.label(RichText::new(format!("PROJECTATLAS  {APP_VERSION}")).size(9.0).strong().color(CYAN));
                    ui.add_space(6.0);
                    let roots = self.config.roots.iter().filter(|root| root.enabled).count();
                    let root_text = format!("{} scan root{} enabled", roots, if roots == 1 { "" } else { "s" });
                    ui.label(RichText::new(root_text).size(10.0).color(MUTED));
                });
            });
    }

    fn nav_item(&mut self, ui: &mut egui::Ui, page: Page, glyph: &str, label: &str) {
        let selected = self.page == page;
        let fill = if selected { PANEL_HI } else { Color32::TRANSPARENT };
        let text_color = if selected { TEXT } else { MUTED };
        let response = Frame::new()
            .fill(fill)
            .stroke(if selected { Stroke::new(1.0, BORDER) } else { Stroke::NONE })
            .corner_radius(CornerRadius::same(9))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(glyph).size(16.0).color(if selected { CYAN } else { MUTED }));
                    ui.label(RichText::new(label).size(13.0).strong().color(text_color));
                });
            });
        if ui.interact(response.response.rect, ui.scope_id().with(label), egui::Sense::click()).clicked() {
            self.page = page;
        }
        ui.add_space(3.0);
    }
}

impl eframe::App for ProjectAtlasApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_scan();
        self.render_sidebar(ui);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(egui::Margin::same(25)))
            .show(ui, |ui| {
                self.render_header(ui);
                ui.add_space(14.0);
                if self.scanning {
                    Frame::new().fill(PANEL_HI).stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(CornerRadius::same(9)).inner_margin(egui::Margin::symmetric(12, 9))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("INDEXING WORKSPACE").strong().color(CYAN).size(10.0));
                                ui.label(RichText::new(&self.status).color(TEXT).size(11.0));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("Live progress · no estimated percentage").color(MUTED).size(9.0));
                                });
                            });
                        });
                    ui.add_space(12.0);
                }
                // Keep page content in a bounded viewport. Previously the overview
                // rendered directly into CentralPanel, so content beyond the window
                // edge was clipped instead of becoming scrollable.
                let scroll_height = (ui.available_height() - 26.0).max(120.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(scroll_height)
                    .show(ui, |ui| {
                        match self.page {
                            Page::Overview => self.render_overview(ui),
                            Page::Projects => self.render_projects(ui),
                            Page::Languages => self.render_languages(ui),
                            Page::Frameworks => self.render_frameworks(ui),
                            Page::Repositories => self.render_repositories(ui),
                            Page::Settings => self.render_settings(ui),
                            Page::WhatsNew => self.render_whats_new(ui),
                            Page::About => self.render_about(ui),
                        }
                    });
                ui.separator();
                ui.label(RichText::new(&self.status).size(9.5).color(MUTED));
            });
        if self.show_drive_scan_warning {
            let mut action: Option<bool> = None;
            egui::Window::new("Whole-drive scan")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(&ctx, |ui| {
                    ui.set_min_width(410.0);
                    ui.label(RichText::new(r"Scanning a drive root can take a long time.").strong().size(14.0).color(TEXT));
                    ui.add_space(6.0);
                    ui.label(RichText::new("A whole-drive scan may walk through SDKs, caches, game assets and unrelated folders. ProjectAtlas now skips common generated and dependency directories, but a drive root is still a very broad search.").size(11.0).color(MUTED));
                    ui.add_space(8.0);
                    ui.label(RichText::new(r"For faster results, add focused roots such as D:\Development, D:\Projects or individual workspace folders.").size(11.0).color(CYAN));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Use focused folders instead").clicked() { action = Some(false); }
                        if ui.add(egui::Button::new("Scan whole drive anyway").fill(Color32::from_rgb(39, 117, 194))).clicked() { action = Some(true); }
                    });
                });
            if let Some(continue_scan) = action {
                self.show_drive_scan_warning = false;
                if continue_scan { self.start_scan(true); }
                else { self.page = Page::Settings; }
            }
        }
        if self.scanning {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }
}

impl ProjectAtlasApp {
    fn render_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(self.page.title()).size(28.0).strong().color(TEXT));
                ui.label(RichText::new(self.page.subtitle()).size(12.5).color(MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.scanning {
                    let cancel_button = egui::Button::new(RichText::new("×  CANCEL SCAN").strong().size(10.5).color(Color32::WHITE))
                        .fill(Color32::from_rgb(139, 55, 67))
                        .stroke(Stroke::new(1.0, Color32::from_rgb(190, 83, 96)))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(126.0, 36.0));
                    if ui.add_enabled(self.scan_cancel.as_ref().is_some_and(|flag| !flag.load(Ordering::Relaxed)), cancel_button).clicked() {
                        self.request_cancel_scan();
                    }
                } else {
                    let scan_button = egui::Button::new(RichText::new("↻  SCAN NOW").strong().size(11.0).color(Color32::WHITE))
                        .fill(Color32::from_rgb(39, 117, 194))
                        .stroke(Stroke::new(1.0, Color32::from_rgb(76, 151, 220)))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(115.0, 36.0));
                    if ui.add(scan_button).clicked() { self.start_scan(false); }
                }
                if ui.add(egui::Button::new(RichText::new("＋  ADD ROOT").size(10.0).strong())
                    .fill(PANEL).stroke(Stroke::new(1.0, BORDER)).corner_radius(CornerRadius::same(8)).min_size(Vec2::new(105.0, 36.0))).clicked() {
                    self.choose_folder();
                }
                if self.snapshot.is_some() {
                    ui.menu_button("EXPORT", |ui| {
                        if ui.button("Export JSON snapshot").clicked() { ui.close(); self.export_json(); }
                        if ui.button("Export projects CSV").clicked() { ui.close(); self.export_projects_csv(); }
                    });
                }
                if matches!(self.page, Page::Projects) {
                    ui.add_sized([185.0, 31.0], egui::TextEdit::singleline(&mut self.search).hint_text("Search inventory…"));
                }
            });
        });
        ui.add_space(13.0);
        let rect = ui.available_rect_before_wrap();
        let line_y = rect.min.y;
        ui.painter().line_segment([egui::pos2(rect.min.x, line_y), egui::pos2(rect.max.x, line_y)], Stroke::new(1.0, BORDER));
        ui.add_space(2.0);
    }

    fn render_overview(&mut self, ui: &mut egui::Ui) {
        let Some(snapshot) = self.snapshot.clone() else {
            self.render_empty_state(ui);
            return;
        };
        ui.horizontal_wrapped(|ui| {
            metric_card(ui, "DISCOVERED PROJECTS", &snapshot.projects.len().to_string(), "Applications + script collections", BLUE);
            metric_card(ui, "LANGUAGES FOUND", &snapshot.languages.len().to_string(), "Across all recognised files", PURPLE);
            metric_card(ui, "SOURCE FILES", &format_number(snapshot.total_files as u64), "Recognised code and project files", CYAN);
            metric_card(ui, "CODE LINES", &format_number(snapshot.total_code_lines as u64), "Code, markup and styles", GREEN);
        });
        ui.add_space(17.0);
        ui.columns(2, |columns| {
            panel(&mut columns[0], "LANGUAGE PRESENCE", "Projects containing each language", |ui| {
                if snapshot.languages.is_empty() {
                    empty_hint(ui, "No recognised source files yet.");
                } else {
                    let top: Vec<&LanguageStat> = snapshot.languages.iter().take(8).collect();
                    let max = top.iter().map(|s| s.projects_using).max().unwrap_or(1).max(1) as f32;
                    for (index, language) in top.iter().enumerate() {
                        language_bar(ui, language, language.projects_using as f32 / max, index);
                    }
                    ui.add_space(7.0);
                    ui.label(RichText::new("A project is counted once per language it contains. Totals intentionally overlap.").size(9.5).color(MUTED));
                }
            });
            panel(&mut columns[1], "DOMINANT LANGUAGES", "Primary language by code-line volume", |ui| {
                let mut dominant: BTreeCounter = BTreeCounter::default();
                for project in &snapshot.projects {
                    if let Some(language) = &project.dominant_language { *dominant.0.entry(language.clone()).or_default() += 1; }
                }
                let mut ranking: Vec<(String, usize)> = dominant.0.into_iter().collect();
                ranking.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                let max = ranking.first().map(|row| row.1).unwrap_or(1).max(1) as f32;
                if ranking.is_empty() { empty_hint(ui, "A dominant language appears after code analysis."); }
                for (index, (name, count)) in ranking.iter().take(8).enumerate() {
                    simple_bar(ui, name, *count, max, index);
                }
                ui.add_space(7.0);
                ui.label(RichText::new("Each project contributes exactly one dominant language, selected by source-code lines.").size(9.5).color(MUTED));
            });
        });
        ui.add_space(17.0);
        ui.columns(2, |columns| {
            panel(&mut columns[0], "FRAMEWORK LANDSCAPE", "Detected from project manifests and configuration", |ui| {
                if snapshot.framework_counts.is_empty() { empty_hint(ui, "No framework signatures found yet."); }
                for (index, (name, count)) in snapshot.framework_counts.iter().take(7).enumerate() {
                    simple_bar(ui, name, *count, snapshot.framework_counts.first().map(|r| r.1).unwrap_or(1).max(1) as f32, index);
                }
            });
            panel(&mut columns[1], "SCAN FOOTPRINT", "What ProjectAtlas inspected", |ui| {
                detail_row(ui, "Repositories", &snapshot.repositories.to_string());
                detail_row(ui, "Tracked roots", &snapshot.scanned_roots.len().to_string());
                detail_row(ui, "Indexed source footprint", &format_bytes(snapshot.total_bytes));
                if snapshot.schema_version < 6 {
                    detail_row(
                        ui,
                        "Legacy excluded files",
                        &format!("{} · rescan to split categories", format_number(snapshot.excluded_files as u64)),
                    );
                } else {
                    detail_row(ui, "Extension-filtered files", &format_number(snapshot.prefiltered_files as u64));
                    detail_row(ui, "Oversized analysis inputs", &format_number(snapshot.oversized_files as u64));
                }
                detail_row(ui, "Scan warnings", &snapshot.errors.len().to_string());
                detail_row(ui, "Total scan duration", &format!("{:.1}s", snapshot.scan_duration_ms as f64 / 1000.0));
                if snapshot.diagnostics_version >= 1 {
                    detail_row(ui, "Directory traversal", &format!("{:.1}s", snapshot.traversal_duration_ms as f64 / 1000.0));
                    detail_row(ui, "Project grouping", &format!("{:.1}s", snapshot.project_grouping_duration_ms as f64 / 1000.0));
                    detail_row(ui, "Project analysis + cache", &format!("{:.1}s", snapshot.analysis_duration_ms as f64 / 1000.0));
                } else {
                    detail_row(ui, "Phase timings", "Run a scan to collect diagnostics");
                }
                detail_row(ui, "Directory entries visited", &snapshot.entries_visited.to_string());
                detail_row(ui, "CPU workers", &snapshot.worker_threads.to_string());
                detail_row(ui, "Projects reused", &snapshot.cache_hits.to_string());
                detail_row(ui, "Unassigned source files", &snapshot.unassigned_files.to_string());
                if let Some(error) = snapshot.errors.first() {
                    ui.add_space(6.0);
                    ui.label(RichText::new(truncate(error, 100)).size(9.0).color(AMBER));
                }
            });
        });
        ui.add_space(17.0);
        panel(ui, "RECENTLY MODIFIED PROJECTS", "Based on the newest file timestamp found inside each project", |ui| {
            let mut recent: Vec<&ProjectInfo> = snapshot.projects.iter().collect();
            recent.sort_by_key(|project| std::cmp::Reverse(project.last_modified_unix.unwrap_or(0)));
            for project in recent.into_iter().take(5) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("▣").color(CYAN));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&project.name).strong().color(TEXT).size(11.0));
                        ui.label(RichText::new(project.path.display().to_string()).color(MUTED).size(9.0));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(project.dominant_language.as_deref().unwrap_or("—")).color(BLUE).size(10.0));
                    });
                });
                ui.add_space(5.0);
            }
        });
        ui.add_space(14.0);
        let mut largest_files: Vec<(&ProjectInfo, &FileCodeStat)> = snapshot.projects.iter()
            .flat_map(|project| project.largest_files.iter().map(move |file| (project, file)))
            .collect();
        largest_files.sort_by(|left, right| {
            right.1.code_lines.cmp(&left.1.code_lines)
                .then_with(|| left.1.path.cmp(&right.1.path))
        });
        largest_files.truncate(12);
        panel(ui, "LARGEST SOURCE FILES", "The files with the highest Tokei code-line counts across your scanned projects", |ui| {
            if largest_files.is_empty() {
                empty_hint(ui, "No source files with measurable code lines were found.");
            } else {
                for (index, (project, file)) in largest_files.iter().enumerate() {
                    Frame::new()
                        .fill(if index % 2 == 0 { PANEL_HI } else { PANEL })
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(egui::Margin::symmetric(9, 7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{:02}", index + 1)).monospace().color(MUTED).size(10.0));
                                ui.vertical(|ui| {
                                    let file_name = file.path.file_name()
                                        .and_then(|name| name.to_str())
                                        .unwrap_or("Unknown file");
                                    ui.label(RichText::new(file_name).strong().color(TEXT).size(10.5));
                                    ui.label(RichText::new(format!("{}  ·  {}", project.name, truncate(&file.path.display().to_string(), 105)))
                                        .color(MUTED).size(8.8));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(format!("{} LOC", format_number(file.code_lines as u64)))
                                        .strong().color(GREEN).size(10.0));
                                    tag(ui, &file.language, CYAN);
                                });
                            });
                        });
                    ui.add_space(3.0);
                }
                ui.add_space(4.0);
                ui.label(RichText::new("LOC = non-blank, non-comment code lines. Documentation and data-only formats are excluded from this ranking.")
                    .size(9.0).color(MUTED));
            }
        });
    }

    fn render_empty_state(&mut self, ui: &mut egui::Ui) {
        ui.add_space(3.0);
        ui.columns(2, |columns| {
            panel(&mut columns[0], "YOUR WORKSPACE IS READY TO MAP", "Start with the folders where you actually create software", |ui| {
                ui.add_space(2.0);
                ui.label(RichText::new("Your codebase,
finally in one view.").size(27.0).strong().color(TEXT));
                ui.add_space(7.0);
                ui.label(RichText::new("ProjectAtlas indexes source files and project manifests, then ranks languages by project presence, dominant code lines and total code volume.").size(12.0).color(MUTED));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("＋  Add development folder").strong().size(11.0))
                        .fill(Color32::from_rgb(39, 117, 194)).corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(190.0, 36.0))).clicked() {
                        self.choose_folder();
                    }
                    if ui.add(egui::Button::new(RichText::new("Scan enabled roots").size(11.0))
                        .fill(PANEL_HI).stroke(Stroke::new(1.0, BORDER)).corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(145.0, 36.0))).clicked() {
                        self.start_scan(false);
                    }
                });
            });
            panel(&mut columns[1], "WHAT GETS INDEXED", "Useful code intelligence without crawling build output", |ui| {
                definition_card(ui, "150+ LANGUAGES", "Tokei classifies source, markup and scripting files across the workspace.", BLUE);
                definition_card(ui, "PROJECT SIGNATURES", "Manifests identify applications, libraries, game projects and script collections.", PURPLE);
                definition_card(ui, "LIGHTER SCANS", "Common caches, dependency folders and generated build directories are skipped.", GREEN);
                definition_card(ui, "READ-ONLY BY DESIGN", "ProjectAtlas inventories files. It never edits, moves or deletes your work.", CYAN);
            });
        });
        ui.add_space(13.0);
        panel(ui, "SCAN LOCATIONS", "Prefer a few focused development folders over an entire drive", |ui| {
            if self.config.roots.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("No scan roots configured yet.").color(MUTED).size(11.0));
                    if ui.button("Choose a folder…").clicked() { self.choose_folder(); }
                });
            } else {
                for root in &self.config.roots {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if root.enabled { "●" } else { "○" }).color(if root.enabled { GREEN } else { MUTED }));
                        ui.label(RichText::new(root.path.display().to_string()).color(TEXT).size(11.0));
                        if is_drive_root(&root.path) {
                            tag(ui, "WHOLE DRIVE · SLOWER", AMBER);
                        }
                    });
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new(r"Tip: add D:\Projects or D:\Development instead of D:\ when possible.").size(10.0).color(MUTED));
        });
    }

    fn render_projects(&mut self, ui: &mut egui::Ui) {
        let Some(snapshot) = self.snapshot.clone() else {
            empty_hint(ui, "Run your first scan to populate the project catalogue.");
            return;
        };

        let mut filtered: Vec<ProjectInfo> = snapshot.projects.into_iter()
            .filter(|project| project_matches_query(project, &self.search))
            .collect();
        sort_project_catalogue(&mut filtered, self.project_sort);

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} / {} PROJECTS", filtered.len(), self.snapshot.as_ref().map_or(0, |snapshot| snapshot.projects.len()))).strong().color(CYAN).size(10.0));
            ui.label(RichText::new("· Search by name, path, language, framework or manifest").color(MUTED).size(9.5));
            ui.add_space(8.0);
            egui::ComboBox::from_id_salt("project-catalogue-sort")
                .selected_text(format!("Sort: {}", self.project_sort.label()))
                .show_ui(ui, |ui| {
                    for sort in [
                        ProjectSort::Name,
                        ProjectSort::CodeLines,
                        ProjectSort::Files,
                        ProjectSort::Size,
                        ProjectSort::DominantLanguage,
                        ProjectSort::RecentlyModified,
                    ] {
                        ui.selectable_value(&mut self.project_sort, sort, sort.label());
                    }
                });
        });
        ui.add_space(9.0);

        let selected_project = self.selected_project.as_ref()
            .and_then(|path| filtered.iter().find(|project| &project.path == path))
            .cloned();
        let mut open_folder: Option<PathBuf> = None;
        let mut copy_folder: Option<PathBuf> = None;

        ui.columns(2, |columns| {
            panel(&mut columns[0], "PROJECT CATALOGUE", "Detected applications, workspaces and script collections", |ui| {
                egui::ScrollArea::vertical().max_height(600.0).show(ui, |ui| {
                    for project in &filtered {
                        let selected = self.selected_project.as_ref() == Some(&project.path);
                        let row = Frame::new()
                            .fill(if selected { PANEL_HI } else { Color32::TRANSPARENT })
                            .stroke(if selected { Stroke::new(1.0, BORDER) } else { Stroke::NONE })
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(9, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(if project.is_collection { "≋" } else { "▣" })
                                        .color(if project.is_collection { AMBER } else { CYAN }).size(15.0));
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(&project.name).strong().color(TEXT).size(11.0));
                                        ui.label(RichText::new(format!("{} · {} files · {} LOC",
                                            project.kind,
                                            format_number(project.files as u64),
                                            format_number(project.code_lines as u64)))
                                            .color(MUTED).size(9.0));
                                        ui.label(RichText::new(project.path.display().to_string())
                                            .color(MUTED).size(8.0));
                                        ui.horizontal_wrapped(|ui| {
                                            if project.is_workspace { tag(ui, "WORKSPACE", AMBER); }
                                            if project.workspace_root.is_some() { tag(ui, "MEMBER", PURPLE); }
                                            if project.is_collection { tag(ui, "COLLECTION", BLUE); }
                                        });
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(project.dominant_language.as_deref().unwrap_or("—"))
                                                .color(BLUE).size(9.0).strong());
                                            ui.label(RichText::new(format_bytes(project.total_bytes))
                                                .color(MUTED).size(8.5));
                                        });
                                    });
                                });
                            });
                        if ui.interact(row.response.rect, ui.scope_id().with(project.path.clone()), egui::Sense::click()).clicked() {
                            self.selected_project = Some(project.path.clone());
                        }
                    }
                    if filtered.is_empty() {
                        empty_hint(ui, "No projects match this search. Try a different name, path, language or framework.");
                    }
                });
            });

            panel(&mut columns[1], "PROJECT PROFILE", "Technology, source footprint and project evidence", |ui| {
                if let Some(project) = selected_project.as_ref() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&project.name).size(18.0).strong().color(TEXT));
                        if project.is_workspace { tag(ui, "WORKSPACE", AMBER); }
                        if project.workspace_root.is_some() { tag(ui, "WORKSPACE MEMBER", PURPLE); }
                        if project.is_collection { tag(ui, "SCRIPT COLLECTION", BLUE); }
                    });
                    ui.label(RichText::new(&project.kind).size(10.0).color(CYAN));
                    ui.add_space(8.0);

                    detail_row(ui, "Location", &project.path.display().to_string());
                    detail_row(ui, "Project role", if project.is_workspace { "Workspace root" } else if project.workspace_root.is_some() { "Workspace member" } else if project.is_collection { "Loose source collection" } else { "Standalone project" });
                    if let Some(workspace_root) = &project.workspace_root {
                        detail_row(ui, "Parent workspace", &workspace_root.display().to_string());
                    }
                    if project.is_workspace {
                        detail_row(ui, "Declared members", &project.workspace_members.len().to_string());
                    }
                    detail_row(ui, "Indexed source files", &format_number(project.files as u64));
                    detail_row(ui, "Project footprint", &format_bytes(project.total_bytes));
                    detail_row(ui, "Source-code lines", &format_number(project.code_lines as u64));
                    detail_row(ui, "Dominant language", project.dominant_language.as_deref().unwrap_or("—"));
                    detail_row(ui, "Last modified", &format_relative_time(project.last_modified_unix));
                    detail_row(ui, "Git repository", if project.is_git { "Detected" } else { "Not detected" });
                    if let Some(root) = &project.git_root {
                        detail_row(ui, "Repository root", &root.display().to_string());
                    }

                    ui.add_space(9.0);
                    ui.horizontal(|ui| {
                        if ui.button("OPEN FOLDER").clicked() {
                            open_folder = Some(project.path.clone());
                        }
                        if ui.button("COPY PATH").clicked() {
                            copy_folder = Some(project.path.clone());
                        }
                    });

                    ui.add_space(10.0);
                    ui.label(RichText::new("LANGUAGE COMPOSITION").size(9.0).strong().color(MUTED));
                    let mut languages = project.languages.clone();
                    languages.sort_by(|a, b| b.code_lines.cmp(&a.code_lines).then_with(|| a.name.cmp(&b.name)));
                    if languages.is_empty() {
                        empty_hint(ui, "No language breakdown is available.");
                    }
                    for (index, language) in languages.iter().take(12).enumerate() {
                        let proportion = language.code_lines as f32 / project.code_lines.max(1) as f32;
                        bar_row(
                            ui,
                            &language.name,
                            &format!("{} LOC", format_number(language.code_lines as u64)),
                            proportion,
                            palette(index),
                        );
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("FRAMEWORKS & TOOLS").size(9.0).strong().color(MUTED));
                    if project.technologies.is_empty() {
                        empty_hint(ui, "No supported framework or tool declaration/configuration was found.");
                    } else {
                        for technology in &project.technologies {
                            ui.horizontal_wrapped(|ui| {
                                tag(ui, &technology.name, PURPLE);
                                tag(ui, &technology.category, BLUE);
                                tag(ui, &technology.confidence, AMBER);
                            });
                            for evidence in technology.evidence.iter().take(3) {
                                ui.label(RichText::new(format!("↳ {evidence}")).size(8.0).color(MUTED));
                            }
                        }
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("DECLARED DEPENDENCIES · {}", project.dependencies.len())).size(9.0).strong().color(MUTED));
                    if project.dependencies.is_empty() {
                        empty_hint(ui, "No direct dependency declarations were parsed from supported manifests.");
                    } else {
                        for dependency in project.dependencies.iter().take(24) {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&dependency.name).strong().color(TEXT).size(8.5));
                                    ui.label(RichText::new(format!("{} · {} · {}", dependency.ecosystem, dependency.group, dependency.manifest))
                                        .size(7.5).color(MUTED));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(dependency.version_requirement.as_deref().unwrap_or("unspecified"))
                                        .size(8.0).color(CYAN));
                                });
                            });
                        }
                        if project.dependencies.len() > 24 {
                            ui.label(RichText::new(format!("… and {} more declarations", project.dependencies.len() - 24))
                                .size(8.0).color(MUTED));
                        }
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("DISCOVERY EVIDENCE / MANIFESTS").size(9.0).strong().color(MUTED));
                    if project.markers.is_empty() {
                        empty_hint(ui, "No manifest or project marker was recorded.");
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for marker in &project.markers { tag(ui, marker, BLUE); }
                        });
                    }

                    if project.is_workspace && !project.workspace_members.is_empty() {
                        ui.add_space(8.0);
                        ui.label(RichText::new("WORKSPACE MEMBERS").size(9.0).strong().color(MUTED));
                        for member in &project.workspace_members {
                            let member_name = member.file_name().and_then(|name| name.to_str()).unwrap_or("Member");
                            let relative = member.strip_prefix(&project.path).unwrap_or(member);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("↳").color(AMBER));
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(member_name).strong().color(TEXT).size(9.0));
                                    ui.label(RichText::new(relative.display().to_string()).color(MUTED).size(8.0));
                                });
                            });
                        }
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("WHY PROJECTATLAS IDENTIFIED IT").size(9.0).strong().color(MUTED));
                    if project.discovery_reasons.is_empty() {
                        empty_hint(ui, "No additional discovery evidence was recorded.");
                    } else {
                        for reason in project.discovery_reasons.iter().take(10) {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("•").color(CYAN).strong());
                                ui.label(RichText::new(reason).size(8.5).color(MUTED));
                            });
                        }
                    }

                    if !project.largest_files.is_empty() {
                        ui.add_space(10.0);
                        ui.label(RichText::new("LARGEST SOURCE FILES").size(9.0).strong().color(MUTED));
                        for file in project.largest_files.iter().take(5) {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(file.path.file_name().and_then(|name| name.to_str()).unwrap_or("Source file"))
                                        .strong().color(TEXT).size(9.0));
                                    ui.label(RichText::new(file.language.as_str()).color(MUTED).size(8.0));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(format!("{} LOC", format_number(file.code_lines as u64)))
                                        .color(CYAN).size(8.5));
                                });
                            });
                        }
                    }
                } else {
                    empty_hint(ui, "Choose a project from the catalogue to inspect its profile.");
                }
            });
        });

        if let Some(path) = open_folder {
            self.status = match open_project_folder(&path) {
                Ok(()) => format!("Opened project folder · {}", path.display()),
                Err(error) => format!("Could not open project folder · {error}"),
            };
        }
        if let Some(path) = copy_folder {
            ui.ctx().copy_text(path.display().to_string());
            self.status = "Project path copied to clipboard.".to_owned();
        }
    }

    fn render_languages(&mut self, ui: &mut egui::Ui) {
        let Some(snapshot) = self.snapshot.clone() else { empty_hint(ui, "Run a scan to build the language rankings."); return; };
        ui.horizontal(|ui| {
            ui.label(RichText::new("RANK BY").size(9.0).strong().color(MUTED));
            egui::ComboBox::from_id_salt("language-sort")
                .selected_text(match self.language_sort { LanguageSort::Projects => "Projects using language", LanguageSort::Lines => "Code lines", LanguageSort::Dominant => "Dominant project count" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.language_sort, LanguageSort::Projects, "Projects using language");
                    ui.selectable_value(&mut self.language_sort, LanguageSort::Lines, "Code lines");
                    ui.selectable_value(&mut self.language_sort, LanguageSort::Dominant, "Dominant project count");
                });
            ui.label(RichText::new("· A multi-language project appears in multiple presence counts.").size(9.0).color(MUTED));
        });
        let mut languages = snapshot.languages.clone();
        match self.language_sort {
            LanguageSort::Projects => languages.sort_by(|a, b| b.projects_using.cmp(&a.projects_using).then_with(|| b.code_lines.cmp(&a.code_lines))),
            LanguageSort::Lines => languages.sort_by(|a, b| b.code_lines.cmp(&a.code_lines)),
            LanguageSort::Dominant => languages.sort_by(|a, b| b.projects_dominant.cmp(&a.projects_dominant).then_with(|| b.code_lines.cmp(&a.code_lines))),
        }
        ui.add_space(12.0);
        ui.columns(2, |columns| {
            panel(&mut columns[0], "LANGUAGE RANKING", "Every recognised language type found", |ui| {
                egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
                    let max = languages.iter().map(|s| match self.language_sort { LanguageSort::Projects => s.projects_using, LanguageSort::Lines => s.code_lines, LanguageSort::Dominant => s.projects_dominant }).max().unwrap_or(1).max(1) as f32;
                    for (index, language) in languages.iter().enumerate() {
                        match self.language_sort {
                            LanguageSort::Projects => language_bar(ui, language, language.projects_using as f32 / max, index),
                            LanguageSort::Lines => simple_bar(ui, &language.name, language.code_lines, max, index),
                            LanguageSort::Dominant => simple_bar(ui, &language.name, language.projects_dominant, max, index),
                        }
                    }
                });
            });
            panel(&mut columns[1], "METRIC DEFINITIONS", "Three different questions, three honest answers", |ui| {
                definition_card(ui, "PROJECT PRESENCE", "How many distinct projects contain at least one file of this language? A multi-language project counts in each relevant row.", BLUE);
                definition_card(ui, "DOMINANT PROJECTS", "How many projects have this as their largest source-language code-line total? Each project contributes at most one language.", GREEN);
                definition_card(ui, "CODE VOLUME", "Tokei's language-aware count of non-blank, non-comment code lines. Documentation and configuration are separated from dominant-language ranking.", PURPLE);
                ui.add_space(10.0);
                detail_row(ui, "Recognised languages", &languages.len().to_string());
                detail_row(ui, "Total source files", &format_number(snapshot.total_files as u64));
                detail_row(ui, "Total code lines", &format_number(snapshot.total_code_lines as u64));
            });
        });
    }

    fn render_frameworks(&mut self, ui: &mut egui::Ui) {
        let Some(snapshot) = self.snapshot.clone() else { empty_hint(ui, "Run a scan to detect frameworks from manifests."); return; };
        panel(ui, "FRAMEWORK & TOOL INDEX", "A signature is recorded only when a known manifest or configuration file provides evidence", |ui| {
            if snapshot.framework_counts.is_empty() { empty_hint(ui, "No supported framework signatures were found in this scan."); }
            for (name, count) in &snapshot.framework_counts {
                ui.horizontal(|ui| {
                    tag(ui, name, PURPLE);
                    ui.label(RichText::new(format!("{count} project{}", if *count == 1 { "" } else { "s" })).color(TEXT).size(11.0));
                });
                ui.add_space(5.0);
            }
        });
        ui.add_space(12.0);
        panel(ui, "DETECTION NOTE", "Avoiding false positives", |ui| {
            ui.label(RichText::new("Framework detection is signature-based, not a full dependency resolver. ProjectAtlas reads a small, bounded set of manifest/configuration files and looks for known package identifiers. The project profile shows the files used as evidence. Broader package-manager lockfile parsing is planned for a later release.").size(10.5).color(MUTED));
        });
    }

    fn render_repositories(&mut self, ui: &mut egui::Ui) {
        let Some(snapshot) = self.snapshot.clone() else { empty_hint(ui, "Run a scan to discover Git repositories."); return; };
        let mut repositories: std::collections::BTreeMap<PathBuf, Vec<&ProjectInfo>> = std::collections::BTreeMap::new();
        for project in &snapshot.projects {
            if let Some(root) = &project.git_root { repositories.entry(root.clone()).or_default().push(project); }
        }
        panel(ui, "GIT REPOSITORIES", &format!("{} unique repositories detected · nested projects are grouped", repositories.len()), |ui| {
            if repositories.is_empty() { empty_hint(ui, "No Git repositories found inside the discovered project roots."); }
            for (root, projects) in repositories {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("⑂").size(17.0).color(GREEN));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(root.file_name().and_then(|s| s.to_str()).unwrap_or("Repository")).strong().color(TEXT).size(11.0));
                        ui.label(RichText::new(root.display().to_string()).size(9.0).color(MUTED));
                        ui.label(RichText::new(format!("{} discovered project component(s)", projects.len())).size(9.0).color(MUTED));
                    });
                });
                ui.separator();
            }
        });
    }

    fn render_settings(&mut self, ui: &mut egui::Ui) {
        panel(ui, "SCAN ROOTS", "Select parent folders ProjectAtlas should inspect", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Folder path").color(MUTED).size(10.0));
                ui.text_edit_singleline(&mut self.new_root);
                if ui.button("Browse…").clicked() { self.choose_folder(); }
                if ui.button("＋ Add").clicked() {
                    let path = PathBuf::from(self.new_root.trim());
                    if !self.new_root.trim().is_empty() { self.add_root(path); self.new_root.clear(); }
                }
            });
            ui.add_space(8.0);
            if self.config.roots.is_empty() { empty_hint(ui, "No scan roots configured. Add a development directory to get started."); }
            let mut remove_index = None;
            let mut roots_changed = false;
            for (index, root) in self.config.roots.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    roots_changed |= ui.checkbox(&mut root.enabled, "").changed();
                    ui.vertical(|ui| {
                        ui.label(RichText::new(root.path.display().to_string()).color(TEXT).size(10.5));
                        ui.label(RichText::new(if root.path.is_dir() { "Directory available" } else { "Directory not found" }).color(if root.path.is_dir() { GREEN } else { RED }).size(9.5));
                    });
                    if is_drive_root(&root.path) { tag(ui, "WHOLE DRIVE · CONFIRM BEFORE SCAN", AMBER); }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Remove").clicked() { remove_index = Some(index); }
                    });
                });
                ui.separator();
            }
            if let Some(index) = remove_index {
                self.config.roots.remove(index);
                roots_changed = true;
            }
            if roots_changed {
                save_config(&self.config);
            }
            ui.add_space(5.0);
            ui.label(RichText::new("The scanner is read-only. It filters known non-source formats (subtitles, media, images, documents, archives, generic TXT/log files) before Tokei, while retaining source, web/markup, JSON/YAML and Markdown inputs. It also skips common dependency/cache/build folders, respects ignore files and never modifies your files. Whole-drive roots require confirmation.").size(9.5).color(MUTED));
        });
        ui.add_space(12.0);
        panel(ui, "SCAN PERFORMANCE", "How ProjectAtlas uses your hardware", |ui| {
            detail_row(ui, "Language engine", "Tokei · 150+ language definitions");
            detail_row(ui, "Traversal", "Parallel filesystem workers · up to 12 threads");
            detail_row(ui, "Project analysis", "Parallel CPU analysis across projects");
            detail_row(ui, "Incremental reuse", "Reuses unchanged project profiles by file metadata fingerprint");
            detail_row(ui, "GPU compute", "Not used for scanning · directory enumeration and file I/O are CPU / storage bound");
            detail_row(ui, "GPU rendering", "OpenGL / Glow · hardware accelerated when supported by the graphics driver");
            detail_row(ui, "Persistence", "Local JSON snapshot and project fingerprints");
            detail_row(ui, "Network access", "None required for scanning");
            ui.add_space(8.0);
            ui.checkbox(
                &mut self.force_full_reanalysis,
                "Force full source re-analysis on the next scan (ignore cached project results)",
            );
            ui.label(RichText::new("Normal scans still walk the selected folders to detect additions and removals, but unchanged projects reuse their previous language/framework analysis. File changes are detected using path, size and modified-time metadata. Use a full re-analysis when you suspect a file changed without its metadata being updated.").size(9.5).color(MUTED));
        });
    }

    fn render_whats_new(&mut self, ui: &mut egui::Ui) {
        for (index, release) in RELEASE_HISTORY.iter().enumerate() {
            panel(ui, release.title, release.subtitle, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(release.version).size(18.0).strong().color(CYAN));
                    if index == 0 {
                        tag(ui, "CURRENT BUILD", GREEN);
                    }
                });
                ui.add_space(5.0);
                ui.label(RichText::new(release.summary).size(10.5).color(TEXT));
                ui.add_space(8.0);
                for change in release.changes {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("•").color(CYAN).strong());
                        ui.label(RichText::new(*change).size(9.5).color(MUTED));
                    });
                    ui.add_space(4.0);
                }
            });
            ui.add_space(12.0);
        }
        ui.label(RichText::new("Release notes describe user-visible changes. Internal dependency updates and maintenance-only commits may not appear here.").size(9.0).color(MUTED).italics());
    }

    fn render_about(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |columns| {
            panel(&mut columns[0], "PROJECTATLAS", "A local-first development ecosystem observatory", |ui| {
                ui.label(RichText::new("Explore your code. Understand your ecosystem.").size(15.0).strong().color(TEXT));
                ui.add_space(7.0);
                ui.label(RichText::new("ProjectAtlas discovers software projects inside folders you choose, then analyses their languages, frameworks, source footprint and Git repository structure.").size(10.0).color(MUTED));
                ui.add_space(10.0);
                detail_row(ui, "Application version", APP_VERSION);
                detail_row(ui, "Language", "Rust · Edition 2024");
                detail_row(ui, "Desktop UI", "eframe / egui");
                detail_row(ui, "Renderer", "Glow / OpenGL");
                detail_row(ui, "Operating focus", "Windows desktop");
                detail_row(ui, "Operating model", "Local-first · read-only");
                ui.add_space(8.0);
                ui.hyperlink_to("ProjectAtlas on GitHub", "https://github.com/eddie-klyntar/ProjectAtlas");
                ui.hyperlink_to("Project licence · MIT", "https://github.com/eddie-klyntar/ProjectAtlas/blob/main/LICENSE");
            });
            panel(&mut columns[1], "CREDITS & ACKNOWLEDGEMENTS", "People and tools behind this project", |ui| {
                ui.label(RichText::new("Aryan").size(13.0).strong().color(CYAN));
                ui.label(RichText::new("Project creator · concept, product direction, requirements, prioritisation, hands-on testing and final decisions.").size(9.5).color(MUTED));
                ui.add_space(12.0);
                ui.hyperlink_to("ChatGPT · OpenAI", "https://openai.com/chatgpt/");
                ui.label(RichText::new("AI-assisted development collaborator · brainstorming, architecture discussions, code drafting, debugging support and test planning.").size(9.5).color(MUTED));
                ui.add_space(12.0);
                ui.label(RichText::new("Open-source maintainers").size(13.0).strong().color(GREEN));
                ui.label(RichText::new("Thanks to the authors and maintainers of the Rust crates and wider open-source projects listed below. ProjectAtlas depends on their work rather than reimplementing those foundations.").size(9.5).color(MUTED));
                ui.add_space(10.0);
                ui.label(RichText::new("Project direction, source review, release decisions and validation remain with the project creator. ChatGPT is credited as an AI tool, not as a human author or rights holder.").size(9.0).color(MUTED).italics());
            });
        });
        ui.add_space(12.0);
        panel(ui, "DIRECT DEPENDENCIES", "Runtime crates declared by ProjectAtlas · versions pinned by Cargo.lock", |ui| {
            for dependency in DIRECT_DEPENDENCIES {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.hyperlink_to(dependency.name, dependency.url);
                            ui.label(RichText::new(dependency.version).size(9.0).color(CYAN).monospace());
                        });
                        ui.label(RichText::new(dependency.purpose).size(9.0).color(MUTED));
                    });
                });
                ui.separator();
            }
            ui.add_space(4.0);
            ui.label(RichText::new("These are direct dependencies. Cargo.lock also records the transitive dependencies they bring in; each dependency remains governed by its own licence and notices.").size(9.0).color(MUTED));
        });
        ui.add_space(12.0);
        panel(ui, "LICENSING", "ProjectAtlas and third-party software", |ui| {
            ui.label(RichText::new("ProjectAtlas is distributed under the MIT licence. Third-party crates and bundled components retain their respective licences and copyright notices. Consult the repository's LICENSE file and each upstream package for the applicable terms.").size(9.5).color(MUTED));
            ui.hyperlink_to("Read the ProjectAtlas MIT licence", "https://github.com/eddie-klyntar/ProjectAtlas/blob/main/LICENSE");
        });
    }

}

fn project_matches_query(project: &ProjectInfo, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() { return true; }
    project.name.to_lowercase().contains(&query)
        || project.path.display().to_string().to_lowercase().contains(&query)
        || project.kind.to_lowercase().contains(&query)
        || project.dominant_language.as_deref().is_some_and(|language| language.to_lowercase().contains(&query))
        || project.frameworks.iter().any(|framework| framework.to_lowercase().contains(&query))
        || project.technologies.iter().any(|technology| {
            technology.name.to_lowercase().contains(&query)
                || technology.category.to_lowercase().contains(&query)
                || technology.evidence.iter().any(|evidence| evidence.to_lowercase().contains(&query))
        })
        || project.dependencies.iter().any(|dependency| {
            dependency.name.to_lowercase().contains(&query)
                || dependency.ecosystem.to_lowercase().contains(&query)
                || dependency.group.to_lowercase().contains(&query)
                || dependency.manifest.to_lowercase().contains(&query)
        })
        || project.markers.iter().any(|marker| marker.to_lowercase().contains(&query))
        || project.discovery_reasons.iter().any(|reason| reason.to_lowercase().contains(&query))
        || project.workspace_root.as_ref().is_some_and(|root| root.display().to_string().to_lowercase().contains(&query))
        || project.workspace_members.iter().any(|member| member.display().to_string().to_lowercase().contains(&query))
        || (project.is_workspace && "workspace".contains(&query))
        || project.languages.iter().any(|language| language.name.to_lowercase().contains(&query))
}

fn sort_project_catalogue(projects: &mut [ProjectInfo], sort: ProjectSort) {
    projects.sort_by(|a, b| {
        let order = match sort {
            ProjectSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            ProjectSort::CodeLines => b.code_lines.cmp(&a.code_lines),
            ProjectSort::Files => b.files.cmp(&a.files),
            ProjectSort::Size => b.total_bytes.cmp(&a.total_bytes),
            ProjectSort::DominantLanguage => a.dominant_language.as_deref().unwrap_or("")
                .to_lowercase().cmp(&b.dominant_language.as_deref().unwrap_or("").to_lowercase()),
            ProjectSort::RecentlyModified => b.last_modified_unix.cmp(&a.last_modified_unix),
        };
        order.then_with(|| a.path.cmp(&b.path))
    });
}

fn format_relative_time(timestamp: Option<u64>) -> String {
    let Some(timestamp) = timestamp else { return "Unknown".to_owned(); };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let elapsed = now.saturating_sub(timestamp);
    if elapsed < 60 { return "Just now".to_owned(); }
    if elapsed < 3_600 { return format!("{} min ago", elapsed / 60); }
    if elapsed < 86_400 { return format!("{} hr ago", elapsed / 3_600); }
    if elapsed < 2_592_000 { return format!("{} days ago", elapsed / 86_400); }
    if elapsed < 31_536_000 { return format!("{} months ago", elapsed / 2_592_000); }
    format!("{} years ago", elapsed / 31_536_000)
}

fn open_project_folder(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe").arg(path).spawn().map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn().map(|_| ())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(path).spawn().map(|_| ())
    }
}

#[derive(Default)]
struct BTreeCounter(std::collections::BTreeMap<String, usize>);

fn panel<R>(ui: &mut egui::Ui, title: &str, subtitle: &str, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    Frame::new().fill(PANEL).stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::same(15))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("◆").size(7.5).color(CYAN));
                ui.label(RichText::new(title).size(11.5).strong().color(TEXT));
            });
            ui.label(RichText::new(subtitle).size(9.5).color(MUTED));
            ui.add_space(10.0);
            add_contents(ui)
        }).inner
}

fn metric_card(ui: &mut egui::Ui, label: &str, value: &str, hint: &str, accent: Color32) {
    Frame::new().fill(PANEL).stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(11)).inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(158.0);
            ui.label(RichText::new(label).size(10.0).strong().color(MUTED));
            ui.add_space(4.0);
            ui.label(RichText::new(value).size(30.0).strong().color(accent));
            ui.label(RichText::new(hint).size(8.5).color(MUTED));
        });
}


fn language_bar(ui: &mut egui::Ui, language: &LanguageStat, proportion: f32, index: usize) {
    let count = format!("{} project{}", language.projects_using, if language.projects_using == 1 { "" } else { "s" });
    bar_row(ui, &language.name, &count, proportion, palette(index));
}

fn simple_bar(ui: &mut egui::Ui, name: &str, value: usize, max: f32, index: usize) {
    bar_row(ui, name, &format_number(value as u64), value as f32 / max.max(1.0), palette(index));
}

fn bar_row(ui: &mut egui::Ui, name: &str, value: &str, proportion: f32, color: Color32) {
    ui.horizontal(|ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).size(10.5).strong().color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(value).size(9.0).color(MUTED));
                });
            });
            ui.add(egui::ProgressBar::new(proportion.clamp(0.0, 1.0)).fill(color).desired_height(7.0));
        });
    });
    ui.add_space(5.0);
}

fn detail_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(9.5).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(9.5).color(TEXT));
        });
    });
    ui.add_space(5.0);
}

fn definition_card(ui: &mut egui::Ui, title: &str, body: &str, accent: Color32) {
    Frame::new().fill(PANEL_HI).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
        ui.label(RichText::new(title).size(9.0).strong().color(accent));
        ui.label(RichText::new(body).size(9.5).color(MUTED));
    });
    ui.add_space(7.0);
}

fn tag(ui: &mut egui::Ui, label: &str, color: Color32) {
    Frame::new().fill(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 25))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 100)))
        .corner_radius(CornerRadius::same(5)).inner_margin(egui::Margin::symmetric(7, 4)).show(ui, |ui| {
            ui.label(RichText::new(label).size(9.0).strong().color(color));
        });
}

fn empty_hint(ui: &mut egui::Ui, message: &str) {
    ui.label(RichText::new(message).size(10.0).color(MUTED).italics());
}

fn palette(index: usize) -> Color32 {
    [BLUE, CYAN, GREEN, PURPLE, AMBER, RED, Color32::from_rgb(114, 186, 229), Color32::from_rgb(210, 139, 192)][index % 8]
}

fn is_drive_root(path: &std::path::Path) -> bool {
    let value = path.as_os_str().to_string_lossy();
    let value = value.strip_prefix(r"\\?\").unwrap_or(value.as_ref());
    let trimmed = value.trim_end_matches('\\').trim_end_matches('/');
    trimmed.len() == 2 && trimmed.as_bytes().get(1) == Some(&b':')
}

fn format_number(value: u64) -> String {
    let raw = value.to_string();
    let mut output = String::new();
    for (index, character) in raw.chars().enumerate() {
        if index > 0 && (raw.len() - index) % 3 == 0 { output.push(','); }
        output.push(character);
    }
    output
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 { size /= 1024.0; unit += 1; }
    if unit == 0 { format!("{} {}", bytes, UNITS[unit]) } else { format!("{size:.1} {}", UNITS[unit]) }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max { return text.to_owned(); }
    format!("{}…", text.chars().take(max.saturating_sub(1)).collect::<String>())
}

fn csv_cell(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn app_data_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("APPDATA") {
        return PathBuf::from(path).join("ProjectAtlas");
    }
    if let Some(path) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(path).join("ProjectAtlas");
    }
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
        .join(".projectatlas")
}

fn load_config() -> AppConfig {
    let path = app_data_dir().join("config.json");
    fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn save_config(config: &AppConfig) {
    let directory = app_data_dir();
    if fs::create_dir_all(&directory).is_err() { return; }
    if let Ok(bytes) = serde_json::to_vec_pretty(config) {
        let _ = fs::write(directory.join("config.json"), bytes);
    }
}

fn load_snapshot() -> Option<ScanSnapshot> {
    let path = app_data_dir().join("snapshot.json");
    fs::read(path).ok()
        .and_then(|bytes| serde_json::from_slice::<ScanSnapshot>(&bytes).ok())
        .filter(|snapshot| snapshot.schema_version >= 2)
}

fn save_snapshot(snapshot: &ScanSnapshot) {
    let directory = app_data_dir();
    if fs::create_dir_all(&directory).is_err() { return; }
    if let Ok(bytes) = serde_json::to_vec(snapshot) {
        let _ = fs::write(directory.join("snapshot.json"), bytes);
    }
}

pub fn configure_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = PANEL;
    visuals.panel_fill = BG;
    visuals.extreme_bg_color = Color32::from_rgb(9, 13, 21);
    visuals.faint_bg_color = PANEL;
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.bg_fill = PANEL_HI;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, MUTED);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(39, 55, 77);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.bg_fill = Color32::from_rgb(39, 92, 139);
    visuals.selection.bg_fill = Color32::from_rgb(36, 91, 143);
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.0));
        style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(12.0));
        style.spacing.item_spacing = Vec2::new(8.0, 7.0);
    });
}

#[cfg(test)]
mod project_catalogue_tests {
    use super::*;

    fn fixture(name: &str, path: &str, files: usize, bytes: u64, lines: usize, language: &str, modified: Option<u64>) -> ProjectInfo {
        ProjectInfo {
            name: name.to_owned(),
            path: PathBuf::from(path),
            kind: "Application".to_owned(),
            files,
            total_bytes: bytes,
            code_lines: lines,
            dominant_language: Some(language.to_owned()),
            last_modified_unix: modified,
            markers: vec!["Cargo manifest".to_owned()],
            frameworks: vec!["egui".to_owned()],
            ..ProjectInfo::default()
        }
    }

    #[test]
    fn project_catalogue_search_matches_name_path_language_framework_and_manifest() {
        let project = fixture("AtlasDesk", r"D:\Projects\AtlasDesk", 12, 4096, 800, "Rust", Some(100));
        assert!(project_matches_query(&project, "atlas"));
        assert!(project_matches_query(&project, "D:\\Projects"));
        assert!(project_matches_query(&project, "rust"));
        assert!(project_matches_query(&project, "EGUI"));
        assert!(project_matches_query(&project, "cargo manifest"));
        assert!(!project_matches_query(&project, "unrelated"));
        assert!(project_matches_query(&project, "   "));
    }

    #[test]
    fn project_catalogue_sort_orders_size_files_code_and_recent_activity() {
        let alpha = fixture("Alpha", "D:/Alpha", 2, 200, 100, "Rust", Some(10));
        let beta = fixture("Beta", "D:/Beta", 9, 100, 900, "Go", Some(30));
        let gamma = fixture("Gamma", "D:/Gamma", 4, 500, 400, "Python", None);

        let mut projects = vec![alpha.clone(), beta.clone(), gamma.clone()];
        sort_project_catalogue(&mut projects, ProjectSort::CodeLines);
        assert_eq!(projects[0].name, "Beta");
        sort_project_catalogue(&mut projects, ProjectSort::Files);
        assert_eq!(projects[0].name, "Beta");
        sort_project_catalogue(&mut projects, ProjectSort::Size);
        assert_eq!(projects[0].name, "Gamma");
        sort_project_catalogue(&mut projects, ProjectSort::RecentlyModified);
        assert_eq!(projects[0].name, "Beta");
        assert_eq!(projects[2].name, "Gamma");
        sort_project_catalogue(&mut projects, ProjectSort::DominantLanguage);
        assert_eq!(projects.iter().map(|p| p.dominant_language.as_deref().unwrap()).collect::<Vec<_>>(), vec!["Go", "Python", "Rust"]);
        sort_project_catalogue(&mut projects, ProjectSort::Name);
        assert_eq!(projects.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["Alpha", "Beta", "Gamma"]);
    }
}

