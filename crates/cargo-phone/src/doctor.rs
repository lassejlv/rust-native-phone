use crate::{android, ios, shell};

/// Say what works for each platform and how to fix what doesn't.
pub(crate) fn report() {
    match shell::read(shell::command("rustc", ["--version"]).env("RUSTUP_AUTO_INSTALL", "0")) {
        Ok(version) => println!("rust     ok   {version}"),
        Err(error) => println!("rust     --   {error:#}"),
    }
    ios::report();
    match android::Toolchain::find() {
        Ok(tools) => {
            println!("android  ok   SDK {}", tools.sdk.display());
            println!("android  ok   NDK {}", tools.ndk.display());
            println!("android  ok   Java {}", tools.java.display());
        }
        Err(error) => println!("android  --   {error:#}"),
    }
}

pub(crate) fn print_devices() {
    if let Ok(xcode) = ios::Xcode::find() {
        ios::print_devices(&xcode);
    }
    if let Ok(tools) = android::Toolchain::find() {
        android::print_devices(&tools);
    }
}
