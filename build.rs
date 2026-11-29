// build.rs - CEF DLL copy and Windows resource
fn main() {
    // CEF DLL copy
    if let Err(e) = cef_dll_sys::build::copy_cef_dlls() {
        eprintln!("Warning: Failed to copy CEF DLLs: {}", e);
    }

    // Windows resource
    #[cfg(target_os = "windows")]
    {
        if let Err(e) = winres::WindowsResource::new()
            .set_icon("assets/logo.ico")
            .set("FileDescription", "RapidBot - PixelPlace.io Automation")
            .set("ProductName", "RapidBot")
            .set("FileVersion", "0.1.0.0")
            .compile()
        {
            eprintln!("Warning: Failed to compile Windows resource: {}", e);
        }
    }
}