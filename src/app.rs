use crate::models::{AppConfig, FileCodeStat, LanguageStat, Page, ProjectInfo, ScanRoot, ScanSnapshot};
use crate::scanner::{self, ScanEvent};
use crate::release_info::{APP_VERSION, DIRECT_DEPENDENCIES, RELEASE_HISTORY};
use crate::themes::{theme_palette, ThemeId, ThemePalette};
use crate::styles::{configure_style, style_for_ui, style_spec, ButtonTreatment, StyleId, SurfaceTreatment};
use crate::typography::{
    apply_typography, FontCatalog, FontRole, ScriptRole, TextEffect, TypographyConfig,
};
use eframe::egui::{self, Align, Color32, FontId, Frame, Layout, RichText, CornerRadius, Margin, Stroke, Vec2};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum AppearanceSection {
    #[default]
    Themes,
    Styles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ThemeFilter {
    #[default]
    All,
    Dark,
    Light,
    HighContrast,
}

impl ThemeFilter {
    const ALL: [Self; 4] = [Self::All, Self::Dark, Self::Light, Self::HighContrast];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All themes",
            Self::Dark => "Dark themes",
            Self::Light => "Light themes",
            Self::HighContrast => "High contrast",
        }
    }

    fn matches(self, id: ThemeId, palette: &ThemePalette) -> bool {
        match self {
            Self::All => true,
            Self::Dark => palette.is_dark,
            Self::Light => !palette.is_dark,
            Self::HighContrast => matches!(id, ThemeId::HighContrastDark | ThemeId::HighContrastLight),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum StyleFilter {
    #[default]
    All,
    Compact,
    Balanced,
    Airy,
}

impl StyleFilter {
    const ALL: [Self; 4] = [Self::All, Self::Compact, Self::Balanced, Self::Airy];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All styles",
            Self::Compact => "Dense / compact",
            Self::Balanced => "Balanced",
            Self::Airy => "Airy / spacious",
        }
    }

    fn matches(self, density: crate::styles::Density) -> bool {
        match self {
            Self::All => true,
            Self::Compact => density == crate::styles::Density::Compact,
            Self::Balanced => density == crate::styles::Density::Balanced,
            Self::Airy => density == crate::styles::Density::Airy,
        }
    }
}

pub struct ProjectAtlasApp {
    pub config: AppConfig,
    theme: ThemePalette,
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
    welcome_step: usize,
    appearance_section: AppearanceSection,
    theme_filter: ThemeFilter,
    style_filter: StyleFilter,
    theme_search: String,
    style_search: String,
    font_catalog: FontCatalog,
    font_role: FontRole,
    script_role: ScriptRole,
    font_search: String,
    font_target_script: bool,
    welcome_entered_at: f64,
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
        let theme = theme_palette(config.theme);
        let snapshot = load_snapshot();
        let page = if config.welcome_completed { Page::Overview } else { Page::Welcome };
        Self {
            config,
            theme,
            snapshot,
            page,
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
            welcome_step: 0,
            appearance_section: AppearanceSection::Themes,
            theme_filter: ThemeFilter::All,
            style_filter: StyleFilter::All,
            theme_search: String::new(),
            style_search: String::new(),
            font_catalog: FontCatalog::new(),
            font_role: FontRole::Body,
            script_role: ScriptRole::Devanagari,
            font_search: String::new(),
            font_target_script: false,
            welcome_entered_at: 0.0,
        }
    }

    pub fn configure_context(&mut self, ctx: &egui::Context) {
        configure_theme(ctx, self.config.theme);
        configure_style(ctx, self.config.style);
        let report = apply_typography(ctx, &self.config.typography, &mut self.font_catalog);
        if self.page == Page::Welcome && self.welcome_entered_at == 0.0 {
            self.welcome_entered_at = ctx.input(|input| input.time);
        }
        if !report.missing_families.is_empty() {
            self.status = format!(
                "Typography fallback · not installed: {}",
                report.missing_families.join(", ")
            );
        }
    }

    fn complete_welcome(&mut self, destination: Page) {
        self.config.welcome_completed = true;
        save_config(&self.config);
        self.page = destination;
        self.status = match destination {
            Page::Settings => "Welcome guide complete · configure your scan roots.".to_owned(),
            _ => "Welcome guide complete · your workspace is ready to explore.".to_owned(),
        };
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
        let theme = self.theme;
        egui::Panel::left("atlas-sidebar")
            .exact_size(232.0)
            .resizable(false)
            .frame(Frame::new().fill(theme.sidebar).inner_margin(egui::Margin::same(18)))
            .show(parent_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("◈").size(27.0).color(theme.readable_accent(theme.cyan, theme.sidebar)).strong());
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PROJECTATLAS")
                                .font(FontRole::Heading.font_id(&self.config.typography, 16.0))
                                .strong()
                                .color(theme.text),
                        );
                        ui.label(
                            RichText::new("DEVELOPMENT OBSERVATORY")
                                .font(FontRole::Interface.font_id(&self.config.typography, self.config.typography.interface_size * 0.75))
                                .strong()
                                .color(theme.muted),
                        );
                    });
                });
                ui.add_space(32.0);
                ui.label(RichText::new("WORKSPACE").size(9.0).strong().color(theme.muted));
                ui.add_space(7.0);
                self.nav_item(ui, Page::Overview, "◫", "Overview");
                self.nav_item(ui, Page::Projects, "▦", "Projects");
                self.nav_item(ui, Page::Languages, "⌘", "Languages");
                self.nav_item(ui, Page::Frameworks, "⬡", "Frameworks");
                self.nav_item(ui, Page::Repositories, "⑂", "Repositories");
                ui.add_space(22.0);
                ui.label(RichText::new("CONFIGURATION").size(9.0).strong().color(theme.muted));
                ui.add_space(7.0);
                self.nav_item(ui, Page::Settings, "⚙", "Scan settings");
                self.nav_item(ui, Page::Typography, "Aa", "Typography Studio");
                ui.add_space(18.0);
                ui.label(RichText::new("INFORMATION").size(9.0).strong().color(theme.muted));
                ui.add_space(7.0);
                self.nav_item(ui, Page::Welcome, "⌂", "Getting Started");
                self.nav_item(ui, Page::WhatsNew, "✦", "What's New");
                self.nav_item(ui, Page::About, "ⓘ", "About ProjectAtlas");
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new("LOCAL-FIRST  ·  READ-ONLY").size(8.5).color(theme.muted));
                    ui.label(RichText::new(format!("PROJECTATLAS  {APP_VERSION}")).size(9.0).strong().color(theme.readable_accent(theme.cyan, theme.sidebar)));
                    ui.add_space(6.0);
                    let roots = self.config.roots.iter().filter(|root| root.enabled).count();
                    let root_text = format!("{} scan root{} enabled", roots, if roots == 1 { "" } else { "s" });
                    ui.label(RichText::new(root_text).size(10.0).color(theme.muted));
                });
            });
    }

    fn nav_item(&mut self, ui: &mut egui::Ui, page: Page, glyph: &str, label: &str) {
        let theme = self.theme;
        let component_style = style_for_ui(ui);
        let selected = self.page == page;
        let fill = if selected { theme.panel_hi } else { Color32::TRANSPARENT };
        let text_color = if selected { theme.text } else { theme.muted };
        let response = Frame::new()
            .fill(fill)
            .stroke(if selected { Stroke::new(component_style.border_width, theme.border) } else { Stroke::NONE })
            .corner_radius(CornerRadius::same(component_style.control_radius))
            .inner_margin(egui::Margin::symmetric(component_style.button_padding_x.round() as i8, component_style.button_padding_y.round() as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(glyph).size(16.0).color(if selected {
                        theme.readable_accent(theme.cyan, theme.panel_hi)
                    } else {
                        theme.muted
                    }));
                    ui.label(
                        RichText::new(label)
                            .font(FontRole::Interface.font_id(&self.config.typography, self.config.typography.interface_size))
                            .strong()
                            .color(text_color),
                    );
                });
            });
        if ui.interact(response.response.rect, ui.scope_id().with(label), egui::Sense::click()).clicked() {
            if page == Page::Welcome {
                self.welcome_step = 0;
                self.welcome_entered_at = ui.ctx().input(|input| input.time);
            }
            self.page = page;
        }
        ui.add_space(3.0);
    }
}

