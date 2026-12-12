use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleId {
    NeoBrutalist, SwissGrid, Editorial, IndustrialPanel, SoftModular,
    SharpUtility, CompactCommand, TechnicalBlueprint, InstrumentDeck, ClassicDesktop,
    TerminalMatrix, ModularCards, DataTable, ControlRoom, OutlineMinimal,
    TactileButtons, LedgerForm, BentoBlocks, HeavyFrame, ToolbarCluster,
    GridNotebook, RetroWorkbench, QuietMinimal, HighDensityOps, CommandRail,
}

impl StyleId {
    pub const ALL: [Self; 25] = [
        Self::NeoBrutalist, Self::SwissGrid, Self::Editorial, Self::IndustrialPanel, Self::SoftModular,
        Self::SharpUtility, Self::CompactCommand, Self::TechnicalBlueprint, Self::InstrumentDeck, Self::ClassicDesktop,
        Self::TerminalMatrix, Self::ModularCards, Self::DataTable, Self::ControlRoom, Self::OutlineMinimal,
        Self::TactileButtons, Self::LedgerForm, Self::BentoBlocks, Self::HeavyFrame, Self::ToolbarCluster,
        Self::GridNotebook, Self::RetroWorkbench, Self::QuietMinimal, Self::HighDensityOps, Self::CommandRail,
    ];
}

