use crate::{android, ios, shell};

/// Say what works for each platform and how to fix what doesn't.
pub(crate) fn report() {
    match shell::read(&mut shell::command("rustc", ["--version"])) {
        Ok(version) => println!("rust     ok   {version}"),
        Err(error) => println!("rust     --   {error:#}"),
    }
    match ios::Xcode::find() {
        Ok(xcode) => {
            let sdk = xcode.sdk_version().unwrap_or_default();
            println!("ios      ok   iOS {sdk} SDK");
            let simulators = xcode.simulators().unwrap_or_default().len();
            if simulators == 0 {
                println!("ios      --   no simulators; run `xcodebuild -downloadPlatform iOS`");
            } else {
                println!("ios      ok   {simulators} simulators");
            }
        }
        Err(error) => println!("ios      --   {error:#}"),
    }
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
