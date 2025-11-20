use snowflake_editor::ui::EditorApp;

fn main() -> eframe::Result<()> {
    // Add <()> generic parameter
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_title("Snowflake Editor")
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "Snowflake Editor",
        options,
        Box::new(|cc| Box::new(EditorApp::new(cc))),
    )
}