impl eframe::App for ProjectAtlasApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let theme = self.theme;
        let ctx = ui.ctx().clone();
        self.poll_scan();
        self.render_sidebar(ui);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme.background).inner_margin(egui::Margin::same(25)))
            .show(ui, |ui| {
                self.render_header(ui);
                ui.add_space(14.0);
                if self.scanning {
                    Frame::new().fill(theme.panel_hi).stroke(Stroke::new(1.0, theme.border))
                        .corner_radius(CornerRadius::same(9)).inner_margin(egui::Margin::symmetric(12, 9))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("INDEXING WORKSPACE").strong().color(theme.readable_accent(theme.cyan, theme.panel_hi)).size(10.0));
                                ui.label(RichText::new(&self.status).color(theme.text).size(11.0));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("Live progress · no estimated percentage").color(theme.muted).size(9.0));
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
                            Page::Welcome => self.render_welcome(ui),
                            Page::Overview => self.render_overview(ui),
                            Page::Projects => self.render_projects(ui),
                            Page::Languages => self.render_languages(ui),
                            Page::Frameworks => self.render_frameworks(ui),
                            Page::Repositories => self.render_repositories(ui),
                            Page::Settings => self.render_settings(ui),
                            Page::Typography => self.render_typography(ui),
                            Page::WhatsNew => self.render_whats_new(ui),
                            Page::About => self.render_about(ui),
                        }
                    });
                ui.separator();
                ui.label(RichText::new(&self.status).size(9.5).color(theme.muted));
            });
        if self.show_drive_scan_warning {
            let mut action: Option<bool> = None;
            egui::Window::new("Whole-drive scan")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(&ctx, |ui| {
                    ui.set_min_width(410.0);
                    ui.label(RichText::new(r"Scanning a drive root can take a long time.").strong().size(14.0).color(theme.text));
                    ui.add_space(6.0);
                    ui.label(RichText::new("A whole-drive scan may walk through SDKs, caches, game assets and unrelated folders. ProjectAtlas now skips common generated and dependency directories, but a drive root is still a very broad search.").size(11.0).color(theme.muted));
                    ui.add_space(8.0);
                    ui.label(RichText::new(r"For faster results, add focused roots such as D:\Development, D:\Projects or individual workspace folders.").size(11.0).color(theme.readable_accent(theme.cyan, theme.panel)));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Use focused folders instead").clicked() { action = Some(false); }
                        if ui.add(egui::Button::new("Scan whole drive anyway").fill(theme.blue)).clicked() { action = Some(true); }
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
        let theme = self.theme;
        let component_style = style_for_ui(ui);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(self.page.title())
                        .font(FontRole::Heading.font_id(&self.config.typography, self.config.typography.heading_size))
                        .strong()
                        .color(theme.text),
                );
                ui.label(
                    RichText::new(self.page.subtitle())
                        .font(FontRole::Body.font_id(&self.config.typography, self.config.typography.body_size))
                        .color(theme.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.scanning {
                    let cancel_button = egui::Button::new(RichText::new("×  CANCEL SCAN").strong().size(10.5).color(theme.accent_text(theme.red)))
                        .fill(theme.red)
                        .stroke(Stroke::new(1.0, theme.red))
                        .corner_radius(CornerRadius::same(component_style.control_radius))
                        .min_size(Vec2::new(126.0, component_style.button_height));
                    if ui.add_enabled(self.scan_cancel.as_ref().is_some_and(|flag| !flag.load(Ordering::Relaxed)), cancel_button).clicked() {
                        self.request_cancel_scan();
                    }
                } else {
                    let scan_button = egui::Button::new(RichText::new("↻  SCAN NOW").strong().size(11.0).color(theme.accent_text(theme.blue)))
                        .fill(theme.blue)
                        .stroke(Stroke::new(1.0, theme.blue))
                        .corner_radius(CornerRadius::same(component_style.control_radius))
                        .min_size(Vec2::new(115.0, component_style.button_height));
                    if ui.add(scan_button).clicked() { self.start_scan(false); }
                }
                if ui.add(egui::Button::new(RichText::new("＋  ADD ROOT").size(10.0).strong())
                    .fill(theme.panel).stroke(Stroke::new(component_style.border_width, theme.border)).corner_radius(CornerRadius::same(component_style.control_radius)).min_size(Vec2::new(105.0, component_style.button_height))).clicked() {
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
        ui.painter().line_segment([egui::pos2(rect.min.x, line_y), egui::pos2(rect.max.x, line_y)], Stroke::new(1.0, theme.border));
        ui.add_space(2.0);
    }

    fn render_overview(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let Some(snapshot) = self.snapshot.clone() else {
            self.render_empty_state(ui);
            return;
        };
        ui.horizontal_wrapped(|ui| {
            metric_card(ui, &theme, "DISCOVERED PROJECTS", &snapshot.projects.len().to_string(), "Applications + script collections", theme.blue);
            metric_card(ui, &theme, "LANGUAGES FOUND", &snapshot.languages.len().to_string(), "Across all recognised files", theme.purple);
            metric_card(ui, &theme, "SOURCE FILES", &format_number(snapshot.total_files as u64), "Recognised code and project files", theme.cyan);
            metric_card(ui, &theme, "CODE LINES", &format_number(snapshot.total_code_lines as u64), "Code, markup and styles", theme.green);
        });
        ui.add_space(17.0);
        ui.columns(2, |columns| {
            panel(&mut columns[0], &theme, "LANGUAGE PRESENCE", "Projects containing each language", |ui| {
                if snapshot.languages.is_empty() {
                    empty_hint(ui, &theme, "No recognised source files yet.");
                } else {
                    let top: Vec<&LanguageStat> = snapshot.languages.iter().take(8).collect();
                    let max = top.iter().map(|s| s.projects_using).max().unwrap_or(1).max(1) as f32;
                    for (index, language) in top.iter().enumerate() {
                        language_bar(ui, &theme, language, language.projects_using as f32 / max, index);
                    }
                    ui.add_space(7.0);
                    ui.label(RichText::new("A project is counted once per language it contains. Totals intentionally overlap.").size(9.5).color(theme.muted));
                }
            });
            panel(&mut columns[1], &theme, "DOMINANT LANGUAGES", "Primary language by code-line volume", |ui| {
                let mut dominant: BTreeCounter = BTreeCounter::default();
                for project in &snapshot.projects {
                    if let Some(language) = &project.dominant_language { *dominant.0.entry(language.clone()).or_default() += 1; }
                }
                let mut ranking: Vec<(String, usize)> = dominant.0.into_iter().collect();
                ranking.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                let max = ranking.first().map(|row| row.1).unwrap_or(1).max(1) as f32;
                if ranking.is_empty() { empty_hint(ui, &theme, "A dominant language appears after code analysis."); }
                for (index, (name, count)) in ranking.iter().take(8).enumerate() {
                    simple_bar(ui, &theme, name, *count, max, index);
                }
                ui.add_space(7.0);
                ui.label(RichText::new("Each project contributes exactly one dominant language, selected by source-code lines.").size(9.5).color(theme.muted));
            });
        });
        ui.add_space(17.0);
        ui.columns(2, |columns| {
            panel(&mut columns[0], &theme, "FRAMEWORK LANDSCAPE", "Detected from project manifests and configuration", |ui| {
                if snapshot.framework_counts.is_empty() { empty_hint(ui, &theme, "No framework signatures found yet."); }
                for (index, (name, count)) in snapshot.framework_counts.iter().take(7).enumerate() {
                    simple_bar(ui, &theme, name, *count, snapshot.framework_counts.first().map(|r| r.1).unwrap_or(1).max(1) as f32, index);
                }
            });
            panel(&mut columns[1], &theme, "SCAN FOOTPRINT", "What ProjectAtlas inspected", |ui| {
                detail_row(ui, &theme, "Repositories", &snapshot.repositories.to_string());
                detail_row(ui, &theme, "Tracked roots", &snapshot.scanned_roots.len().to_string());
                detail_row(ui, &theme, "Indexed source footprint", &format_bytes(snapshot.total_bytes));
                if snapshot.schema_version < 6 {
                    detail_row(ui, &theme,
                        "Legacy excluded files",
                        &format!("{} · rescan to split categories", format_number(snapshot.excluded_files as u64)),
                    );
                } else {
                    detail_row(ui, &theme, "Extension-filtered files", &format_number(snapshot.prefiltered_files as u64));
                    detail_row(ui, &theme, "Oversized analysis inputs", &format_number(snapshot.oversized_files as u64));
                }
                detail_row(ui, &theme, "Scan warnings", &snapshot.errors.len().to_string());
                detail_row(ui, &theme, "Total scan duration", &format!("{:.1}s", snapshot.scan_duration_ms as f64 / 1000.0));
                if snapshot.diagnostics_version >= 1 {
                    detail_row(ui, &theme, "Directory traversal", &format!("{:.1}s", snapshot.traversal_duration_ms as f64 / 1000.0));
                    detail_row(ui, &theme, "Project grouping", &format!("{:.1}s", snapshot.project_grouping_duration_ms as f64 / 1000.0));
                    detail_row(ui, &theme, "Project analysis + cache", &format!("{:.1}s", snapshot.analysis_duration_ms as f64 / 1000.0));
                } else {
                    detail_row(ui, &theme, "Phase timings", "Run a scan to collect diagnostics");
                }
                detail_row(ui, &theme, "Directory entries visited", &snapshot.entries_visited.to_string());
                detail_row(ui, &theme, "CPU workers", &snapshot.worker_threads.to_string());
                detail_row(ui, &theme, "Projects reused", &snapshot.cache_hits.to_string());
                detail_row(ui, &theme, "Unassigned source files", &snapshot.unassigned_files.to_string());
                if let Some(error) = snapshot.errors.first() {
                    ui.add_space(6.0);
                    ui.label(RichText::new(truncate(error, 100)).size(9.0).color(theme.readable_accent(theme.amber, theme.panel)));
                }
            });
        });
        ui.add_space(17.0);
        panel(ui, &theme, "RECENTLY MODIFIED PROJECTS", "Based on the newest file timestamp found inside each project", |ui| {
            let mut recent: Vec<&ProjectInfo> = snapshot.projects.iter().collect();
            recent.sort_by_key(|project| std::cmp::Reverse(project.last_modified_unix.unwrap_or(0)));
            for project in recent.into_iter().take(5) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("▣").color(theme.readable_accent(theme.cyan, theme.panel)));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&project.name).strong().color(theme.text).size(11.0));
                        ui.label(RichText::new(project.path.display().to_string()).color(theme.muted).size(9.0));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(project.dominant_language.as_deref().unwrap_or("—")).color(theme.readable_accent(theme.blue, theme.panel)).size(10.0));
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
        panel(ui, &theme, "LARGEST SOURCE FILES", "The files with the highest Tokei code-line counts across your scanned projects", |ui| {
            if largest_files.is_empty() {
                empty_hint(ui, &theme, "No source files with measurable code lines were found.");
            } else {
                for (index, (project, file)) in largest_files.iter().enumerate() {
                    Frame::new()
                        .fill(if index % 2 == 0 { theme.panel_hi } else { theme.panel })
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(egui::Margin::symmetric(9, 7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{:02}", index + 1)).monospace().color(theme.muted).size(10.0));
                                ui.vertical(|ui| {
                                    let file_name = file.path.file_name()
                                        .and_then(|name| name.to_str())
                                        .unwrap_or("Unknown file");
                                    ui.label(RichText::new(file_name).strong().color(theme.text).size(10.5));
                                    ui.label(RichText::new(format!("{}  ·  {}", project.name, truncate(&file.path.display().to_string(), 105)))
                                        .color(theme.muted).size(8.8));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(format!("{} LOC", format_number(file.code_lines as u64)))
                                        .strong().color(theme.readable_accent(theme.green, theme.panel)).size(10.0));
                                    tag(ui, &file.language, theme.cyan, &theme);
                                });
                            });
                        });
                    ui.add_space(3.0);
                }
                ui.add_space(4.0);
                ui.label(RichText::new("LOC = non-blank, non-comment code lines. Documentation and data-only formats are excluded from this ranking.")
                    .size(9.0).color(theme.muted));
            }
        });
    }

    fn render_empty_state(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        ui.add_space(3.0);
        ui.columns(2, |columns| {
            panel(&mut columns[0], &theme, "YOUR WORKSPACE IS READY TO MAP", "Start with the folders where you actually create software", |ui| {
                ui.add_space(2.0);
                ui.label(RichText::new("Your codebase,
finally in one view.").size(27.0).strong().color(theme.text));
                ui.add_space(7.0);
                ui.label(RichText::new("ProjectAtlas indexes source files and project manifests, then ranks languages by project presence, dominant code lines and total code volume.").size(12.0).color(theme.muted));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("＋  Add development folder").strong().size(11.0))
                        .fill(theme.blue).corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(190.0, 36.0))).clicked() {
                        self.choose_folder();
                    }
                    if ui.add(egui::Button::new(RichText::new("Scan enabled roots").size(11.0))
                        .fill(theme.panel_hi).stroke(Stroke::new(1.0, theme.border)).corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(145.0, 36.0))).clicked() {
                        self.start_scan(false);
                    }
                });
            });
            panel(&mut columns[1], &theme, "WHAT GETS INDEXED", "Useful code intelligence without crawling build output", |ui| {
                definition_card(ui, &theme, "150+ LANGUAGES", "Tokei classifies source, markup and scripting files across the workspace.", theme.blue);
                definition_card(ui, &theme, "PROJECT SIGNATURES", "Manifests identify applications, libraries, game projects and script collections.", theme.purple);
                definition_card(ui, &theme, "LIGHTER SCANS", "Common caches, dependency folders and generated build directories are skipped.", theme.green);
                definition_card(ui, &theme, "READ-ONLY BY DESIGN", "ProjectAtlas inventories files. It never edits, moves or deletes your work.", theme.cyan);
            });
        });
        ui.add_space(13.0);
        panel(ui, &theme, "SCAN LOCATIONS", "Prefer a few focused development folders over an entire drive", |ui| {
            if self.config.roots.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("No scan roots configured yet.").color(theme.muted).size(11.0));
                    if ui.button("Choose a folder…").clicked() { self.choose_folder(); }
                });
            } else {
                for root in &self.config.roots {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if root.enabled { "●" } else { "○" }).color(if root.enabled {
                            theme.readable_accent(theme.green, theme.panel)
                        } else { theme.muted }));
                        ui.label(RichText::new(root.path.display().to_string()).color(theme.text).size(11.0));
                        if is_drive_root(&root.path) {
                            tag(ui, "WHOLE DRIVE · SLOWER", theme.amber, &theme);
                        }
                    });
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new(r"Tip: add D:\Projects or D:\Development instead of D:\ when possible.").size(10.0).color(theme.muted));
        });
    }

    fn render_welcome(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let step = self.welcome_step.min(4);
        let mut destination: Option<Page> = None;
        let mut browse_folders = false;
        let mut next_step: Option<usize> = None;
        let mut theme_choice = self.config.theme;
        let mut style_choice = self.config.style;

        let typography = self.config.typography.clone();
        let now = ui.ctx().input(|input| input.time);
        let welcome_elapsed = (now - self.welcome_entered_at).max(0.0) as f32;
        welcome_hero_canvas(ui, &theme, step, &typography, welcome_elapsed);

        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("THE PROJECTATLAS FIELD GUIDE").size(9.0).strong().color(theme.readable_accent(theme.cyan, theme.background)));
            ui.label(RichText::new("·  Five short steps to map your development world").size(9.0).color(theme.muted));
        });
        ui.add_space(7.0);
        ui.horizontal_wrapped(|ui| {
            let labels = ["Your roots", "Discovery", "Your stack", "Connections", "Local by design"];
            for (index, label) in labels.iter().enumerate() {
                let text = format!("{:02}  {}", index + 1, label);
                if ui.selectable_label(step == index, text).clicked() {
                    self.welcome_step = index;
                }
            }
        });
        ui.add(
            egui::ProgressBar::new((step + 1) as f32 / 5.0)
                .desired_height(5.0)
                .fill(theme.cyan)
                .text(format!("STEP {} OF 5", step + 1)),
        );
        ui.add_space(12.0);

        let (eyebrow, headline, description, detail_title, detail_body, action_label, action_page, accent) = match step {
            0 => (
                "01  /  DEFINE YOUR SCOPE",
                "Start with the folders you trust.",
                "Choose the development locations ProjectAtlas is allowed to inspect. A focused root such as Projects or Development is usually more useful than scanning an entire drive.",
                "A deliberate scan boundary",
                "Your selected folders are saved locally. Disabled roots stay in your list without being scanned, and whole-drive scans require an extra confirmation.",
                "Open scan settings",
                Page::Settings,
                theme.cyan,
            ),
            1 => (
                "02  /  MAP THE WORKSPACE",
                "Discover the projects inside.",
                "ProjectAtlas recognises applications, libraries, tools, game projects, script collections and declared workspaces from their project files and manifests.",
                "Project structure, not just folders",
                "Workspace roots and members are identified separately. Nested projects keep their own file ownership, while the catalogue explains why each project was discovered.",
                "Explore projects",
                Page::Projects,
                theme.blue,
            ),
            2 => (
                "03  /  UNDERSTAND THE STACK",
                "See what your software is built with.",
                "Review programming languages, source volume, dominant-language totals, frameworks, runtimes, tools and direct package declarations.",
                "Useful engineering signals",
                "Language presence and dominant-language totals are separate measures. Technologies are backed by manifest or configuration evidence, and dependencies retain their ecosystem and group.",
                "Explore languages",
                Page::Languages,
                theme.purple,
            ),
            3 => (
                "04  /  FOLLOW THE CONNECTIONS",
                "Move from inventory to context.",
                "Open project profiles, inspect workspace relationships, review Git repositories and export your local snapshot or project catalogue.",
                "From overview to detail",
                "Search and sorting help you locate projects. Profiles connect project markers, languages, technologies, dependencies, workspace membership and repository roots.",
                "Explore repositories",
                Page::Repositories,
                theme.green,
            ),
            _ => (
                "05  /  LOCAL-FIRST BY DESIGN",
                "Your code stays yours.",
                "ProjectAtlas is a read-only observatory. Scanning does not edit, move or delete your work, and the application does not need a network connection to inspect local folders.",
                "Transparent and controllable",
                "You can monitor scan progress, cancel work, inspect diagnostics and reuse locally stored snapshots. Configuration and scan data remain on your machine.",
                "Enter ProjectAtlas",
                Page::Overview,
                theme.amber,
            ),
        };

        ui.columns(2, |columns| {
            panel(&mut columns[0], &theme, eyebrow, "GUIDED PRODUCT TOUR", |ui| {
                let control_style = style_for_ui(ui);
                ui.label(
                    RichText::new(headline)
                        .font(FontRole::Heading.font_id(&typography, typography.heading_size))
                        .strong()
                        .extra_letter_spacing(typography.heading_tracking)
                        .color(theme.text),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(description)
                        .font(FontRole::Body.font_id(&typography, typography.body_size))
                        .color(theme.muted),
                );
                ui.add_space(15.0);
                ui.horizontal_wrapped(|ui| {
                    if step == 0 {
                        let browse = egui::Button::new(
                            RichText::new("＋  Choose a folder").strong().color(theme.accent_text(theme.blue)),
                        )
                        .fill(theme.blue)
                        .corner_radius(CornerRadius::same(control_style.control_radius))
                        .min_size(Vec2::new(160.0, control_style.button_height));
                        if ui.add(browse).clicked() {
                            browse_folders = true;
                        }
                    }
                    let action = egui::Button::new(
                        RichText::new(action_label).strong().color(theme.text),
                    )
                    .fill(theme.panel_hi)
                    .stroke(Stroke::new(control_style.border_width, theme.border))
                    .corner_radius(CornerRadius::same(control_style.control_radius))
                    .min_size(Vec2::new(145.0, control_style.button_height));
                    if ui.add(action).clicked() {
                        destination = Some(action_page);
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(step > 0, egui::Button::new("←  Previous")).clicked() {
                        next_step = Some(step.saturating_sub(1));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if step < 4 {
                            if ui.add(egui::Button::new("Next step  →").fill(theme.blue)
                                .corner_radius(CornerRadius::same(control_style.control_radius))).clicked() {
                                next_step = Some(step + 1);
                            }
                        } else if ui.add(egui::Button::new("Finish introduction  ✓").fill(theme.green)
                            .corner_radius(CornerRadius::same(control_style.control_radius))).clicked() {
                            destination = Some(Page::Overview);
                        }
                    });
                });
            });
            panel(&mut columns[1], &theme, detail_title, "WHAT YOU WILL SEE", |ui| {
                definition_card(ui, &theme, "01  ·  EVIDENCE", detail_body, accent);
                ui.add_space(3.0);
                let root_count = self.config.roots.len();
                let enabled_count = self.config.roots.iter().filter(|root| root.enabled).count();
                detail_row(ui, &theme, "Saved scan roots", &root_count.to_string());
                detail_row(ui, &theme, "Enabled roots", &enabled_count.to_string());
                if let Some(snapshot) = &self.snapshot {
                    detail_row(ui, &theme, "Discovered projects", &snapshot.projects.len().to_string());
                    detail_row(ui, &theme, "Recognised languages", &snapshot.languages.len().to_string());
                    detail_row(ui, &theme, "Git repositories", &snapshot.repositories.to_string());
                } else {
                    empty_hint(ui, &theme, "Your live workspace metrics will appear here after the first scan.");
                }
            });
        });

        if browse_folders {
            self.choose_folder();
        }
        if let Some(next) = next_step {
            self.welcome_step = next.min(4);
        }
        if let Some(page) = destination {
            self.complete_welcome(page);
        }

        ui.add_space(12.0);
        panel(ui, &theme, "MAKE IT YOUR WORKSPACE", "Choose a colour atmosphere and a component construction independently", |ui| {
            ui.columns(2, |columns| {
                columns[0].vertical(|ui| {
                    ui.label(RichText::new("COLOUR THEME").size(8.5).strong().color(theme.muted));
                    egui::ComboBox::from_id_salt("welcome-theme-personalisation")
                        .selected_text(theme_palette(theme_choice).name)
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for theme_id in ThemeId::ALL {
                                ui.selectable_value(&mut theme_choice, theme_id, theme_palette(theme_id).name);
                            }
                        });
                });
                columns[1].vertical(|ui| {
                    ui.label(RichText::new("COMPONENT STYLE").size(8.5).strong().color(theme.muted));
                    egui::ComboBox::from_id_salt("welcome-style-personalisation")
                        .selected_text(style_spec(style_choice).name)
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for style_id in StyleId::ALL {
                                ui.selectable_value(&mut style_choice, style_id, style_spec(style_id).name);
                            }
                        });
                });
            });
        });
        if theme_choice != self.config.theme {
            self.config.theme = theme_choice;
            self.theme = theme_palette(theme_choice);
            save_config(&self.config);
            self.configure_context(ui.ctx());
            self.status = format!("Appearance changed to {}.", self.theme.name);
        }
        if style_choice != self.config.style {
            self.config.style = style_choice;
            save_config(&self.config);
            self.configure_context(ui.ctx());
            self.status = format!("Component style changed to {}.", style_spec(style_choice).name);
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("LOCAL-FIRST").strong().size(8.5).color(theme.cyan));
            ui.label(RichText::new("25 THEMES").strong().size(8.5).color(theme.muted));
            ui.label(RichText::new("25 STYLES").strong().size(8.5).color(theme.muted));
            ui.label(RichText::new("READ-ONLY SCANNING").strong().size(8.5).color(theme.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("Skip introduction").clicked() {
                    self.complete_welcome(Page::Overview);
                }
            });
        });
    }

    fn render_projects(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let Some(snapshot) = self.snapshot.clone() else {
            empty_hint(ui, &theme, "Run your first scan to populate the project catalogue.");
            return;
        };

        let mut filtered: Vec<ProjectInfo> = snapshot.projects.into_iter()
            .filter(|project| project_matches_query(project, &self.search))
            .collect();
        sort_project_catalogue(&mut filtered, self.project_sort);

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} / {} PROJECTS", filtered.len(), self.snapshot.as_ref().map_or(0, |snapshot| snapshot.projects.len()))).strong().color(theme.readable_accent(theme.cyan, theme.background)).size(10.0));
            ui.label(RichText::new("· Search by name, path, language, framework or manifest").color(theme.muted).size(9.5));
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
            panel(&mut columns[0], &theme, "PROJECT CATALOGUE", "Detected applications, workspaces and script collections", |ui| {
                egui::ScrollArea::vertical().max_height(600.0).show(ui, |ui| {
                    for project in &filtered {
                        let selected = self.selected_project.as_ref() == Some(&project.path);
                        let row = Frame::new()
                            .fill(if selected { theme.panel_hi } else { Color32::TRANSPARENT })
                            .stroke(if selected { Stroke::new(1.0, theme.border) } else { Stroke::NONE })
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(9, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(if project.is_collection { "≋" } else { "▣" })
                                        .color(theme.readable_accent(
                                            if project.is_collection { theme.amber } else { theme.cyan },
                                            theme.panel,
                                        )).size(15.0));
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(&project.name).strong().color(theme.text).size(11.0));
                                        ui.label(RichText::new(format!("{} · {} files · {} LOC",
                                            project.kind,
                                            format_number(project.files as u64),
                                            format_number(project.code_lines as u64)))
                                            .color(theme.muted).size(9.0));
                                        ui.label(RichText::new(project.path.display().to_string())
                                            .color(theme.muted).size(8.0));
                                        ui.horizontal_wrapped(|ui| {
                                            if project.is_workspace { tag(ui, "WORKSPACE", theme.amber, &theme); }
                                            if project.workspace_root.is_some() { tag(ui, "MEMBER", theme.purple, &theme); }
                                            if project.is_collection { tag(ui, "COLLECTION", theme.blue, &theme); }
                                        });
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(project.dominant_language.as_deref().unwrap_or("—"))
                                                .color(theme.readable_accent(theme.blue, theme.panel)).size(9.0).strong());
                                            ui.label(RichText::new(format_bytes(project.total_bytes))
                                                .color(theme.muted).size(8.5));
                                        });
                                    });
                                });
                            });
                        if ui.interact(row.response.rect, ui.scope_id().with(project.path.clone()), egui::Sense::click()).clicked() {
                            self.selected_project = Some(project.path.clone());
                        }
                    }
                    if filtered.is_empty() {
                        empty_hint(ui, &theme, "No projects match this search. Try a different name, path, language or framework.");
                    }
                });
            });

            panel(&mut columns[1], &theme, "PROJECT PROFILE", "Technology, source footprint and project evidence", |ui| {
                if let Some(project) = selected_project.as_ref() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&project.name).size(18.0).strong().color(theme.text));
                        if project.is_workspace { tag(ui, "WORKSPACE", theme.amber, &theme); }
                        if project.workspace_root.is_some() { tag(ui, "WORKSPACE MEMBER", theme.purple, &theme); }
                        if project.is_collection { tag(ui, "SCRIPT COLLECTION", theme.blue, &theme); }
                    });
                    ui.label(RichText::new(&project.kind).size(10.0).color(theme.readable_accent(theme.cyan, theme.panel)));
                    ui.add_space(8.0);

                    detail_row(ui, &theme, "Location", &project.path.display().to_string());
                    detail_row(ui, &theme, "Project role", if project.is_workspace { "Workspace root" } else if project.workspace_root.is_some() { "Workspace member" } else if project.is_collection { "Loose source collection" } else { "Standalone project" });
                    if let Some(workspace_root) = &project.workspace_root {
                        detail_row(ui, &theme, "Parent workspace", &workspace_root.display().to_string());
                    }
                    if project.is_workspace {
                        detail_row(ui, &theme, "Declared members", &project.workspace_members.len().to_string());
                    }
                    detail_row(ui, &theme, "Indexed source files", &format_number(project.files as u64));
                    detail_row(ui, &theme, "Project footprint", &format_bytes(project.total_bytes));
                    detail_row(ui, &theme, "Source-code lines", &format_number(project.code_lines as u64));
                    detail_row(ui, &theme, "Dominant language", project.dominant_language.as_deref().unwrap_or("—"));
                    detail_row(ui, &theme, "Last modified", &format_relative_time(project.last_modified_unix));
                    detail_row(ui, &theme, "Git repository", if project.is_git { "Detected" } else { "Not detected" });
                    if let Some(root) = &project.git_root {
                        detail_row(ui, &theme, "Repository root", &root.display().to_string());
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
                    ui.label(RichText::new("LANGUAGE COMPOSITION").size(9.0).strong().color(theme.muted));
                    let mut languages = project.languages.clone();
                    languages.sort_by(|a, b| b.code_lines.cmp(&a.code_lines).then_with(|| a.name.cmp(&b.name)));
                    if languages.is_empty() {
                        empty_hint(ui, &theme, "No language breakdown is available.");
                    }
                    for (index, language) in languages.iter().take(12).enumerate() {
                        let proportion = language.code_lines as f32 / project.code_lines.max(1) as f32;
                        bar_row(ui, &theme,
                            &language.name,
                            &format!("{} LOC", format_number(language.code_lines as u64)),
                            proportion,
                            theme.chart_color(index),
                        );
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("FRAMEWORKS & TOOLS").size(9.0).strong().color(theme.muted));
                    if project.technologies.is_empty() {
                        empty_hint(ui, &theme, "No supported framework or tool declaration/configuration was found.");
                    } else {
                        for technology in &project.technologies {
                            ui.horizontal_wrapped(|ui| {
                                tag(ui, &technology.name, theme.purple, &theme);
                                tag(ui, &technology.category, theme.blue, &theme);
                                tag(ui, &technology.confidence, theme.amber, &theme);
                            });
                            for evidence in technology.evidence.iter().take(3) {
                                ui.label(RichText::new(format!("↳ {evidence}")).size(8.0).color(theme.muted));
                            }
                        }
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("DECLARED DEPENDENCIES · {}", project.dependencies.len())).size(9.0).strong().color(theme.muted));
                    if project.dependencies.is_empty() {
                        empty_hint(ui, &theme, "No direct dependency declarations were parsed from supported manifests.");
                    } else {
                        for dependency in project.dependencies.iter().take(24) {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&dependency.name).strong().color(theme.text).size(8.5));
                                    ui.label(RichText::new(format!("{} · {} · {}", dependency.ecosystem, dependency.group, dependency.manifest))
                                        .size(7.5).color(theme.muted));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(dependency.version_requirement.as_deref().unwrap_or("unspecified"))
                                        .size(8.0).color(theme.readable_accent(theme.cyan, theme.panel)));
                                });
                            });
                        }
                        if project.dependencies.len() > 24 {
                            ui.label(RichText::new(format!("… and {} more declarations", project.dependencies.len() - 24))
                                .size(8.0).color(theme.muted));
                        }
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("DISCOVERY EVIDENCE / MANIFESTS").size(9.0).strong().color(theme.muted));
                    if project.markers.is_empty() {
                        empty_hint(ui, &theme, "No manifest or project marker was recorded.");
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for marker in &project.markers { tag(ui, marker, theme.blue, &theme); }
                        });
                    }

                    if project.is_workspace && !project.workspace_members.is_empty() {
                        ui.add_space(8.0);
                        ui.label(RichText::new("WORKSPACE MEMBERS").size(9.0).strong().color(theme.muted));
                        for member in &project.workspace_members {
                            let member_name = member.file_name().and_then(|name| name.to_str()).unwrap_or("Member");
                            let relative = member.strip_prefix(&project.path).unwrap_or(member);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("↳").color(theme.readable_accent(theme.amber, theme.panel)));
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(member_name).strong().color(theme.text).size(9.0));
                                    ui.label(RichText::new(relative.display().to_string()).color(theme.muted).size(8.0));
                                });
                            });
                        }
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("WHY PROJECTATLAS IDENTIFIED IT").size(9.0).strong().color(theme.muted));
                    if project.discovery_reasons.is_empty() {
                        empty_hint(ui, &theme, "No additional discovery evidence was recorded.");
                    } else {
                        for reason in project.discovery_reasons.iter().take(10) {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("•").color(theme.readable_accent(theme.cyan, theme.panel)).strong());
                                ui.label(RichText::new(reason).size(8.5).color(theme.muted));
                            });
                        }
                    }

                    if !project.largest_files.is_empty() {
                        ui.add_space(10.0);
                        ui.label(RichText::new("LARGEST SOURCE FILES").size(9.0).strong().color(theme.muted));
                        for file in project.largest_files.iter().take(5) {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(file.path.file_name().and_then(|name| name.to_str()).unwrap_or("Source file"))
                                        .strong().color(theme.text).size(9.0));
                                    ui.label(RichText::new(file.language.as_str()).color(theme.muted).size(8.0));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(format!("{} LOC", format_number(file.code_lines as u64)))
                                        .color(theme.readable_accent(theme.cyan, theme.panel)).size(8.5));
                                });
                            });
                        }
                    }
                } else {
                    empty_hint(ui, &theme, "Choose a project from the catalogue to inspect its profile.");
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
        let theme = self.theme;
        let Some(snapshot) = self.snapshot.clone() else { empty_hint(ui, &theme, "Run a scan to build the language rankings."); return; };
        ui.horizontal(|ui| {
            ui.label(RichText::new("RANK BY").size(9.0).strong().color(theme.muted));
            egui::ComboBox::from_id_salt("language-sort")
                .selected_text(match self.language_sort { LanguageSort::Projects => "Projects using language", LanguageSort::Lines => "Code lines", LanguageSort::Dominant => "Dominant project count" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.language_sort, LanguageSort::Projects, "Projects using language");
                    ui.selectable_value(&mut self.language_sort, LanguageSort::Lines, "Code lines");
                    ui.selectable_value(&mut self.language_sort, LanguageSort::Dominant, "Dominant project count");
                });
            ui.label(RichText::new("· A multi-language project appears in multiple presence counts.").size(9.0).color(theme.muted));
        });
        let mut languages = snapshot.languages.clone();
        match self.language_sort {
            LanguageSort::Projects => languages.sort_by(|a, b| b.projects_using.cmp(&a.projects_using).then_with(|| b.code_lines.cmp(&a.code_lines))),
            LanguageSort::Lines => languages.sort_by(|a, b| b.code_lines.cmp(&a.code_lines)),
            LanguageSort::Dominant => languages.sort_by(|a, b| b.projects_dominant.cmp(&a.projects_dominant).then_with(|| b.code_lines.cmp(&a.code_lines))),
        }
        ui.add_space(12.0);
        ui.columns(2, |columns| {
            panel(&mut columns[0], &theme, "LANGUAGE RANKING", "Every recognised language type found", |ui| {
                egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
                    let max = languages.iter().map(|s| match self.language_sort { LanguageSort::Projects => s.projects_using, LanguageSort::Lines => s.code_lines, LanguageSort::Dominant => s.projects_dominant }).max().unwrap_or(1).max(1) as f32;
                    for (index, language) in languages.iter().enumerate() {
                        match self.language_sort {
                            LanguageSort::Projects => language_bar(ui, &theme, language, language.projects_using as f32 / max, index),
                            LanguageSort::Lines => simple_bar(ui, &theme, &language.name, language.code_lines, max, index),
                            LanguageSort::Dominant => simple_bar(ui, &theme, &language.name, language.projects_dominant, max, index),
                        }
                    }
                });
            });
            panel(&mut columns[1], &theme, "METRIC DEFINITIONS", "Three different questions, three honest answers", |ui| {
                definition_card(ui, &theme, "PROJECT PRESENCE", "How many distinct projects contain at least one file of this language? A multi-language project counts in each relevant row.", theme.blue);
                definition_card(ui, &theme, "DOMINANT PROJECTS", "How many projects have this as their largest source-language code-line total? Each project contributes at most one language.", theme.green);
                definition_card(ui, &theme, "CODE VOLUME", "Tokei's language-aware count of non-blank, non-comment code lines. Documentation and configuration are separated from dominant-language ranking.", theme.purple);
                ui.add_space(10.0);
                detail_row(ui, &theme, "Recognised languages", &languages.len().to_string());
                detail_row(ui, &theme, "Total source files", &format_number(snapshot.total_files as u64));
                detail_row(ui, &theme, "Total code lines", &format_number(snapshot.total_code_lines as u64));
            });
        });
    }

    fn render_frameworks(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let Some(snapshot) = self.snapshot.clone() else { empty_hint(ui, &theme, "Run a scan to detect frameworks from manifests."); return; };
        panel(ui, &theme, "FRAMEWORK & TOOL INDEX", "A signature is recorded only when a known manifest or configuration file provides evidence", |ui| {
            if snapshot.framework_counts.is_empty() { empty_hint(ui, &theme, "No supported framework signatures were found in this scan."); }
            for (name, count) in &snapshot.framework_counts {
                ui.horizontal(|ui| {
                    tag(ui, name, theme.purple, &theme);
                    ui.label(RichText::new(format!("{count} project{}", if *count == 1 { "" } else { "s" })).color(theme.text).size(11.0));
                });
                ui.add_space(5.0);
            }
        });
        ui.add_space(12.0);
        panel(ui, &theme, "DETECTION NOTE", "Avoiding false positives", |ui| {
            ui.label(RichText::new("Framework detection is signature-based, not a full dependency resolver. ProjectAtlas reads a small, bounded set of manifest/configuration files and looks for known package identifiers. The project profile shows the files used as evidence. Broader package-manager lockfile parsing is planned for a later release.").size(10.5).color(theme.muted));
        });
    }

    fn render_repositories(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let Some(snapshot) = self.snapshot.clone() else { empty_hint(ui, &theme, "Run a scan to discover Git repositories."); return; };
        let mut repositories: std::collections::BTreeMap<PathBuf, Vec<&ProjectInfo>> = std::collections::BTreeMap::new();
        for project in &snapshot.projects {
            if let Some(root) = &project.git_root { repositories.entry(root.clone()).or_default().push(project); }
        }
        panel(ui, &theme, "GIT REPOSITORIES", &format!("{} unique repositories detected · nested projects are grouped", repositories.len()), |ui| {
            if repositories.is_empty() { empty_hint(ui, &theme, "No Git repositories found inside the discovered project roots."); }
            for (root, projects) in repositories {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("⑂").size(17.0).color(theme.readable_accent(theme.green, theme.panel)));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(root.file_name().and_then(|s| s.to_str()).unwrap_or("Repository")).strong().color(theme.text).size(11.0));
                        ui.label(RichText::new(root.display().to_string()).size(9.0).color(theme.muted));
                        ui.label(RichText::new(format!("{} discovered project component(s)", projects.len())).size(9.0).color(theme.muted));
                    });
                });
                ui.separator();
            }
        });
    }

    fn render_typography(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let mut changed = false;
        let mut refresh_fonts = false;

        panel(ui, &theme, "TYPOGRAPHY FOUNDATION",
            "A complete hierarchy for product identity, reading, interface controls, metrics and code.", |panel_ui| {
                panel_ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("INSTALLED SYSTEM FAMILIES").strong().size(9.0)
                        .color(theme.readable_accent(theme.cyan, theme.panel)));
                    ui.label(RichText::new(format!("{} families discovered", self.font_catalog.family_names().len()))
                        .size(9.0).color(theme.muted));
                    if ui.button("↻  Refresh font catalogue").clicked() { refresh_fonts = true; }
                });
                panel_ui.add_space(5.0);
                panel_ui.label(RichText::new("ProjectAtlas discovers fonts installed on this machine and loads only the faces you assign. Font files are not copied into the application.")
                    .size(10.0).color(theme.muted));
            });

        if refresh_fonts {
            self.font_catalog.refresh();
            changed = true;
            self.status = format!("Font catalogue refreshed · {} families discovered.", self.font_catalog.family_names().len());
        }

        panel(ui, &theme, "SEMANTIC FONT ROLES",
            "Choose a distinct installed family for each typographic job. Role weights are matched from the selected family where available.", |panel_ui| {
                panel_ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ASSIGN FAMILY TO").size(9.0).strong().color(theme.muted));
                    if ui.selectable_label(!self.font_target_script, "Type role").clicked() { self.font_target_script = false; }
                    if ui.selectable_label(self.font_target_script, "Script profile").clicked() { self.font_target_script = true; }
                });
                panel_ui.add_space(5.0);

                if self.font_target_script {
                    egui::ComboBox::from_id_salt("typography-script-role")
                        .selected_text(self.script_role.label())
                        .width(310.0)
                        .show_ui(panel_ui, |ui| {
                            for role in ScriptRole::ALL {
                                ui.selectable_value(&mut self.script_role, role, role.label());
                            }
                        });
                    panel_ui.label(RichText::new("This family is preferred for the selected writing system. Unsupported glyphs continue to use native system fallback.")
                        .size(9.0).color(theme.muted));
                } else {
                    egui::ComboBox::from_id_salt("typography-font-role")
                        .selected_text(self.font_role.label())
                        .width(310.0)
                        .show_ui(panel_ui, |ui| {
                            for role in FontRole::ALL {
                                ui.selectable_value(&mut self.font_role, role, role.label());
                            }
                        });
                    panel_ui.label(RichText::new(self.font_role.description()).size(9.0).color(theme.muted));
                    let mut selected_size = self.font_role.size(&self.config.typography);
                    panel_ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("ROLE SIZE").size(8.5).strong().color(theme.muted));
                        if ui.add(egui::Slider::new(&mut selected_size, 7.0..=64.0).step_by(0.5)).changed() {
                            self.font_role.set_size(&mut self.config.typography, selected_size);
                            changed = true;
                        }
                    });
                    let mut selected_weight = self.font_role.weight(&self.config.typography);
                    panel_ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("ROLE WEIGHT").size(8.5).strong().color(theme.muted));
                        egui::ComboBox::from_id_salt("typography-role-weight")
                            .selected_text(selected_weight.to_string())
                            .width(110.0)
                            .show_ui(ui, |ui| {
                                for weight in [300u16, 400, 500, 600, 700, 800, 900] {
                                    if ui.selectable_value(&mut selected_weight, weight, weight.to_string()).changed() {
                                        self.font_role.set_weight(&mut self.config.typography, weight);
                                        changed = true;
                                    }
                                }
                            });
                    });
                }

                panel_ui.add_space(8.0);
                panel_ui.add_sized(Vec2::new(340.0, 29.0),
                    egui::TextEdit::singleline(&mut self.font_search).hint_text("Search installed font families…"));
            });

        let matches = self.font_catalog.matching_families(&self.font_search, 150);
        let active_family = if self.font_target_script {
            self.script_role.family(&self.config.typography.scripts).to_owned()
        } else {
            self.font_role.family(&self.config.typography).to_owned()
        };
        let target_script = self.font_target_script;
        let target_script_role = self.script_role;
        let target_font_role = self.font_role;

        panel(ui, &theme, "AVAILABLE FONT FAMILIES",
            if target_script {
                "Assign a local face to the selected script profile, or leave it on native system fallback."
            } else {
                "Select a family to update the current semantic role. The chosen face is loaded locally when applied."
            }, |panel_ui| {
                panel_ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{} MATCHING FAMILIES", matches.len()))
                        .size(8.5).strong().color(theme.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Use system fallback").clicked() {
                            if target_script {
                                target_script_role.set_family(&mut self.config.typography.scripts, String::new());
                            } else {
                                target_font_role.set_family(&mut self.config.typography, String::new());
                            }
                            changed = true;
                        }
                    });
                });
                egui::ScrollArea::vertical().id_salt("typography-font-family-list")
                    .max_height(225.0).auto_shrink([false, false]).show(panel_ui, |ui| {
                        egui::Grid::new("typography-font-family-grid")
                            .num_columns(3).spacing(Vec2::new(8.0, 5.0)).show(ui, |grid| {
                                for (index, family) in matches.iter().enumerate() {
                                    let active = family.eq_ignore_ascii_case(&active_family);
                                    let label = if active { format!("✓  {family}") } else { family.clone() };
                                    if grid.selectable_label(active, label).clicked() {
                                        if target_script {
                                            target_script_role.set_family(&mut self.config.typography.scripts, family.clone());
                                        } else {
                                            target_font_role.set_family(&mut self.config.typography, family.clone());
                                        }
                                        changed = true;
                                    }
                                    if (index + 1) % 3 == 0 { grid.end_row(); }
                                }
                            });
                    });
                if active_family.is_empty() {
                    empty_hint(panel_ui, &theme, "Using native system font fallback.");
                } else {
                    panel_ui.label(RichText::new(format!("Current selection · {active_family}"))
                        .size(9.0).color(theme.readable_accent(theme.cyan, theme.panel)));
                }
            });

        panel(ui, &theme, "SCALE, TRACKING & TEXT TREATMENT",
            "Tune the type hierarchy and the welcome title treatment without changing the selected theme or component style.", |panel_ui| {
                panel_ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("GLOBAL TYPE SCALE").size(8.5).strong().color(theme.muted));
                    if ui.add(egui::Slider::new(&mut self.config.typography.scale, 0.85..=1.25).step_by(0.05)).changed() {
                        changed = true;
                    }
                });
                panel_ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("HEADING LETTER SPACING").size(8.5).strong().color(theme.muted));
                    if ui.add(egui::Slider::new(&mut self.config.typography.heading_tracking, -0.5..=2.0).step_by(0.05)).changed() {
                        changed = true;
                    }
                });
                panel_ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("METRIC LETTER SPACING").size(8.5).strong().color(theme.muted));
                    if ui.add(egui::Slider::new(&mut self.config.typography.metric_tracking, -0.5..=2.0).step_by(0.05)).changed() {
                        changed = true;
                    }
                });
                egui::ComboBox::from_id_salt("typography-title-effect")
                    .selected_text(self.config.typography.title_effect.label())
                    .width(220.0)
                    .show_ui(panel_ui, |ui| {
                        for effect in TextEffect::ALL {
                            if ui.selectable_value(&mut self.config.typography.title_effect, effect, effect.label()).changed() {
                                changed = true;
                            }
                        }
                    });
                if panel_ui.checkbox(&mut self.config.typography.animate_welcome_text, "Animate welcome title entrance").changed() {
                    changed = true;
                }
                if panel_ui.button("Restore typography defaults").clicked() {
                    self.config.typography = TypographyConfig::default();
                    self.font_role = FontRole::Body;
                    self.script_role = ScriptRole::Devanagari;
                    self.font_search.clear();
                    changed = true;
                }
            });

        panel(ui, &theme, "LIVE TYPE SPECIMEN",
            "The same semantic roles used throughout the application, shown together for comparison.", |panel_ui| {
                panel_ui.label(RichText::new("A clearer view of your development world.")
                    .font(FontRole::Display.font_id(&self.config.typography, 29.0))
                    .strong()
                    .extra_letter_spacing(self.config.typography.heading_tracking)
                    .color(theme.text));
                panel_ui.add_space(3.0);
                panel_ui.label(RichText::new("Page headings create hierarchy. Body copy stays calm and readable. Controls remain compact, while important numbers receive their own visual voice.")
                    .font(FontRole::Body.font_id(&self.config.typography, 12.5)).color(theme.muted));
                panel_ui.add_space(9.0);
                panel_ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("529")
                        .text_style(egui::TextStyle::Name("projectatlas-metric".into()))
                        .strong()
                        .extra_letter_spacing(self.config.typography.metric_tracking)
                        .color(theme.readable_accent(theme.blue, theme.panel)));
                    ui.vertical(|ui| {
                        ui.label(RichText::new("DISCOVERED PROJECTS").font(FontRole::Interface.font_id(&self.config.typography, self.config.typography.interface_size * 0.75)).strong().color(theme.muted));
                        ui.label(RichText::new("A metric with deliberate emphasis").font(FontRole::Body.font_id(&self.config.typography, 10.0)).color(theme.muted));
                    });
                });
                panel_ui.add_space(7.0);
                Frame::new().fill(theme.extreme_bg).stroke(Stroke::new(1.0, theme.border))
                    .corner_radius(CornerRadius::same(7)).inner_margin(egui::Margin::same(10))
                    .show(panel_ui, |ui| {
                        ui.label(RichText::new("fn main() {  discover_workspace();  }")
                            .font(FontRole::Code.font_id(&self.config.typography, 12.0)).color(theme.text));
                        ui.label(RichText::new(r"D:\Development\ProjectAtlas")
                            .font(FontRole::Code.font_id(&self.config.typography, 10.5)).color(theme.muted));
                    });
            });

        panel(ui, &theme, "SCRIPT & LANGUAGE PROFILES",
            "Language identity is script-aware. Dedicated local families are optional; missing scripts continue through native system fallback.", |panel_ui| {
                egui::Grid::new("typography-script-specimen-grid")
                    .num_columns(2).spacing(Vec2::new(18.0, 10.0)).show(panel_ui, |grid| {
                        for (index, script) in ScriptRole::ALL.iter().copied().enumerate() {
                            grid.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(script.label()).size(8.5).strong().color(theme.text));
                                    if script == self.script_role { tag(ui, "EDITING", theme.cyan, &theme); }
                                });
                                ui.label(RichText::new(script.sample())
                                    .font(script.font_id(16.0, &self.config.typography))
                                    .color(theme.text));
                                let family = script.family(&self.config.typography.scripts);
                                ui.label(RichText::new(if family.is_empty() {
                                    "Native system fallback".to_owned()
                                } else {
                                    family.to_owned()
                                }).size(8.0).color(theme.muted));
                            });
                            if index % 2 == 1 { grid.end_row(); }
                        }
                    });
            });

        if changed {
            save_config(&self.config);
            self.status = "Typography preferences saved and applied.".to_owned();
            let ctx = ui.ctx().clone();
            self.configure_context(&ctx);
        }
    }

    fn render_settings(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let mut selected_theme = None;
        let mut selected_style = None;

        panel(
            ui,
            &theme,
            "APPEARANCE STUDIO",
            "Choose a colour theme and a component style independently. Only one catalogue is shown at a time.",
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    let themes_selected = self.appearance_section == AppearanceSection::Themes;
                    let styles_selected = self.appearance_section == AppearanceSection::Styles;

                    if ui.selectable_label(
                        themes_selected,
                        RichText::new("◈  THEMES  ·  25").strong(),
                    ).clicked() {
                        self.appearance_section = AppearanceSection::Themes;
                    }

                    if ui.selectable_label(
                        styles_selected,
                        RichText::new("▦  STYLES  ·  25").strong(),
                    ).clicked() {
                        self.appearance_section = AppearanceSection::Styles;
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("25 × 25 independent combinations")
                                .size(9.0)
                                .color(theme.muted),
                        );
                    });
                });

                ui.add_space(8.0);
                ui.separator();

                match self.appearance_section {
                    AppearanceSection::Themes => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("ACTIVE THEME  ·  {}", theme.name))
                                    .strong()
                                    .color(theme.readable_accent(theme.cyan, theme.panel)),
                            );

                            egui::ComboBox::from_id_salt("appearance-theme-filter")
                                .selected_text(self.theme_filter.label())
                                .width(155.0)
                                .show_ui(ui, |ui| {
                                    for filter in ThemeFilter::ALL {
                                        ui.selectable_value(
                                            &mut self.theme_filter,
                                            filter,
                                            filter.label(),
                                        );
                                    }
                                });

                            ui.add_sized(
                                Vec2::new(220.0, 27.0),
                                egui::TextEdit::singleline(&mut self.theme_search)
                                    .hint_text("Search themes…"),
                            );
                        });

                        let query = self.theme_search.trim().to_lowercase();
                        let visible: Vec<ThemeId> = ThemeId::ALL
                            .iter()
                            .copied()
                            .filter(|id| {
                                let palette = theme_palette(*id);
                                self.theme_filter.matches(*id, &palette)
                                    && (query.is_empty()
                                        || format!("{} {}", palette.name, palette.description)
                                            .to_lowercase()
                                            .contains(&query))
                            })
                            .collect();

                        ui.add_space(7.0);
                        ui.label(
                            RichText::new(format!("SHOWING {} OF 25 THEMES", visible.len()))
                                .size(8.5)
                                .strong()
                                .color(theme.muted),
                        );
                        ui.add_space(6.0);

                        if visible.is_empty() {
                            empty_hint(ui, &theme, "No themes match this filter. Try another category or search.");
                        } else {
                            let available_width = ui.available_width();
                            let columns = appearance_grid_columns(available_width, 250.0, 4);
                            let tile_width = appearance_grid_tile_width(available_width, columns, 10.0);

                            egui::ScrollArea::vertical()
                                .id_salt("appearance-theme-catalogue-scroll")
                                .max_height(430.0)
                                .auto_shrink([false, false])
                                .show(ui, |scroll_ui| {
                                    egui::Grid::new("appearance-theme-catalogue-grid")
                                        .num_columns(columns)
                                        .spacing(Vec2::new(10.0, 10.0))
                                        .show(scroll_ui, |grid_ui| {
                                            for (index, id) in visible.iter().copied().enumerate() {
                                                grid_ui.allocate_ui_with_layout(
                                                    Vec2::new(tile_width, 116.0),
                                                    Layout::top_down(Align::Min),
                                                    |tile_ui| {
                                                        if theme_card(
                                                            tile_ui,
                                                            id,
                                                            self.config.theme,
                                                            tile_width,
                                                            116.0,
                                                        ) {
                                                            selected_theme = Some(id);
                                                        }
                                                    },
                                                );

                                                if (index + 1) % columns == 0 {
                                                    grid_ui.end_row();
                                                }
                                            }
                                        });
                                });
                        }
                    }

                    AppearanceSection::Styles => {
                        let active_style = style_spec(self.config.style);

                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("ACTIVE STYLE  ·  {}", active_style.name))
                                    .strong()
                                    .color(theme.readable_accent(theme.cyan, theme.panel)),
                            );

                            egui::ComboBox::from_id_salt("appearance-style-filter")
                                .selected_text(self.style_filter.label())
                                .width(155.0)
                                .show_ui(ui, |ui| {
                                    for filter in StyleFilter::ALL {
                                        ui.selectable_value(
                                            &mut self.style_filter,
                                            filter,
                                            filter.label(),
                                        );
                                    }
                                });

                            ui.add_sized(
                                Vec2::new(220.0, 27.0),
                                egui::TextEdit::singleline(&mut self.style_search)
                                    .hint_text("Search styles…"),
                            );
                        });

                        ui.label(
                            RichText::new("Styles change component geometry, spacing, surfaces and control construction—not colour palettes.")
                                .size(9.0)
                                .color(theme.muted),
                        );

                        let query = self.style_search.trim().to_lowercase();
                        let visible: Vec<StyleId> = StyleId::ALL
                            .iter()
                            .copied()
                            .filter(|id| {
                                let spec = style_spec(*id);
                                self.style_filter.matches(spec.density)
                                    && (query.is_empty()
                                        || format!("{} {}", spec.name, spec.description)
                                            .to_lowercase()
                                            .contains(&query))
                            })
                            .collect();

                        ui.add_space(7.0);
                        ui.label(
                            RichText::new(format!("SHOWING {} OF 25 STYLES", visible.len()))
                                .size(8.5)
                                .strong()
                                .color(theme.muted),
                        );
                        ui.add_space(6.0);

                        if visible.is_empty() {
                            empty_hint(ui, &theme, "No styles match this filter. Try another density or search.");
                        } else {
                            let available_width = ui.available_width();
                            let columns = appearance_grid_columns(available_width, 330.0, 3);
                            let tile_width = appearance_grid_tile_width(available_width, columns, 10.0);

                            egui::ScrollArea::vertical()
                                .id_salt("appearance-style-catalogue-scroll")
                                .max_height(460.0)
                                .auto_shrink([false, false])
                                .show(ui, |scroll_ui| {
                                    egui::Grid::new("appearance-style-catalogue-grid")
                                        .num_columns(columns)
                                        .spacing(Vec2::new(10.0, 10.0))
                                        .show(scroll_ui, |grid_ui| {
                                            for (index, id) in visible.iter().copied().enumerate() {
                                                grid_ui.allocate_ui_with_layout(
                                                    Vec2::new(tile_width, 164.0),
                                                    Layout::top_down(Align::Min),
                                                    |tile_ui| {
                                                        if style_card(
                                                            tile_ui,
                                                            id,
                                                            self.config.style,
                                                            &theme,
                                                            tile_width,
                                                            164.0,
                                                        ) {
                                                            selected_style = Some(id);
                                                        }
                                                    },
                                                );

                                                if (index + 1) % columns == 0 {
                                                    grid_ui.end_row();
                                                }
                                            }
                                        });
                                });
                        }
                    }
                }
            },
        );

        if let Some(theme_id) = selected_theme {
            self.config.theme = theme_id;
            self.theme = theme_palette(theme_id);
            save_config(&self.config);
            self.configure_context(ui.ctx());
            self.status = format!("Appearance theme changed to {}.", self.theme.name);
        }

        if let Some(style_id) = selected_style {
            self.config.style = style_id;
            save_config(&self.config);
            self.configure_context(ui.ctx());
            self.status = format!("Component style changed to {}.", style_spec(style_id).name);
        }

        ui.add_space(12.0);
        panel(ui, &theme, "SCAN ROOTS", "Select parent folders ProjectAtlas should inspect", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Folder path").color(theme.muted).size(10.0));
                ui.text_edit_singleline(&mut self.new_root);
                if ui.button("Browse…").clicked() { self.choose_folder(); }
                if ui.button("＋ Add").clicked() {
                    let path = PathBuf::from(self.new_root.trim());
                    if !self.new_root.trim().is_empty() { self.add_root(path); self.new_root.clear(); }
                }
            });
            ui.add_space(8.0);
            if self.config.roots.is_empty() { empty_hint(ui, &theme, "No scan roots configured. Add a development directory to get started."); }
            let mut remove_index = None;
            let mut roots_changed = false;
            for (index, root) in self.config.roots.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    roots_changed |= ui.checkbox(&mut root.enabled, "").changed();
                    ui.vertical(|ui| {
                        ui.label(RichText::new(root.path.display().to_string()).color(theme.text).size(10.5));
                        ui.label(RichText::new(if root.path.is_dir() { "Directory available" } else { "Directory not found" })
                            .color(theme.readable_accent(
                                if root.path.is_dir() { theme.green } else { theme.red },
                                theme.panel,
                            )).size(9.5));
                    });
                    if is_drive_root(&root.path) { tag(ui, "WHOLE DRIVE · CONFIRM BEFORE SCAN", theme.amber, &theme); }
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
            ui.label(RichText::new("The scanner is read-only. It filters known non-source formats (subtitles, media, images, documents, archives, generic TXT/log files) before Tokei, while retaining source, web/markup, JSON/YAML and Markdown inputs. It also skips common dependency/cache/build folders, respects ignore files and never modifies your files. Whole-drive roots require confirmation.").size(9.5).color(theme.muted));
        });
        ui.add_space(12.0);
        panel(ui, &theme, "SCAN PERFORMANCE", "How ProjectAtlas uses your hardware", |ui| {
            detail_row(ui, &theme, "Language engine", "Tokei · 150+ language definitions");
            detail_row(ui, &theme, "Traversal", "Parallel filesystem workers · up to 12 threads");
            detail_row(ui, &theme, "Project analysis", "Parallel CPU analysis across projects");
            detail_row(ui, &theme, "Incremental reuse", "Reuses unchanged project profiles by file metadata fingerprint");
            detail_row(ui, &theme, "GPU compute", "Not used for scanning · directory enumeration and file I/O are CPU / storage bound");
            detail_row(ui, &theme, "GPU rendering", "OpenGL / Glow · hardware accelerated when supported by the graphics driver");
            detail_row(ui, &theme, "Persistence", "Local JSON snapshot and project fingerprints");
            detail_row(ui, &theme, "Network access", "None required for scanning");
            ui.add_space(8.0);
            ui.checkbox(
                &mut self.force_full_reanalysis,
                "Force full source re-analysis on the next scan (ignore cached project results)",
            );
            ui.label(RichText::new("Normal scans still walk the selected folders to detect additions and removals, but unchanged projects reuse their previous language/framework analysis. File changes are detected using path, size and modified-time metadata. Use a full re-analysis when you suspect a file changed without its metadata being updated.").size(9.5).color(theme.muted));
        });
    }

    fn render_whats_new(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        for (index, release) in RELEASE_HISTORY.iter().enumerate() {
            panel(ui, &theme, release.title, release.subtitle, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(release.version).size(18.0).strong().color(theme.readable_accent(theme.cyan, theme.panel)));
                    if index == 0 {
                        tag(ui, "CURRENT BUILD", theme.green, &theme);
                    }
                });
                ui.add_space(5.0);
                ui.label(RichText::new(release.summary).size(10.5).color(theme.text));
                ui.add_space(8.0);
                for change in release.changes {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("•").color(theme.readable_accent(theme.cyan, theme.panel)).strong());
                        ui.label(RichText::new(*change).size(9.5).color(theme.muted));
                    });
                    ui.add_space(4.0);
                }
            });
            ui.add_space(12.0);
        }
        ui.label(RichText::new("Release notes describe user-visible changes. Internal dependency updates and maintenance-only commits may not appear here.").size(9.0).color(theme.muted).italics());
    }

    fn render_about(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        ui.columns(2, |columns| {
            panel(&mut columns[0], &theme, "PROJECTATLAS", "A local-first development ecosystem observatory", |ui| {
                ui.label(RichText::new("Explore your code. Understand your ecosystem.").size(15.0).strong().color(theme.text));
                ui.add_space(7.0);
                ui.label(RichText::new("ProjectAtlas discovers software projects inside folders you choose, then analyses their languages, frameworks, source footprint and Git repository structure.").size(10.0).color(theme.muted));
                ui.add_space(10.0);
                detail_row(ui, &theme, "Application version", APP_VERSION);
                detail_row(ui, &theme, "Language", "Rust · Edition 2024");
                detail_row(ui, &theme, "Desktop UI", "eframe / egui");
                detail_row(ui, &theme, "Renderer", "Glow / OpenGL");
                detail_row(ui, &theme, "Operating focus", "Windows desktop");
                detail_row(ui, &theme, "Operating model", "Local-first · read-only");
                ui.add_space(8.0);
                ui.hyperlink_to("ProjectAtlas on GitHub", "https://github.com/eddie-klyntar/ProjectAtlas");
                ui.hyperlink_to("Project licence · MIT", "https://github.com/eddie-klyntar/ProjectAtlas/blob/main/LICENSE");
            });
            panel(&mut columns[1], &theme, "CREDITS & ACKNOWLEDGEMENTS", "People and tools behind this project", |ui| {
                ui.label(RichText::new("Aryan").size(13.0).strong().color(theme.readable_accent(theme.cyan, theme.panel)));
                ui.label(RichText::new("Project creator · concept, product direction, requirements, prioritisation, hands-on testing and final decisions.").size(9.5).color(theme.muted));
                ui.add_space(12.0);
                ui.hyperlink_to("ChatGPT · OpenAI", "https://openai.com/chatgpt/");
                ui.label(RichText::new("AI-assisted development collaborator · brainstorming, architecture discussions, code drafting, debugging support and test planning.").size(9.5).color(theme.muted));
                ui.add_space(12.0);
                ui.label(RichText::new("Open-source maintainers").size(13.0).strong().color(theme.readable_accent(theme.green, theme.panel)));
                ui.label(RichText::new("Thanks to the authors and maintainers of the Rust crates and wider open-source projects listed below. ProjectAtlas depends on their work rather than reimplementing those foundations.").size(9.5).color(theme.muted));
                ui.add_space(10.0);
                ui.label(RichText::new("Project direction, source review, release decisions and validation remain with the project creator. ChatGPT is credited as an AI tool, not as a human author or rights holder.").size(9.0).color(theme.muted).italics());
            });
        });
        ui.add_space(12.0);
        panel(ui, &theme, "DIRECT DEPENDENCIES", "Runtime crates declared by ProjectAtlas · versions pinned by Cargo.lock", |ui| {
            for dependency in DIRECT_DEPENDENCIES {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.hyperlink_to(dependency.name, dependency.url);
                            ui.label(RichText::new(dependency.version).size(9.0).color(theme.readable_accent(theme.cyan, theme.panel)).monospace());
                        });
                        ui.label(RichText::new(dependency.purpose).size(9.0).color(theme.muted));
                    });
                });
                ui.separator();
            }
            ui.add_space(4.0);
            ui.label(RichText::new("These are direct dependencies. Cargo.lock also records the transitive dependencies they bring in; each dependency remains governed by its own licence and notices.").size(9.0).color(theme.muted));
        });
        ui.add_space(12.0);
        panel(ui, &theme, "LICENSING", "ProjectAtlas and third-party software", |ui| {
            ui.label(RichText::new("ProjectAtlas is distributed under the MIT licence. Third-party crates and bundled components retain their respective licences and copyright notices. Consult the repository's LICENSE file and each upstream package for the applicable terms.").size(9.5).color(theme.muted));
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

fn welcome_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn paint_welcome_text(
    painter: &egui::Painter,
    position: egui::Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    effect: TextEffect,
    alpha: u8,
) {
    let foreground = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
    match effect {
        TextEffect::SoftShadow => {
            painter.text(
                position + Vec2::new(0.0, 2.0),
                egui::Align2::LEFT_CENTER,
                text,
                font.clone(),
                welcome_alpha(Color32::BLACK, (alpha as f32 * 0.42) as u8),
            );
        }
        TextEffect::Outline => {
            let outline = welcome_alpha(Color32::BLACK, (alpha as f32 * 0.72) as u8);
            for offset in [
                Vec2::new(-0.75, 0.0),
                Vec2::new(0.75, 0.0),
                Vec2::new(0.0, -0.75),
                Vec2::new(0.0, 0.75),
            ] {
                painter.text(
                    position + offset,
                    egui::Align2::LEFT_CENTER,
                    text,
                    font.clone(),
                    outline,
                );
            }
        }
        TextEffect::None => {}
    }
    painter.text(position, egui::Align2::LEFT_CENTER, text, font, foreground);
}

fn welcome_hero_canvas(
    ui: &mut egui::Ui,
    theme: &ThemePalette,
    step: usize,
    typography: &TypographyConfig,
    elapsed: f32,
) {
    let style = style_for_ui(ui);
    let time = ui.ctx().input(|input| input.time) as f32;
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(32));
    Frame::new()
        .fill(theme.panel)
        .stroke(Stroke::new(style.border_width.max(1.0), theme.border))
        .corner_radius(CornerRadius::same(style.panel_radius))
        .inner_margin(egui::Margin::same(style.panel_padding))
        .show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 230.0), egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, CornerRadius::same(style.card_radius), theme.panel_hi);

            let grid_color = welcome_alpha(theme.border, 92);
            for column in 0..18 {
                let x = rect.left() + 12.0 + column as f32 * (rect.width() - 24.0) / 17.0;
                painter.line_segment(
                    [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                    Stroke::new(0.55, grid_color),
                );
            }
            for row in 0..7 {
                let y = rect.top() + 10.0 + row as f32 * (rect.height() - 20.0) / 6.0;
                painter.line_segment(
                    [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                    Stroke::new(0.55, grid_color),
                );
            }

            let pointer_offset = response.hover_pos().map(|pos| {
                Vec2::new((pos.x - rect.center().x) * 0.012, (pos.y - rect.center().y) * 0.012)
            }).unwrap_or(Vec2::ZERO);
            let center = egui::pos2(rect.right() - 170.0 + pointer_offset.x, rect.center().y + pointer_offset.y);
            let pulse = (time * 1.35).sin() * 0.5 + 0.5;
            for ring in 0..4 {
                let radius = 34.0 + ring as f32 * 23.0 + pulse * (3.0 + ring as f32);
                let color = if ring % 2 == 0 { theme.cyan } else { theme.blue };
                painter.circle_stroke(center, radius, Stroke::new(1.0, welcome_alpha(color, 55 + ring as u8 * 14)));
            }
            let nodes = [
                egui::pos2(center.x - 72.0, center.y - 36.0),
                egui::pos2(center.x + 70.0, center.y - 50.0),
                egui::pos2(center.x + 87.0, center.y + 35.0),
                egui::pos2(center.x - 57.0, center.y + 56.0),
                egui::pos2(center.x, center.y - 88.0),
                egui::pos2(center.x + 4.0, center.y + 88.0),
            ];
            for (a, b) in [(0usize, 1usize), (1, 2), (2, 5), (5, 3), (3, 0), (4, 1), (4, 0), (0, 5)] {
                painter.line_segment([nodes[a], nodes[b]], Stroke::new(1.0, welcome_alpha(theme.cyan, 105)));
            }
            for (index, node) in nodes.iter().enumerate() {
                let local_pulse = (time * 1.8 + index as f32 * 0.7).sin() * 0.5 + 0.5;
                let radius = 3.2 + local_pulse * 2.4;
                let color = if index % 2 == 0 { theme.cyan } else { theme.blue };
                painter.circle_filled(*node, radius + 3.0, welcome_alpha(color, 24));
                painter.circle_filled(*node, radius, color);
            }
            painter.circle_filled(center, 8.0 + pulse * 2.0, theme.cyan);
            painter.circle_stroke(center, 15.0 + pulse * 4.0, Stroke::new(1.5, welcome_alpha(theme.cyan, 150)));

            let scan_phase = (time * 0.12).fract();
            let scan_x = rect.left() + scan_phase * rect.width();
            painter.line_segment(
                [egui::pos2(scan_x, rect.top() + 4.0), egui::pos2(scan_x, rect.bottom() - 4.0)],
                Stroke::new(1.0, welcome_alpha(theme.cyan, 45)),
            );

            let accent = match step {
                0 => theme.cyan,
                1 => theme.blue,
                2 => theme.purple,
                3 => theme.green,
                _ => theme.amber,
            };
            let left = rect.left() + 25.0;
            painter.text(
                egui::pos2(left, rect.top() + 34.0),
                egui::Align2::LEFT_CENTER,
                "PROJECTATLAS  /  DEVELOPMENT OBSERVATORY",
                FontRole::Interface.font_id(typography, 9.5),
                accent,
            );
            let title_offset = if typography.animate_welcome_text && elapsed < 0.85 {
                (1.0 - (elapsed / 0.85).clamp(0.0, 1.0)).powi(2) * 9.0
            } else {
                0.0
            };
            let title_alpha = if typography.animate_welcome_text {
                ((elapsed / 0.85).clamp(0.0, 1.0) * 255.0) as u8
            } else {
                255
            };
            if typography.animate_welcome_text && elapsed < 0.85 {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(32));
            }
            paint_welcome_text(
                &painter,
                egui::pos2(left, rect.top() + 82.0 + title_offset),
                "Map your development",
                FontRole::Display.font_id(typography, typography.display_size),
                theme.text,
                typography.title_effect,
                title_alpha,
            );
            paint_welcome_text(
                &painter,
                egui::pos2(left, rect.top() + 118.0 + title_offset),
                "world. Understand every layer.",
                FontRole::Display.font_id(typography, typography.display_size),
                theme.text,
                typography.title_effect,
                title_alpha,
            );
            painter.text(
                egui::pos2(left, rect.top() + 164.0),
                egui::Align2::LEFT_CENTER,
                "PROJECT DISCOVERY  /  LANGUAGE INTELLIGENCE  /  LOCAL-FIRST",
                FontRole::Interface.font_id(typography, 9.0),
                theme.muted,
            );
            let status = format!("FIELD GUIDE  ·  STEP {:02}/05", step + 1);
            painter.text(
                egui::pos2(left, rect.bottom() - 25.0),
                egui::Align2::LEFT_CENTER,
                status,
                FontRole::Interface.font_id(typography, 8.5),
                welcome_alpha(theme.text, 190),
            );
            for particle in 0..9 {
                let phase = time * (0.25 + particle as f32 * 0.013) + particle as f32 * 1.7;
                let x = rect.left() + 18.0 + (phase.sin() * 0.5 + 0.5) * (rect.width() - 36.0);
                let y = rect.top() + 12.0 + ((phase * 0.73).cos() * 0.5 + 0.5) * (rect.height() - 24.0);
                painter.circle_filled(egui::pos2(x, y), 1.1 + (phase.sin().abs() * 1.0), welcome_alpha(theme.cyan, 105));
            }
        });
}