impl Default for StyleId {
    fn default() -> Self { Self::ClassicDesktop }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SurfaceTreatment { Framed, Outlined, Inset, Raised, Segmented, Grid, Ledger, Minimal, Rail, Block }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonTreatment { Filled, Outlined, Flat, Block, Beveled, Segmented, Underline, TextOnly, Terminal }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Density { Compact, Balanced, Airy }

#[derive(Debug, Clone, Copy)]
pub struct StyleSpec {
    pub id: StyleId,
    pub name: &'static str,
    pub description: &'static str,
    pub panel_radius: u8,
    pub card_radius: u8,
    pub control_radius: u8,
    pub border_width: f32,
    pub panel_padding: i8,
    pub card_padding: i8,
    pub button_padding_x: f32,
    pub button_padding_y: f32,
    pub spacing_x: f32,
    pub spacing_y: f32,
    pub button_height: f32,
    pub row_height: f32,
    pub surface: SurfaceTreatment,
    pub button: ButtonTreatment,
    pub density: Density,
    pub accent_rail: bool,
    pub strong_separators: bool,
}

const STYLES: [StyleSpec; 25] = [
    StyleSpec { id: StyleId::NeoBrutalist, name: "Neo-Brutalist", description: "Square block geometry, oversized borders and assertive, clearly separated control surfaces.", panel_radius: 0, card_radius: 0, control_radius: 0, border_width: 3.0, panel_padding: 13, card_padding: 10, button_padding_x: 16.0, button_padding_y: 10.0, spacing_x: 10.0, spacing_y: 10.0, button_height: 44.0, row_height: 38.0, surface: SurfaceTreatment::Block, button: ButtonTreatment::Block, density: Density::Balanced, accent_rail: false, strong_separators: true },
    StyleSpec { id: StyleId::SwissGrid, name: "Swiss Grid", description: "Strict alignment, disciplined modular spacing, fine rules and measured component proportions.", panel_radius: 4, card_radius: 4, control_radius: 4, border_width: 1.0, panel_padding: 16, card_padding: 11, button_padding_x: 14.0, button_padding_y: 8.0, spacing_x: 12.0, spacing_y: 10.0, button_height: 36.0, row_height: 34.0, surface: SurfaceTreatment::Grid, button: ButtonTreatment::Outlined, density: Density::Balanced, accent_rail: false, strong_separators: true },
    StyleSpec { id: StyleId::Editorial, name: "Editorial", description: "Generous margins, deliberate content groupings and pronounced separation between headline and supporting information.", panel_radius: 2, card_radius: 8, control_radius: 2, border_width: 0.8, panel_padding: 24, card_padding: 18, button_padding_x: 18.0, button_padding_y: 10.0, spacing_x: 16.0, spacing_y: 15.0, button_height: 42.0, row_height: 38.0, surface: SurfaceTreatment::Minimal, button: ButtonTreatment::TextOnly, density: Density::Airy, accent_rail: false, strong_separators: false },
    StyleSpec { id: StyleId::IndustrialPanel, name: "Industrial Panel", description: "Reinforced frames, utility rails, robust section housings and functional control groupings.", panel_radius: 2, card_radius: 2, control_radius: 2, border_width: 2.5, panel_padding: 14, card_padding: 10, button_padding_x: 14.0, button_padding_y: 9.0, spacing_x: 9.0, spacing_y: 10.0, button_height: 42.0, row_height: 38.0, surface: SurfaceTreatment::Rail, button: ButtonTreatment::Block, density: Density::Balanced, accent_rail: true, strong_separators: true },
    StyleSpec { id: StyleId::SoftModular, name: "Soft Modular", description: "Rounded component families, comfortable touch targets and spacious but fully opaque surface groups.", panel_radius: 16, card_radius: 13, control_radius: 12, border_width: 0.8, panel_padding: 20, card_padding: 14, button_padding_x: 16.0, button_padding_y: 10.0, spacing_x: 13.0, spacing_y: 13.0, button_height: 42.0, row_height: 40.0, surface: SurfaceTreatment::Raised, button: ButtonTreatment::Filled, density: Density::Airy, accent_rail: false, strong_separators: false },
    StyleSpec { id: StyleId::SharpUtility, name: "Sharp Utility", description: "Unrounded utility geometry, restrained outlines and tightly controlled component footprints.", panel_radius: 0, card_radius: 0, control_radius: 0, border_width: 1.0, panel_padding: 12, card_padding: 8, button_padding_x: 12.0, button_padding_y: 6.0, spacing_x: 7.0, spacing_y: 6.0, button_height: 32.0, row_height: 30.0, surface: SurfaceTreatment::Outlined, button: ButtonTreatment::Flat, density: Density::Compact, accent_rail: false, strong_separators: false },
    StyleSpec { id: StyleId::CompactCommand, name: "Compact Command", description: "Dense command-oriented layouts, short controls and compressed vertical rhythm for frequent operation.", panel_radius: 2, card_radius: 2, control_radius: 2, border_width: 1.0, panel_padding: 9, card_padding: 7, button_padding_x: 10.0, button_padding_y: 5.0, spacing_x: 6.0, spacing_y: 5.0, button_height: 30.0, row_height: 28.0, surface: SurfaceTreatment::Inset, button: ButtonTreatment::Terminal, density: Density::Compact, accent_rail: false, strong_separators: true },
    StyleSpec { id: StyleId::TechnicalBlueprint, name: "Technical Blueprint", description: "Precisely outlined modules, grid references, annotation-like labels and technical subdivisions.", panel_radius: 1, card_radius: 1, control_radius: 1, border_width: 1.5, panel_padding: 14, card_padding: 10, button_padding_x: 12.0, button_padding_y: 7.0, spacing_x: 10.0, spacing_y: 8.0, button_height: 36.0, row_height: 32.0, surface: SurfaceTreatment::Grid, button: ButtonTreatment::Outlined, density: Density::Balanced, accent_rail: false, strong_separators: true },
    StyleSpec { id: StyleId::InstrumentDeck, name: "Instrument Deck", description: "Segmented control bays, inset readouts, meter housings and dedicated status strips.", panel_radius: 4, card_radius: 3, control_radius: 3, border_width: 1.8, panel_padding: 12, card_padding: 9, button_padding_x: 12.0, button_padding_y: 8.0, spacing_x: 8.0, spacing_y: 8.0, button_height: 38.0, row_height: 36.0, surface: SurfaceTreatment::Segmented, button: ButtonTreatment::Segmented, density: Density::Compact, accent_rail: true, strong_separators: true },
    StyleSpec { id: StyleId::ClassicDesktop, name: "Classic Desktop", description: "Familiar desktop-software conventions, framed panes, conventional controls and practical proportions.", panel_radius: 6, card_radius: 4, control_radius: 4, border_width: 1.0, panel_padding: 14, card_padding: 10, button_padding_x: 14.0, button_padding_y: 7.0, spacing_x: 8.0, spacing_y: 7.0, button_height: 34.0, row_height: 32.0, surface: SurfaceTreatment::Framed, button: ButtonTreatment::Beveled, density: Density::Balanced, accent_rail: false, strong_separators: false },
    StyleSpec { id: StyleId::TerminalMatrix, name: "Terminal Matrix", description: "Rectangular status bands, compact command rows and strongly separated text-led control regions.", panel_radius: 0, card_radius: 0, control_radius: 0, border_width: 1.0, panel_padding: 12, card_padding: 8, button_padding_x: 11.0, button_padding_y: 6.0, spacing_x: 7.0, spacing_y: 5.0, button_height: 32.0, row_height: 30.0, surface: SurfaceTreatment::Ledger, button: ButtonTreatment::Terminal, density: Density::Compact, accent_rail: true, strong_separators: true },
    StyleSpec { id: StyleId::ModularCards, name: "Modular Cards", description: "Consistent self-contained cards, clear nesting and repeatable padding across related information groups.", panel_radius: 10, card_radius: 8, control_radius: 8, border_width: 1.0, panel_padding: 16, card_padding: 12, button_padding_x: 14.0, button_padding_y: 8.0, spacing_x: 10.0, spacing_y: 10.0, button_height: 38.0, row_height: 36.0, surface: SurfaceTreatment::Raised, button: ButtonTreatment::Filled, density: Density::Balanced, accent_rail: false, strong_separators: false },
    StyleSpec { id: StyleId::DataTable, name: "Data Table", description: "Row-first information structure, hairline separators, minimal card framing and compact record controls.", panel_radius: 0, card_radius: 2, control_radius: 2, border_width: 0.8, panel_padding: 10, card_padding: 6, button_padding_x: 10.0, button_padding_y: 5.0, spacing_x: 6.0, spacing_y: 4.0, button_height: 30.0, row_height: 27.0, surface: SurfaceTreatment::Ledger, button: ButtonTreatment::Flat, density: Density::Compact, accent_rail: false, strong_separators: true },
    StyleSpec { id: StyleId::ControlRoom, name: "Control Room", description: "Command-centre groupings, high-visibility action clusters and separated status and readout bays.", panel_radius: 3, card_radius: 2, control_radius: 2, border_width: 2.0, panel_padding: 15, card_padding: 10, button_padding_x: 13.0, button_padding_y: 7.0, spacing_x: 10.0, spacing_y: 7.0, button_height: 38.0, row_height: 34.0, surface: SurfaceTreatment::Rail, button: ButtonTreatment::Segmented, density: Density::Compact, accent_rail: true, strong_separators: true },
    StyleSpec { id: StyleId::OutlineMinimal, name: "Outline Minimal", description: "Unfilled panel surfaces, fine boundary lines and clearly separated controls with almost no ornament.", panel_radius: 0, card_radius: 0, control_radius: 0, border_width: 1.0, panel_padding: 18, card_padding: 12, button_padding_x: 14.0, button_padding_y: 8.0, spacing_x: 12.0, spacing_y: 10.0, button_height: 36.0, row_height: 34.0, surface: SurfaceTreatment::Outlined, button: ButtonTreatment::Outlined, density: Density::Airy, accent_rail: false, strong_separators: false },
    StyleSpec { id: StyleId::TactileButtons, name: "Tactile Buttons", description: "Large deliberate hit areas, bevel-like control edges and obvious pressed, active and inactive states.", panel_radius: 8, card_radius: 6, control_radius: 6, border_width: 2.0, panel_padding: 15, card_padding: 11, button_padding_x: 18.0, button_padding_y: 11.0, spacing_x: 10.0, spacing_y: 9.0, button_height: 44.0, row_height: 42.0, surface: SurfaceTreatment::Raised, button: ButtonTreatment::Beveled, density: Density::Balanced, accent_rail: false, strong_separators: false },
    StyleSpec { id: StyleId::LedgerForm, name: "Ledger Form", description: "Document-like form rows, underlined input emphasis and orderly field-to-value alignment.", panel_radius: 2, card_radius: 2, control_radius: 2, border_width: 0.8, panel_padding: 16, card_padding: 10, button_padding_x: 12.0, button_padding_y: 7.0, spacing_x: 8.0, spacing_y: 8.0, button_height: 34.0, row_height: 34.0, surface: SurfaceTreatment::Ledger, button: ButtonTreatment::Underline, density: Density::Balanced, accent_rail: false, strong_separators: true },
    StyleSpec { id: StyleId::BentoBlocks, name: "Bento Blocks", description: "A bold block-based composition with varied module scale and clearly differentiated content zones.", panel_radius: 12, card_radius: 10, control_radius: 8, border_width: 1.2, panel_padding: 18, card_padding: 12, button_padding_x: 14.0, button_padding_y: 9.0, spacing_x: 12.0, spacing_y: 12.0, button_height: 40.0, row_height: 38.0, surface: SurfaceTreatment::Block, button: ButtonTreatment::Block, density: Density::Airy, accent_rail: false, strong_separators: true },
    StyleSpec { id: StyleId::HeavyFrame, name: "Heavy Frame", description: "Thick outer boundaries, recessed inner regions and unmistakable separation of interface sections.", panel_radius: 0, card_radius: 0, control_radius: 0, border_width: 3.5, panel_padding: 16, card_padding: 11, button_padding_x: 14.0, button_padding_y: 8.0, spacing_x: 10.0, spacing_y: 8.0, button_height: 40.0, row_height: 36.0, surface: SurfaceTreatment::Block, button: ButtonTreatment::Block, density: Density::Balanced, accent_rail: true, strong_separators: true },
    StyleSpec { id: StyleId::ToolbarCluster, name: "Toolbar Cluster", description: "Compact grouped actions, segmented tool strips and consistent spacing between operational controls.", panel_radius: 4, card_radius: 4, control_radius: 4, border_width: 1.2, panel_padding: 12, card_padding: 9, button_padding_x: 10.0, button_padding_y: 6.0, spacing_x: 8.0, spacing_y: 6.0, button_height: 32.0, row_height: 30.0, surface: SurfaceTreatment::Segmented, button: ButtonTreatment::Segmented, density: Density::Compact, accent_rail: false, strong_separators: false },
    StyleSpec { id: StyleId::GridNotebook, name: "Grid Notebook", description: "Notebook-like modules, aligned reading rows and fine grid-inspired separators for structured detail.", panel_radius: 2, card_radius: 2, control_radius: 2, border_width: 1.0, panel_padding: 14, card_padding: 9, button_padding_x: 12.0, button_padding_y: 8.0, spacing_x: 7.0, spacing_y: 8.0, button_height: 34.0, row_height: 30.0, surface: SurfaceTreatment::Grid, button: ButtonTreatment::Outlined, density: Density::Balanced, accent_rail: false, strong_separators: true },
    StyleSpec { id: StyleId::RetroWorkbench, name: "Retro Workbench", description: "Chunky squared housings, prominent control edges and deliberate old-school desktop proportions.", panel_radius: 1, card_radius: 1, control_radius: 1, border_width: 2.5, panel_padding: 11, card_padding: 8, button_padding_x: 12.0, button_padding_y: 7.0, spacing_x: 7.0, spacing_y: 6.0, button_height: 36.0, row_height: 32.0, surface: SurfaceTreatment::Block, button: ButtonTreatment::Beveled, density: Density::Compact, accent_rail: false, strong_separators: true },
    StyleSpec { id: StyleId::QuietMinimal, name: "Quiet Minimal", description: "Large breathing spaces, almost invisible framing and hierarchy carried mainly by alignment.", panel_radius: 6, card_radius: 8, control_radius: 6, border_width: 0.5, panel_padding: 22, card_padding: 16, button_padding_x: 14.0, button_padding_y: 8.0, spacing_x: 14.0, spacing_y: 13.0, button_height: 40.0, row_height: 38.0, surface: SurfaceTreatment::Minimal, button: ButtonTreatment::TextOnly, density: Density::Airy, accent_rail: false, strong_separators: false },
    StyleSpec { id: StyleId::HighDensityOps, name: "High-Density Ops", description: "Maximum useful information per screen, compressed rows and slim, high-frequency operational controls.", panel_radius: 0, card_radius: 0, control_radius: 0, border_width: 1.2, panel_padding: 8, card_padding: 6, button_padding_x: 9.0, button_padding_y: 4.0, spacing_x: 5.0, spacing_y: 4.0, button_height: 28.0, row_height: 26.0, surface: SurfaceTreatment::Ledger, button: ButtonTreatment::Flat, density: Density::Compact, accent_rail: true, strong_separators: true },
    StyleSpec { id: StyleId::CommandRail, name: "Command Rail", description: "Narrow action rails, vertical section markers and compact segmented navigation and operation groups.", panel_radius: 2, card_radius: 2, control_radius: 2, border_width: 1.8, panel_padding: 13, card_padding: 8, button_padding_x: 12.0, button_padding_y: 6.0, spacing_x: 7.0, spacing_y: 7.0, button_height: 34.0, row_height: 32.0, surface: SurfaceTreatment::Rail, button: ButtonTreatment::Segmented, density: Density::Compact, accent_rail: true, strong_separators: true },
];

pub fn style_spec(id: StyleId) -> StyleSpec {
    STYLES.iter().copied().find(|style| style.id == id).unwrap_or(STYLES[9])
}

pub fn style_for_ui(ui: &egui::Ui) -> StyleSpec {
    let id = ui.ctx().data(|data| data.get_temp::<StyleId>(egui::Id::new("projectatlas-component-style"))).unwrap_or_default();
    style_spec(id)
}

pub fn configure_style(ctx: &egui::Context, id: StyleId) {
    let spec = style_spec(id);
    let radius = CornerRadius::same(spec.control_radius);
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("projectatlas-component-style"), id));
    ctx.global_style_mut(|style| {
        // Preserve the active theme's semantic colours while changing the construction
        // of controls. Each button family uses the selected theme's existing surfaces.
        let base_fill = style.visuals.widgets.inactive.bg_fill;
        let hover_fill = style.visuals.widgets.hovered.bg_fill;
        let active_fill = style.visuals.widgets.active.bg_fill;
        let surface_fill = style.visuals.widgets.noninteractive.bg_fill;
        let extreme_fill = style.visuals.extreme_bg_color;
        let base_stroke = style.visuals.widgets.inactive.bg_stroke.color;
        let base_foreground_width = style.visuals.widgets.inactive.fg_stroke.width;
        match spec.button {
            ButtonTreatment::Filled => {
                style.visuals.widgets.inactive.bg_fill = base_fill;
            }
            ButtonTreatment::Outlined => {
                style.visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                style.visuals.widgets.hovered.bg_fill = hover_fill;
            }
            ButtonTreatment::Flat => {
                style.visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                style.visuals.widgets.hovered.bg_fill = hover_fill;
                style.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                style.visuals.widgets.active.bg_fill = active_fill;
                style.visuals.widgets.active.bg_stroke = Stroke::NONE;
            }
            ButtonTreatment::TextOnly => {
                style.visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                style.visuals.widgets.hovered.bg_fill = Color32::TRANSPARENT;
                style.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                style.visuals.widgets.hovered.fg_stroke.width = base_foreground_width + 0.35;
                style.visuals.widgets.active.bg_fill = Color32::TRANSPARENT;
                style.visuals.widgets.active.bg_stroke = Stroke::NONE;
            }
            ButtonTreatment::Block => {
                style.visuals.widgets.inactive.bg_fill = base_fill;
            }
            ButtonTreatment::Beveled => {
                style.visuals.widgets.inactive.bg_fill = base_fill;
                style.visuals.widgets.hovered.bg_fill = surface_fill;
            }
            ButtonTreatment::Segmented => {
                style.visuals.widgets.inactive.bg_fill = surface_fill;
                style.visuals.widgets.active.bg_fill = active_fill;
                style.visuals.widgets.open.bg_fill = active_fill;
            }
            ButtonTreatment::Underline => {
                style.visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                style.visuals.widgets.inactive.bg_stroke = Stroke::new(spec.border_width.max(0.8), base_stroke);
                style.visuals.widgets.hovered.bg_fill = hover_fill;
            }
            ButtonTreatment::Terminal => {
                style.visuals.widgets.inactive.bg_fill = extreme_fill;
            }
        }
        let button_border = match spec.button {
            ButtonTreatment::Filled => spec.border_width.max(0.7),
            ButtonTreatment::Outlined => spec.border_width.max(1.2),
            ButtonTreatment::Flat | ButtonTreatment::TextOnly => 0.0,
            ButtonTreatment::Block => spec.border_width.max(2.0),
            ButtonTreatment::Beveled => spec.border_width.max(1.8),
            ButtonTreatment::Segmented => spec.border_width.max(1.0),
            ButtonTreatment::Underline => spec.border_width.max(0.8),
            ButtonTreatment::Terminal => spec.border_width.max(1.4),
        };
        style.visuals.widgets.inactive.bg_stroke.width = button_border;
        style.visuals.widgets.hovered.bg_stroke.width = (button_border + 0.5).max(0.8);
        style.visuals.widgets.active.bg_stroke.width = button_border + 0.8;
        style.visuals.widgets.open.bg_stroke.width = button_border;
        style.spacing.item_spacing = Vec2::new(spec.spacing_x, spec.spacing_y);
        style.spacing.button_padding = Vec2::new(spec.button_padding_x, spec.button_padding_y);
        style.spacing.interact_size = Vec2::new(40.0, spec.row_height);
        style.spacing.window_margin = Margin::same(spec.panel_padding);
        style.visuals.widgets.noninteractive.corner_radius = radius;
        let control_radius = match spec.button {
            ButtonTreatment::Block | ButtonTreatment::Terminal | ButtonTreatment::Underline => CornerRadius::same(0),
            _ => radius,
        };
        style.visuals.widgets.inactive.corner_radius = control_radius;
        style.visuals.widgets.hovered.corner_radius = control_radius;
        style.visuals.widgets.active.corner_radius = control_radius;
        style.visuals.widgets.open.corner_radius = control_radius;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn style_catalogue_has_25_unique_and_described_styles() {
        assert_eq!(StyleId::ALL.len(), 25);
        let names: HashSet<&str> = StyleId::ALL.iter().map(|id| style_spec(*id).name).collect();
        assert_eq!(names.len(), 25);
        for id in StyleId::ALL { assert!(!style_spec(id).description.trim().is_empty()); }
    }

    #[test]
    fn style_structural_signatures_are_all_distinct() {
        let signatures: HashSet<String> = StyleId::ALL.iter().map(|id| {
            let style = style_spec(*id);
            [
                style.panel_radius.to_string(),
                style.card_radius.to_string(),
                style.control_radius.to_string(),
                style.border_width.to_bits().to_string(),
                style.panel_padding.to_string(),
                style.card_padding.to_string(),
                style.button_padding_x.to_bits().to_string(),
                style.button_padding_y.to_bits().to_string(),
                style.spacing_x.to_bits().to_string(),
                style.spacing_y.to_bits().to_string(),
                style.button_height.to_bits().to_string(),
                style.row_height.to_bits().to_string(),
                format!("{:?}", style.surface),
                format!("{:?}", style.button),
                format!("{:?}", style.density),
                style.accent_rail.to_string(),
                style.strong_separators.to_string(),
            ].join("|")
        }).collect();
        assert_eq!(signatures.len(), 25);
    }

    #[test]
    fn style_identifiers_round_trip_in_json() {
        for id in StyleId::ALL {
            let encoded = serde_json::to_string(&id).unwrap();
            assert_eq!(serde_json::from_str::<StyleId>(&encoded).unwrap(), id);
        }
    }

    #[test]
    fn all_button_and_surface_constructions_are_represented() {
        let buttons = StyleId::ALL.iter().map(|id| style_spec(*id).button).collect::<HashSet<_>>();
        let surfaces = StyleId::ALL.iter().map(|id| style_spec(*id).surface).collect::<HashSet<_>>();
        assert_eq!(buttons.len(), 9);
        assert_eq!(surfaces.len(), 10);
    }

    #[test]
    fn default_style_keeps_a_conventional_desktop_layout() {
        assert_eq!(StyleId::default(), StyleId::ClassicDesktop);
    }
}
