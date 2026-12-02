#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    eframe::run_native("Rowser", eframe::NativeOptions::default(), Box::new(|_| Ok(Box::new(rowser::Browser::new()))))
}
#[cfg(target_os = "android")]
fn main() {}