fn surface_fill(theme: &ThemePalette, surface: SurfaceTreatment) -> Color32 {
    match surface {
        SurfaceTreatment::Outlined | SurfaceTreatment::Grid | SurfaceTreatment::Ledger | SurfaceTreatment::Minimal => theme.background,
        SurfaceTreatment::Inset | SurfaceTreatment::Segmented => theme.panel_hi,
        SurfaceTreatment::Framed | SurfaceTreatment::Raised | SurfaceTreatment::Rail | SurfaceTreatment::Block => theme.panel,
    }
}

fn panel<R>(
    ui: &mut egui::Ui,
    theme: &ThemePalette,
    title: &str,
    subtitle: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let style = style_for_ui(ui);
    let response = Frame::new()
        .fill(surface_fill(theme, style.surface))
        .stroke(Stroke::new(style.border_width, theme.border))
        .corner_radius(CornerRadius::same(style.panel_radius))
        .inner_margin(egui::Margin::same(style.panel_padding))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("◆").size(7.5).color(theme.cyan));
                ui.label(RichText::new(title).size(11.5).strong().color(theme.text));
            });
            ui.label(RichText::new(subtitle).size(9.5).color(theme.muted));
            if style.strong_separators {
                ui.separator();
            } else {
                ui.add_space(style.spacing_y);
            }
            add(ui)
        });
    if style.accent_rail {
        let rect = response.response.rect;
        ui.painter().line_segment(
            [egui::pos2(rect.left() + 2.0, rect.top() + 7.0), egui::pos2(rect.left() + 2.0, rect.bottom() - 7.0)],
            Stroke::new(style.border_width.max(1.0), theme.cyan),
        );
    }
    response.inner
}
fn appearance_grid_columns(available_width: f32, minimum_tile_width: f32, maximum_columns: usize) -> usize {
    if !available_width.is_finite() || maximum_columns == 0 {
        return 1;
    }

    let gap = 10.0;
    let minimum = minimum_tile_width.max(180.0);
    let columns = ((available_width.max(0.0) + gap) / (minimum + gap)).floor() as usize;
    columns.clamp(1, maximum_columns)
}

