mod app;
mod models;
mod scanner;
mod release_info;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("ProjectAtlas · Development Observatory")
            .with_inner_size([1480.0, 940.0])
            .with_min_inner_size([1080.0, 720.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "ProjectAtlas · Development Observatory",
        options,
        Box::new(|creation_context| {
            app::configure_theme(&creation_context.egui_ctx);
            Ok(Box::new(app::ProjectAtlasApp::new()))
        }),
    )
}
