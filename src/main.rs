#[cfg(not(target_os = "android"))]
fn main() -> Result<(), eframe::Error> {
    ngal_gui::desktop_main()
}

#[cfg(target_os = "android")]
fn main() {}