fn appearance_grid_tile_width(available_width: f32, columns: usize, gap: f32) -> f32 {
    let count = columns.max(1);
    ((available_width - gap * count.saturating_sub(1) as f32) / count as f32).max(180.0)
}

fn card_inner_min_height(tile_height: f32, vertical_padding: f32) -> f32 {
    (tile_height - vertical_padding * 2.0 - 2.0).max(64.0)
}

fn theme_card(
    ui: &mut egui::Ui,
    id: ThemeId,
    selected: ThemeId,
    tile_width: f32,
    tile_height: f32,
) -> bool {
    let palette = theme_palette(id);
    let active = id == selected;
    let style = style_for_ui(ui);
    let horizontal_padding = style.card_padding.max(6) as f32;
    let inner_width = (tile_width - horizontal_padding * 2.0 - 4.0).max(170.0);

    ui.set_width(tile_width);
    let frame = Frame::new()
        .fill(surface_fill(&palette, style.surface))
        .stroke(Stroke::new(
            if active { 2.0 } else { style.border_width },
            if active { palette.cyan } else { palette.border },
        ))
        .corner_radius(CornerRadius::same(style.card_radius))
        .inner_margin(egui::Margin::same(style.card_padding));

    let response = frame.show(ui, |ui| {
        ui.set_width(inner_width);
        ui.set_min_height(card_inner_min_height(tile_height, horizontal_padding));
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(palette.name)
                    .size(11.5)
                    .strong()
                    .color(palette.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(if palette.is_dark { "DARK" } else { "LIGHT" })
                        .size(8.0)
                        .strong()
                        .color(palette.muted),
                );
            });
        });
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            for color in [
                palette.background,
                palette.panel_hi,
                palette.cyan,
                palette.blue,
                palette.green,
            ] {
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(29.0, 8.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(rect, CornerRadius::same(2), color);
            }
        });
        ui.add_space(5.0);
        ui.label(
            RichText::new(palette.description)
                .size(8.5)
                .color(palette.muted),
        );
    });

    ui.interact(response.response.rect, ui.scope_id().with(id), egui::Sense::click())
        .on_hover_text(format!("{} · {}", palette.name, palette.description))
        .clicked()
}

