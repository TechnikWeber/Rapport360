// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "linux")]
    appimage_rendering();
    rapport360_app_lib::run();
}

/// The AppImage carries the WebKitGTK of its build system (Ubuntu 22.04), whose GPU rendering
/// (Skia) crashes or freezes with newer Mesa drivers on the host. The AppImage therefore draws
/// with the CPU, which is plenty for a logbook; the deb and rpm packages use the system's
/// WebKitGTK and keep the GPU. Setting a variable yourself still wins.
#[cfg(target_os = "linux")]
fn appimage_rendering() {
    if std::env::var_os("APPIMAGE").is_none() {
        return;
    }
    for (key, value) in [
        ("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1"),
        ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
    ] {
        if std::env::var_os(key).is_none() {
            // SAFETY: called first thing in main, before any other thread exists.
            unsafe { std::env::set_var(key, value) };
        }
    }
}
