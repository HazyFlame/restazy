use std::{env, error::Error, ffi::OsStr};

const WINDOWS_ICON: &str = "assets/app-icon/windows/restazy.ico";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={WINDOWS_ICON}");

    if env::var_os("CARGO_CFG_TARGET_OS").as_deref() == Some(OsStr::new("windows")) {
        // Windows shows `FileDescription` as the application name in Task Manager,
        // file properties, and shell dialogs. The crate is still named
        // `restazy-desktop`, so the product name has to be set explicitly or the
        // crate name leaks into the user interface.
        winresource::WindowsResource::new()
            .set_icon(WINDOWS_ICON)
            .set("FileDescription", "restazy")
            .set("ProductName", "restazy")
            .set("InternalName", "restazy")
            .set("OriginalFilename", "restazy.exe")
            .compile()?;
    }

    Ok(())
}