fn style_card(
    ui: &mut egui::Ui,
    id: StyleId,
    selected: StyleId,
    theme: &ThemePalette,
    tile_width: f32,
    tile_height: f32,
) -> bool {
    let spec = style_spec(id);
    let active = id == selected;
    let inner_width = (tile_width - spec.card_padding as f32 * 2.0 - 4.0).max(210.0);

    ui.set_width(tile_width);
    let response = Frame::new()
        .fill(surface_fill(theme, spec.surface))
        .stroke(Stroke::new(
            if active { 2.0 } else { spec.border_width },
            if active { theme.cyan } else { theme.border },
        ))
        .corner_radius(CornerRadius::same(spec.card_radius))
        .inner_margin(egui::Margin::same(spec.card_padding))
        .show(ui, |ui| {
            ui.set_width(inner_width);
            ui.set_min_height(card_inner_min_height(
                tile_height,
                spec.card_padding as f32,
            ));

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(spec.name)
                        .size(10.5)
                        .strong()
                        .color(theme.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let density = match spec.density {
                        crate::styles::Density::Compact => "DENSE",
                        crate::styles::Density::Balanced => "BALANCED",
                        crate::styles::Density::Airy => "AIRY",
                    };
                    ui.label(
                        RichText::new(density)
                            .size(7.0)
                            .strong()
                            .color(theme.muted),
                    );
                });
            });

            ui.add_space(7.0);
            ui.horizontal(|ui| {
                let sample_fill = match spec.button {
                    ButtonTreatment::Filled | ButtonTreatment::Block => theme.blue,
                    ButtonTreatment::Terminal => theme.extreme_bg,
                    ButtonTreatment::Beveled => theme.panel_hi,
                    _ => theme.background,
                };
                let sample_text = if matches!(
                    spec.button,
                    ButtonTreatment::Filled | ButtonTreatment::Block
                ) {
                    theme.accent_text(theme.blue)
                } else {
                    theme.text
                };
                let sample_stroke = if matches!(
                    spec.button,
                    ButtonTreatment::Flat | ButtonTreatment::TextOnly
                ) {
                    Stroke::NONE
                } else {
                    Stroke::new(spec.border_width.max(0.7), theme.border)
                };

                Frame::new()
                    .fill(surface_fill(theme, spec.surface))
                    .stroke(Stroke::new(spec.border_width, theme.border))
                    .corner_radius(CornerRadius::same(spec.panel_radius))
                    .inner_margin(Margin::same(spec.card_padding.min(8)))
                    .show(ui, |ui| {
                        ui.set_width((inner_width * 0.55).max(105.0));
                        ui.label(
                            RichText::new("Workspace")
                                .size(8.0)
                                .strong()
                                .color(theme.text),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new("Project · Rust")
                                .size(7.0)
                                .color(theme.muted),
                        );
                    });

                let button = egui::Button::new(
                    RichText::new("Action")
                        .size(8.0)
                        .strong()
                        .color(sample_text),
                )
                .fill(sample_fill)
                .stroke(sample_stroke)
                .corner_radius(CornerRadius::same(spec.control_radius))
                .min_size(Vec2::new(54.0, spec.button_height.min(30.0)));
                ui.add(button);
            });

            ui.add_space(7.0);
            ui.label(
                RichText::new(spec.description)
                    .size(8.0)
                    .color(theme.muted),
            );
        });

    ui.interact(response.response.rect, ui.scope_id().with(id), egui::Sense::click())
        .on_hover_text(format!("{} · {}", spec.name, spec.description))
        .clicked()
}

