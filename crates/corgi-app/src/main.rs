#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod components;
mod state;
mod stickers;
mod views;

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../../assets/stickers/corgi_avatar.png");
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Loafy")
        .with_min_inner_size([900.0, 600.0])
        .with_maximized(true);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        depth_buffer: 0,
        stencil_buffer: 0,
        multisampling: 0,
        dithering: false,
        ..Default::default()
    };

    eframe::run_native(
        "Loafy",
        options,
        Box::new(|cc| Ok(Box::new(app::CorgiApp::new(cc)))),
    )
}
