mod audio;
mod dsp;
mod pedais;
mod rack;
mod ui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 860.0])
            .with_min_inner_size([980.0, 640.0])
            .with_title("musicfx"),
        ..Default::default()
    };
    eframe::run_native(
        "musicfx",
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(cc)))),
    )
}