fn metric_card(ui:&mut egui::Ui,t:&ThemePalette,l:&str,v:&str,h:&str,a:Color32){let s=style_for_ui(ui);Frame::new().fill(surface_fill(t,s.surface)).stroke(Stroke::new(s.border_width,t.border)).corner_radius(CornerRadius::same(s.card_radius)).inner_margin(egui::Margin::same(s.card_padding)).show(ui,|ui|{ui.set_min_width(158.0);ui.label(RichText::new(l).size(10.0).strong().color(t.muted));ui.add_space(s.spacing_y.min(8.0));ui.label(RichText::new(v).text_style(egui::TextStyle::Name("projectatlas-metric".into())).strong().color(t.readable_accent(a,t.panel)));ui.label(RichText::new(h).size(8.5).color(t.muted));});}
fn language_bar(ui:&mut egui::Ui,t:&ThemePalette,l:&LanguageStat,p:f32,i:usize){let c=format!("{} project{}",l.projects_using,if l.projects_using==1{""}else{"s"});bar_row(ui,t,&l.name,&c,p,t.chart_color(i));}
fn simple_bar(ui:&mut egui::Ui,t:&ThemePalette,n:&str,v:usize,m:f32,i:usize){bar_row(ui,t,n,&format_number(v as u64),v as f32/m.max(1.0),t.chart_color(i));}
fn bar_row(ui:&mut egui::Ui,t:&ThemePalette,n:&str,v:&str,p:f32,c:Color32){ui.horizontal(|ui|{ui.set_width(ui.available_width());ui.vertical(|ui|{ui.horizontal(|ui|{ui.label(RichText::new(n).text_style(egui::TextStyle::Name("projectatlas-language".into())).strong().color(t.text));ui.with_layout(Layout::right_to_left(Align::Center),|ui|{ui.label(RichText::new(v).size(9.0).color(t.muted));});});ui.add(egui::ProgressBar::new(p.clamp(0.0,1.0)).fill(c).desired_height(7.0));});});ui.add_space(5.0);}
fn detail_row(ui:&mut egui::Ui,t:&ThemePalette,l:&str,v:&str){ui.horizontal(|ui|{ui.label(RichText::new(l).size(9.5).color(t.muted));ui.with_layout(Layout::right_to_left(Align::Center),|ui|{ui.label(RichText::new(v).size(9.5).color(t.text));});});ui.add_space(5.0);}
fn definition_card(ui:&mut egui::Ui,t:&ThemePalette,title:&str,b:&str,a:Color32){let s=style_for_ui(ui);Frame::new().fill(if s.surface==SurfaceTreatment::Outlined||s.surface==SurfaceTreatment::Minimal{t.background}else{t.panel_hi}).stroke(Stroke::new(s.border_width,t.border)).corner_radius(CornerRadius::same(s.card_radius)).inner_margin(egui::Margin::same(s.card_padding)).show(ui,|ui|{ui.label(RichText::new(title).size(9.0).strong().color(t.readable_accent(a,t.panel_hi)));ui.label(RichText::new(b).size(9.5).color(t.muted));});ui.add_space(s.spacing_y.min(8.0));}
fn tag(ui: &mut egui::Ui, label: &str, accent: Color32, theme: &ThemePalette) {
    let style = style_for_ui(ui);
    let foreground = theme.readable_tag_accent(accent);
    let fill_alpha = if style.density == crate::styles::Density::Compact { 18 } else { 25 };
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), fill_alpha))
        .stroke(Stroke::new(style.border_width, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 100)))
        .corner_radius(CornerRadius::same(style.control_radius))
        .inner_margin(egui::Margin::symmetric(style.button_padding_x.round() as i8, style.button_padding_y.round() as i8))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(9.0).strong().color(foreground));
        });
}
fn empty_hint(ui:&mut egui::Ui,t:&ThemePalette,m:&str){ui.label(RichText::new(m).size(10.0).color(t.muted).italics());}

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

