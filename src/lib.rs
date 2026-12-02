pub mod engine;
mod browser;
pub use browser::Browser;
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info));
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    if let Err(e) = eframe::run_native("Rowser", options, Box::new(|_| Ok(Box::new(Browser::new())))) {
        log::error!("Browser startup failed: {e}");
    }
}