pub fn configure_theme(ctx:&egui::Context,id:ThemeId){let t=theme_palette(id);let mut v=if t.is_dark{egui::Visuals::dark()}else{egui::Visuals::light()};v.dark_mode=t.is_dark;v.window_fill=t.panel;v.panel_fill=t.background;v.extreme_bg_color=t.extreme_bg;v.faint_bg_color=t.panel_hi;v.widgets.noninteractive.bg_fill=t.panel;v.widgets.noninteractive.bg_stroke=Stroke::new(1.0,t.border);v.widgets.noninteractive.fg_stroke=Stroke::new(1.0,t.text);v.widgets.inactive.bg_fill=t.panel_hi;v.widgets.inactive.bg_stroke=Stroke::new(1.0,t.border);v.widgets.inactive.fg_stroke=Stroke::new(1.0,t.muted);v.widgets.hovered.bg_fill=t.hover;v.widgets.hovered.bg_stroke=Stroke::new(1.0,t.blue);v.widgets.hovered.fg_stroke=Stroke::new(1.0,t.text);v.widgets.active.bg_fill=t.selection;v.widgets.active.bg_stroke=Stroke::new(1.0,t.blue);v.widgets.active.fg_stroke=Stroke::new(1.0,t.text);v.selection.bg_fill=t.selection;v.selection.stroke=Stroke::new(1.0,t.text);v.hyperlink_color=t.blue;v.warn_fg_color=t.amber;v.error_fg_color=t.red;ctx.set_visuals(v);ctx.global_style_mut(|s|{s.text_styles.insert(egui::TextStyle::Body,FontId::proportional(13.0));s.text_styles.insert(egui::TextStyle::Button,FontId::proportional(12.0));s.spacing.item_spacing=Vec2::new(8.0,7.0);});}

#[cfg(test)]
mod project_catalogue_tests {
    use super::*;

    #[test]
    fn appearance_gallery_uses_row_grid_columns_without_overflow() {
        assert_eq!(appearance_grid_columns(1_350.0, 250.0, 4), 4);
        assert_eq!(appearance_grid_columns(850.0, 250.0, 4), 3);
        assert_eq!(appearance_grid_columns(500.0, 250.0, 4), 1);
        assert_eq!(appearance_grid_columns(1_350.0, 330.0, 3), 3);
        assert_eq!(appearance_grid_columns(700.0, 330.0, 3), 2);
        assert_eq!(appearance_grid_columns(f32::NAN, 250.0, 4), 1);

        let width = appearance_grid_tile_width(1_350.0, 4, 10.0);
        assert!(width >= 250.0);
        assert!(width * 4.0 + 30.0 <= 1_350.0 + 0.1);
    }

    #[test]
    fn preview_tiles_keep_equal_outer_heights_across_style_padding_values() {
        let tile_height = 164.0;
        for id in StyleId::ALL {
            let padding = style_spec(id).card_padding as f32;
            let inner = card_inner_min_height(tile_height, padding);
            let outer = inner + padding * 2.0 + 2.0;
            assert!((outer - tile_height).abs() < 0.01);
        }

        let theme_tile_height = 116.0;
        for id in StyleId::ALL {
            let padding = style_spec(id).card_padding as f32;
            let inner = card_inner_min_height(theme_tile_height, padding);
            let outer = inner + padding * 2.0 + 2.0;
            assert!((outer - theme_tile_height).abs() < 0.01);
        }
    }

    #[test]
    fn theme_filters_partition_the_25_theme_catalogue() {
        let dark = ThemeId::ALL.iter().filter(|id| {
            ThemeFilter::Dark.matches(**id, &theme_palette(**id))
        }).count();
        let light = ThemeId::ALL.iter().filter(|id| {
            ThemeFilter::Light.matches(**id, &theme_palette(**id))
        }).count();
        let high_contrast = ThemeId::ALL.iter().filter(|id| {
            ThemeFilter::HighContrast.matches(**id, &theme_palette(**id))
        }).count();

        let all = ThemeId::ALL.iter().filter(|id| {
            ThemeFilter::All.matches(**id, &theme_palette(**id))
        }).count();

        assert_eq!(all, 25);
        assert_eq!(dark, 16);
        assert_eq!(light, 9);
        assert_eq!(high_contrast, 2);
    }

    #[test]
    fn style_filters_cover_all_density_groups() {
        let total = StyleId::ALL.len();
        let compact = StyleId::ALL.iter().filter(|id| {
            StyleFilter::Compact.matches(style_spec(**id).density)
        }).count();
        let balanced = StyleId::ALL.iter().filter(|id| {
            StyleFilter::Balanced.matches(style_spec(**id).density)
        }).count();
        let airy = StyleId::ALL.iter().filter(|id| {
            StyleFilter::Airy.matches(style_spec(**id).density)
        }).count();

        assert_eq!(total, 25);
        assert_eq!(compact + balanced + airy, total);
        assert!(compact > 0 && balanced > 0 && airy > 0);
    }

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

