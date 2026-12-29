mod radios;

use std::{
    collections::BTreeMap,
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

use anyhow::{Context, Result};

use crate::{
    BuildArgs,
    config::{Android, Signing},
    icon::AppIcon,
    project::{Project, add_target},
    shell,
};

const WRAPPER_JAR: &[u8] = include_bytes!("../templates/android/gradle-wrapper.jar");
const ACTIVITY: &str = "dev.rustnative.phone.PhoneActivity";

/// The Android SDK, NDK and JDK on this computer.
#[derive(Debug)]
pub(crate) struct Toolchain {
    pub sdk: PathBuf,
    pub ndk: PathBuf,
    pub java: PathBuf,
}

/// A kind of processor and what each tool calls it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Abi {
    android: &'static str,
    rust: &'static str,
    clang: &'static str,
}

const ABIS: [Abi; 3] = [
    Abi {
        android: "arm64-v8a",
        rust: "aarch64-linux-android",
        clang: "aarch64-linux-android",
    },
    Abi {
        android: "x86_64",
        rust: "x86_64-linux-android",
        clang: "x86_64-linux-android",
    },
    Abi {
        android: "armeabi-v7a",
        rust: "armv7-linux-androideabi",
        clang: "armv7a-linux-androideabi",
    },
];

impl Toolchain {
    pub(crate) fn find() -> Result<Self> {
        let home = env::home_dir().unwrap_or_default();
        let sdk = ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
            .iter()
            .filter_map(env::var_os)
            .map(PathBuf::from)
            .chain([
                home.join("Library/Android/sdk"),
                home.join("Android/Sdk"),
                home.join("AppData/Local/Android/Sdk"),
            ])
            .find(|path| path.is_dir())
            .context(
                "the Android SDK isn't installed; get it with Android Studio or set ANDROID_HOME",
            )?;
        let ndk = env::var_os("ANDROID_NDK_HOME")
            .map(PathBuf::from)
            .or_else(|| newest(&sdk.join("ndk")))
            .context("the Android NDK isn't installed; add \"NDK (Side by side)\" in Android Studio's SDK Manager")?;
        let java = env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .into_iter()
            .chain([
                PathBuf::from("/Applications/Android Studio.app/Contents/jbr/Contents/Home"),
                home.join("Applications/Android Studio.app/Contents/jbr/Contents/Home"),
                PathBuf::from("/opt/android-studio/jbr"),
            ])
            .map(|folder| folder.join("bin/java"))
            .find(|java| java.is_file())
            .or_else(|| {
                shell::read(&mut shell::command("java", ["-version"]))
                    .is_ok()
                    .then(|| "java".into())
            })
            .context("Java isn't installed; Android Studio includes it, or install JDK 17 or later and set JAVA_HOME")?;
        Ok(Self { sdk, ndk, java })
    }

    fn adb(&self) -> Command {
        let bundled = self.sdk.join("platform-tools/adb");
        Command::new(if bundled.is_file() {
            bundled
        } else {
            "adb".into()
        })
    }

    /// Ids of connected phones and running emulators.
    pub(crate) fn devices(&self) -> Vec<String> {
        let list = shell::read(self.adb().arg("devices")).unwrap_or_default();
        parse_devices(&list)
    }

    fn clang(&self, abi: Abi, min_sdk: u32) -> Result<PathBuf> {
        let bin = newest(&self.ndk.join("toolchains/llvm/prebuilt"))
            .context("the NDK has no compiler for this computer")?
            .join("bin");
        let suffix = if cfg!(windows) { ".cmd" } else { "" };
        Ok(bin.join(format!("{}{min_sdk}-clang{suffix}", abi.clang)))
    }
}

fn parse_devices(list: &str) -> Vec<String> {
    list.lines()
        .skip(1)
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, state)| state.trim() == "device")
        .map(|(id, _)| id.to_owned())
        .collect()
}

/// The folder whose name is the highest version number.
fn newest(folder: &Path) -> Option<PathBuf> {
    let version = |path: &PathBuf| -> Vec<u64> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name.split('.')
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .max_by_key(version)
}

/// Build an APK, or a bundle for Google Play, and return its path.
pub(crate) fn build(project: &Project, args: &BuildArgs, bundle: bool) -> Result<PathBuf> {
    package(project, args, bundle, &ABIS[..2])
}

fn package(project: &Project, args: &BuildArgs, bundle: bool, abis: &[Abi]) -> Result<PathBuf> {
    let tools = Toolchain::find()?;
    let gradle = project.output("android").join(&project.package);
    let libraries = gradle.join("app/src/main/jniLibs");
    if libraries.exists() {
        fs::remove_dir_all(&libraries)?;
    }
    for abi in abis {
        let library = compile(project, args, &tools, *abi)?;
        let folder = libraries.join(abi.android);
        fs::create_dir_all(&folder)?;
        let strip = tools
            .clang(*abi, project.config.android.min_sdk)?
            .with_file_name("llvm-strip");
        let mut strip = shell::command(strip, ["--strip-debug", "-o"]);
        shell::read(strip.arg(folder.join("libapp.so")).arg(&library))?;
    }
    write_project(project, &tools, &gradle, abis)?;

    let (task, folder, kind) = match (bundle, args.release) {
        (false, false) => ("assembleDebug", "apk/debug", "apk"),
        (false, true) => ("assembleRelease", "apk/release", "apk"),
        (true, false) => ("bundleDebug", "bundle/debug", "aab"),
        (true, true) => ("bundleRelease", "bundle/release", "aab"),
    };
    let mut wrapper = Command::new(&tools.java);
    wrapper
        .current_dir(&gradle)
        .arg("-jar")
        .arg(gradle.join("gradle/wrapper/gradle-wrapper.jar"))
        .args([task, "--quiet", "--console=plain", "--warning-mode=none"])
        .env("ANDROID_HOME", &tools.sdk);
    println!("    Packaging {} with Gradle", project.name());
    shell::run(&mut wrapper)?;

    if args.release && project.config.android.signing.is_none() {
        eprintln!(
            "warning: this release is signed with a debug key, so stores and phones that check \
             for updates won't trust it; set `signing` under [package.metadata.phone.android]"
        );
    }

    let finished = gradle
        .join("app/build/outputs")
        .join(folder)
        .join(format!("app-{}.{kind}", args.profile()));
    let output =
        project
            .output("android")
            .join(format!("{}-{}.{kind}", project.package, args.profile()));
    fs::copy(&finished, &output).with_context(|| format!("copying {}", finished.display()))?;
    Ok(output)
}

/// Compile the app's binary as a shared library that Java can load.
fn compile(project: &Project, args: &BuildArgs, tools: &Toolchain, abi: Abi) -> Result<PathBuf> {
    add_target(abi.rust)?;
    let clang = tools.clang(abi, project.config.android.min_sdk)?;
    let variable = abi.rust.replace('-', "_");
    let archiver = clang.with_file_name("llvm-ar");
    let mut cargo = project.cargo("rustc", abi.rust);
    args.devtools.configure(&mut cargo);
    if args.release {
        cargo.arg("--release");
    }
    cargo
        .arg("--")
        .args(["-C", "link-arg=-shared"])
        .args(["-C", "link-arg=-Wno-unused-command-line-argument"])
        .args(["-C", "link-arg=-Wl,-Bsymbolic"])
        .args(["-C", "link-arg=-Wl,-soname,libapp.so"])
        .args(["-C", "link-arg=-Wl,-z,max-page-size=16384"])
        .env(
            format!("CARGO_TARGET_{}_LINKER", variable.to_uppercase()),
            &clang,
        )
        .env(format!("CC_{variable}"), &clang)
        .env(format!("AR_{variable}"), archiver);
    shell::run(&mut cargo)?;
    Ok(project
        .target
        .join(abi.rust)
        .join(args.profile())
        .join(&project.binary))
}

/// Write a file only if it changed, so Gradle can skip work.
fn write(path: &Path, content: impl AsRef<[u8]>) -> Result<()> {
    let content = content.as_ref();
    if fs::read(path).is_ok_and(|current| current == content) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, content).with_context(|| format!("writing {}", path.display()))
}

fn write_project(project: &Project, tools: &Toolchain, gradle: &Path, abis: &[Abi]) -> Result<()> {
    let config = &project.config;
    let backend = project
        .android_backend
        .as_deref()
        .context("the app doesn't depend on rust-native-phone")?;
    let mut icon = config
        .icon
        .as_ref()
        .map(|icon| project.icons.open(&project.dir.join(icon)))
        .transpose()?;

    write(
        &gradle.join("gradle/wrapper/gradle-wrapper.jar"),
        WRAPPER_JAR,
    )?;
    write(
        &gradle.join("gradle/wrapper/gradle-wrapper.properties"),
        include_str!("../templates/android/gradle-wrapper.properties"),
    )?;
    write(
        &gradle.join("gradle.properties"),
        include_str!("../templates/android/gradle.properties"),
    )?;
    write(
        &gradle.join("settings.gradle"),
        include_str!("../templates/android/settings.gradle"),
    )?;
    write(
        &gradle.join("local.properties"),
        format!("sdk.dir={}\n", properties_path(&tools.sdk)),
    )?;

    let main = gradle.join("app/src/main");
    let mut resources = vec![main.join("res"), backend.join("res")];
    resources.extend(Some(project.dir.join("android/res")).filter(|path| path.is_dir()));
    let assets: Vec<PathBuf> = config
        .assets
        .iter()
        .map(|assets| project.dir.join(assets))
        .collect();
    let rules = gradle.join("app/rules.pro");
    write(&rules, include_str!("../templates/android/rules.pro"))?;
    let mut rules = vec![rules];
    rules.extend(Some(project.dir.join("android/rules.pro")).filter(|path| path.is_file()));
    let signing = config
        .android
        .signing
        .as_ref()
        .map_or_else(String::new, |signing| signing_block(project, signing));
    let mut dependencies =
        config
            .android
            .dependencies
            .iter()
            .fold(String::new(), |mut lines, dependency| {
                let _ = writeln!(lines, "    implementation {}", quote(dependency));
                lines
            });
    let mut kotlin = kotlin_sources(backend, &config.android.dependencies);
    if config.websockets {
        kotlin.push(backend.join("websockets"));
        dependencies.push_str("    implementation 'com.squareup.okhttp3:okhttp:4.12.0'\n");
    } else {
        kotlin.push(backend.join("without-websockets"));
    }
    if config.purchases {
        kotlin.push(backend.join("purchases"));
        dependencies.push_str("    implementation 'com.android.billingclient:billing:9.2.1'\n");
    } else {
        kotlin.push(backend.join("without-purchases"));
    }
    let google_services = gradle.join("app/google-services.json");
    let fcm = config.android.google_services.is_some();
    if let Some(path) = &config.android.google_services {
        let path = project.dir.join(path);
        let client = fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        write(&google_services, client)?;
        kotlin.push(backend.join("fcm"));
        dependencies
            .push_str("    implementation 'com.google.firebase:firebase-messaging:25.1.3'\n");
    } else if google_services.exists() {
        fs::remove_file(google_services)?;
    }
    let when_fcm = |text: &str| if fcm { text.to_owned() } else { String::new() };
    let abi_filters: Vec<_> = abis.iter().map(|abi| quote(abi.android)).collect();
    write(
        &gradle.join("app/build.gradle"),
        fill(
            include_str!("../templates/android/app.gradle"),
            &[
                ("id", quote(&config.id)),
                ("min_sdk", config.android.min_sdk.to_string()),
                ("target_sdk", config.android.target_sdk.to_string()),
                ("build", config.build.to_string()),
                ("version", quote(&project.version)),
                ("abi_filters", abi_filters.join(", ")),
                ("java", quote_paths(&[backend.join("java")])),
                ("kotlin", quote_paths(&kotlin)),
                ("google_services", when_fcm(GOOGLE_SERVICES_PLUGIN)),
                ("resources", quote_paths(&resources)),
                ("assets", quote_paths(&assets)),
                ("rules", quote_paths(&rules)),
                ("signing", signing),
                (
                    "release_signing",
                    if config.android.signing.is_some() {
                        "release"
                    } else {
                        "debug"
                    }
                    .to_owned(),
                ),
                ("dependencies", dependencies),
            ],
        ),
    )?;

    let needed = (config.notifications || fcm).then_some(NOTIFICATION_PERMISSIONS);
    let (location_permissions, location_components) = background_location(&config.android);
    let mut seen = std::collections::HashSet::new();
    let permissions = needed
        .iter()
        .flatten()
        .copied()
        .chain(location_permissions)
        .chain(config.android.permissions.iter().map(String::as_str))
        .filter(|permission| seen.insert(*permission))
        .fold(String::new(), |mut lines, permission| {
            let _ = writeln!(
                lines,
                "    <uses-permission android:name=\"{}\" />",
                escape(permission)
            );
            lines
        });
    write(
        &main.join("AndroidManifest.xml"),
        fill(
            include_str!("../templates/android/AndroidManifest.xml"),
            &[
                ("permissions", permissions),
                (
                    "biometrics_permissions",
                    biometric_permissions(&config.android),
                ),
                ("radio_permissions", radios::manifest(&config.android)),
                ("background_location_components", location_components),
                ("application", when_fcm(FCM_APPLICATION)),
                ("push", when_fcm(FCM_SERVICE)),
                (
                    "async_job_service",
                    if config.background_jobs {
                        JOB_SERVICE.to_owned()
                    } else {
                        String::new()
                    },
                ),
                ("links", link_filter(config.scheme.as_deref())),
                ("https_link_filters", config.app_link_filters()),
                (
                    "notifications",
                    if config.notifications || fcm {
                        NOTIFICATION_RECEIVER.to_owned()
                    } else {
                        String::new()
                    },
                ),
                (
                    "icon",
                    if icon.is_some() {
                        "android:icon=\"@mipmap/ic_launcher\"".to_owned()
                    } else {
                        String::new()
                    },
                ),
            ],
        ),
    )?;
    write_resources(project, &main.join("res"), icon.as_deref_mut())
}

/// Credential Manager already brings both permissions into the merged manifest via AndroidX.
fn biometric_permissions(android: &Android) -> String {
    let declared = |name: &str| android.permissions.iter().any(|p| p == name);
    let enabled = declared("android.permission.USE_BIOMETRIC");
    let mut rules = String::new();
    if !enabled {
        rules.push_str("    <uses-permission android:name=\"android.permission.USE_BIOMETRIC\" tools:node=\"remove\" />\n");
    }
    if !declared("android.permission.USE_FINGERPRINT") {
        let attributes = if enabled && android.min_sdk <= 28 {
            "android:maxSdkVersion=\"28\" tools:node=\"replace\""
        } else {
            "tools:node=\"remove\""
        };
        let _ = writeln!(
            rules,
            "    <uses-permission android:name=\"android.permission.USE_FINGERPRINT\" {attributes} />"
        );
    }
    rules
}

const GOOGLE_SERVICES_PLUGIN: &str = "    id 'com.google.gms.google-services' version '4.6.0'\n";
const JOB_SERVICE: &str = r#"        <service
            android:name="dev.rustnative.phone.RefreshService"
            android:permission="android.permission.BIND_JOB_SERVICE"
            android:exported="true" />
"#;

const FCM_APPLICATION: &str = "        android:name=\"dev.rustnative.phone.FcmApplication\"\n";
const FCM_SERVICE: &str = r#"        <meta-data
            android:name="firebase_messaging_auto_init_enabled"
            android:value="false" />
        <meta-data
            android:name="firebase_messaging_notification_delegation_enabled"
            android:value="false" />
        <service
            android:name="dev.rustnative.phone.FcmService"
            android:exported="false">
            <intent-filter>
                <action android:name="com.google.firebase.MESSAGING_EVENT" />
            </intent-filter>
        </service>
"#;

fn background_location(config: &crate::config::Android) -> (Vec<&'static str>, String) {
    let mut permissions = Vec::new();
    let mut components = String::new();
    if config.background_location || config.geofencing {
        permissions.extend([
            "android.permission.ACCESS_COARSE_LOCATION",
            "android.permission.ACCESS_FINE_LOCATION",
        ]);
    }
    if config.background_location {
        permissions.extend([
            "android.permission.FOREGROUND_SERVICE",
            "android.permission.FOREGROUND_SERVICE_LOCATION",
            "android.permission.POST_NOTIFICATIONS",
        ]);
        components.push_str(
            r#"        <service
            android:name="dev.rustnative.phone.LocationUpdates"
            android:foregroundServiceType="location"
            android:stopWithTask="true"
            android:exported="false" />
"#,
        );
    }
    if config.geofencing {
        permissions.push("android.permission.ACCESS_BACKGROUND_LOCATION");
        components.push_str(
            r#"        <receiver
            android:name="dev.rustnative.phone.GeofenceReceiver"
            android:exported="false" />
"#,
        );
    }
    (permissions, components)
}

const NOTIFICATION_PERMISSIONS: [&str; 2] = [
    "android.permission.POST_NOTIFICATIONS",
    "android.permission.RECEIVE_BOOT_COMPLETED",
];

/// Shows notifications at their time, and plans them again after the phone restarts.
const NOTIFICATION_RECEIVER: &str = r#"        <receiver
            android:name="dev.rustnative.phone.Notifications"
            android:exported="false">
            <intent-filter>
                <action android:name="android.intent.action.BOOT_COMPLETED" />
            </intent-filter>
        </receiver>
"#;

/// Lets other apps and websites open this one through its scheme.
fn link_filter(scheme: Option<&str>) -> String {
    scheme.map_or_else(String::new, |scheme| {
        format!(
            r#"            <intent-filter>
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.DEFAULT" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="{scheme}" />
            </intent-filter>
"#
        )
    })
}

fn signing_block(project: &Project, signing: &Signing) -> String {
    format!(
        "    signingConfigs {{
        release {{
            storeFile file({})
            storePassword System.getenv('PHONE_KEYSTORE_PASSWORD')
            keyAlias {}
            keyPassword System.getenv('PHONE_KEY_PASSWORD') ?: System.getenv('PHONE_KEYSTORE_PASSWORD')
        }}
    }}
",
        quote(&project.dir.join(&signing.keystore).to_string_lossy()),
        quote(&signing.key),
    )
}

fn write_resources(project: &Project, res: &Path, icon: Option<&mut AppIcon>) -> Result<()> {
    write(
        &res.join("values/app.xml"),
        format!(
            "<resources>\n    <string name=\"app_name\">{}</string>\n    \
             <bool name=\"rnp_dynamic_color\">{}</bool>\n</resources>\n",
            escape(&project.name().replace('\'', "\\'")),
            project.config.accent.is_none(),
        ),
    )?;
    let (light, dark) = match &project.config.accent {
        Some(accent) => {
            let (light, dark) = accent.colors()?;
            (theme(light, &LIGHT), theme(dark, &DARK))
        }
        None => (String::new(), String::new()),
    };
    let themes = include_str!("../templates/android/themes.xml");
    write(
        &res.join("values/themes.xml"),
        fill(themes, &[("colors", light)]),
    )?;
    write(
        &res.join("values-night/themes.xml"),
        fill(themes, &[("colors", dark)]),
    )?;

    if let Some(icon) = icon {
        for (density, size) in [
            ("mdpi", 48),
            ("hdpi", 72),
            ("xhdpi", 96),
            ("xxhdpi", 144),
            ("xxxhdpi", 192),
        ] {
            icon.save(size, &res.join(format!("mipmap-{density}/ic_launcher.png")))?;
        }
        icon.save(432, &res.join("mipmap-xxxhdpi/ic_launcher_art.png"))?;
        write(
            &res.join("mipmap-anydpi-v26/ic_launcher.xml"),
            include_str!("../templates/android/ic_launcher.xml"),
        )?;
        write(
            &res.join("values/icon.xml"),
            format!(
                "<resources>\n    <color name=\"rnp_icon_background\">{}</color>\n</resources>\n",
                icon.background()
            ),
        )?;
    }
    Ok(())
}

/// Neutral grays around the app's accent, by Material color role.
struct Neutrals {
    text: u32,
    secondary_text: u32,
    outline: u32,
    outline_variant: u32,
    /// Small dark surfaces in light mode and light ones in dark mode.
    inverse: u32,
    on_inverse: u32,
    /// How much of the accent tints quiet fills, in percent.
    tint: u32,
    /// Surfaces from the page to the most raised.
    surfaces: [(&'static str, u32); 8],
}

const LIGHT: Neutrals = Neutrals {
    text: 0x000000,
    secondary_text: 0x5C5C5C,
    outline: 0x808080,
    outline_variant: 0xE0E0E0,
    inverse: 0x1C1C1C,
    on_inverse: 0xFFFFFF,
    tint: 10,
    surfaces: [
        ("colorSurface", 0xFFFFFF),
        ("colorSurfaceBright", 0xFFFFFF),
        ("colorSurfaceDim", 0xE4E4E4),
        ("colorSurfaceContainerLowest", 0xFFFFFF),
        ("colorSurfaceContainerLow", 0xF7F7F7),
        ("colorSurfaceContainer", 0xF3F3F3),
        ("colorSurfaceContainerHigh", 0xECECEC),
        ("colorSurfaceContainerHighest", 0xE6E6E6),
    ],
};

const DARK: Neutrals = Neutrals {
    text: 0xFFFFFF,
    secondary_text: 0xA6A6A6,
    outline: 0x7A7A7A,
    outline_variant: 0x303030,
    inverse: 0xEDEDED,
    on_inverse: 0x0A0A0A,
    tint: 16,
    surfaces: [
        ("colorSurface", 0x0A0A0A),
        ("colorSurfaceBright", 0x1C1C1C),
        ("colorSurfaceDim", 0x0A0A0A),
        ("colorSurfaceContainerLowest", 0x000000),
        ("colorSurfaceContainerLow", 0x121212),
        ("colorSurfaceContainer", 0x0A0A0A),
        ("colorSurfaceContainerHigh", 0x222222),
        ("colorSurfaceContainerHighest", 0x2A2A2A),
    ],
};

/// Material color roles for an accent, as theme items.
fn theme(accent: u32, neutrals: &Neutrals) -> String {
    let on_accent = if is_light(accent) { 0x000000 } else { 0xFFFFFF };
    let page = neutrals.surfaces[1].1;
    let quiet = mix(accent, page, neutrals.tint);
    let mut roles: BTreeMap<&str, u32> = neutrals.surfaces.into_iter().collect();
    roles.extend([
        ("colorPrimary", accent),
        ("colorOnPrimary", on_accent),
        ("colorPrimaryContainer", quiet),
        ("colorOnPrimaryContainer", neutrals.text),
        ("colorSecondary", accent),
        ("colorOnSecondary", on_accent),
        ("colorSecondaryContainer", quiet),
        ("colorOnSecondaryContainer", neutrals.text),
        ("colorTertiary", accent),
        ("colorOnTertiary", on_accent),
        ("colorTertiaryContainer", quiet),
        ("colorOnTertiaryContainer", neutrals.text),
        ("android:colorBackground", neutrals.surfaces[0].1),
        ("colorOnBackground", neutrals.text),
        ("colorOnSurface", neutrals.text),
        ("colorOnSurfaceVariant", neutrals.secondary_text),
        ("colorSurfaceVariant", neutrals.surfaces[7].1),
        ("colorOutline", neutrals.outline),
        ("colorOutlineVariant", neutrals.outline_variant),
        ("colorSurfaceInverse", neutrals.inverse),
        ("colorOnSurfaceInverse", neutrals.on_inverse),
        ("colorPrimaryInverse", neutrals.on_inverse),
        ("colorControlNormal", neutrals.text),
        ("colorControlActivated", accent),
    ]);
    roles
        .iter()
        .fold(String::new(), |mut lines, (role, color)| {
            let _ = writeln!(lines, "        <item name=\"{role}\">#{color:06x}</item>");
            lines
        })
}

fn is_light(color: u32) -> bool {
    let [_, red, green, blue] = color.to_be_bytes().map(u32::from);
    red * 299 + green * 587 + blue * 114 > 150_000
}

/// `percent` of one color over another.
fn mix(over: u32, under: u32, percent: u32) -> u32 {
    let [_, r1, g1, b1] = over.to_be_bytes().map(u32::from);
    let [_, r2, g2, b2] = under.to_be_bytes().map(u32::from);
    let channel = |a: u32, b: u32| (a * percent + b * (100 - percent)) / 100;
    channel(r1, r2) << 16 | channel(g1, g2) << 8 | channel(b1, b2)
}

fn fill(template: &str, values: &[(&str, String)]) -> String {
    values
        .iter()
        .fold(template.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{{{{name}}}}}"), value)
        })
}

/// A string literal in a Gradle file.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn kotlin_sources(backend: &Path, dependencies: &[String]) -> Vec<PathBuf> {
    let maps = dependencies
        .iter()
        .any(|name| name.starts_with("org.maplibre.gl:android-sdk:"));
    vec![
        backend.join("kotlin"),
        backend.join(if maps { "maps" } else { "without-maps" }),
    ]
}

fn quote_paths(paths: &[PathBuf]) -> String {
    let quoted: Vec<_> = paths
        .iter()
        .map(|path| quote(&path.to_string_lossy()))
        .collect();
    quoted.join(", ")
}

fn properties_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "\\\\")
        .replace(':', "\\:")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// Build the app, open it and show what it prints until it closes.
/// Build the app and open it. The command that comes back shows what the app prints.
pub(crate) fn open(project: &Project, args: &BuildArgs, on: Option<&str>) -> Result<Command> {
    let tools = Toolchain::find()?;
    let devices = tools.devices();
    let device = match on {
        Some(wanted) => devices
            .iter()
            .find(|device| *device == wanted)
            .with_context(|| format!("no phone or emulator is called `{wanted}`"))?,
        None => devices
            .first()
            .context("no phone is connected and no emulator is running")?,
    };
    let adb = |arguments: &[&str]| {
        let mut command = tools.adb();
        command.args(["-s", device]).args(arguments);
        command
    };
    let processor = shell::read(&mut adb(&["shell", "getprop", "ro.product.cpu.abi"]))?;
    let abi = ABIS
        .into_iter()
        .find(|abi| abi.android == processor)
        .with_context(|| {
            format!("`{device}` has a `{processor}` processor, which isn't supported")
        })?;
    let apk = package(project, args, false, &[abi])?;
    shell::run(adb(&["install", "-r"]).arg(&apk))?;
    let id = &project.config.id;
    shell::read(&mut adb(&["shell", "am", "force-stop", id]))?;
    shell::read(&mut adb(&["logcat", "-c"]))?;
    println!("Opening {} on {device}", project.name());
    shell::read(&mut adb(&[
        "shell",
        "am",
        "start",
        "-n",
        &format!("{id}/{ACTIVITY}"),
    ]))?;
    let process = (0..20)
        .find_map(|_| {
            thread::sleep(Duration::from_millis(250));
            shell::read(&mut adb(&["shell", "pidof", id]))
                .ok()
                .filter(|process| !process.is_empty())
        })
        .context("the app closed right after it opened; see `adb logcat`")?;
    let only_this = format!("--pid={process}");
    Ok(adb(&[
        "logcat",
        &only_this,
        "-v",
        "raw",
        "rust:V",
        "AndroidRuntime:E",
        "*:S",
    ]))
}

pub(crate) fn print_devices(tools: &Toolchain) {
    for device in tools.devices() {
        println!("android  phone      {device}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradle_filters_native_dependencies_to_the_current_rust_targets() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let root = folder.path();
        let tools = Toolchain {
            sdk: root.join("sdk"),
            ndk: root.join("ndk"),
            java: "java".into(),
        };
        let project = Project {
            icons: Default::default(),
            package: "example".into(),
            version: "1.0".into(),
            config: crate::config::Config::parse(
                &serde_json::json!({"phone": {
                    "id": "com.example.app",
                    "android": {"dependencies": ["org.maplibre.gl:android-sdk:11.13.5"]}
                }}),
                "example",
            )?,
            dir: root.into(),
            binary: "example".into(),
            target: root.join("target"),
            android_backend: Some(root.join("backend")),
            sources: Vec::new(),
        };
        let gradle = root.join("gradle");
        for (abis, expected) in [
            (&ABIS[..2], "abiFilters 'arm64-v8a', 'x86_64'"),
            (&ABIS[1..2], "abiFilters 'x86_64'"),
            (&ABIS[2..3], "abiFilters 'armeabi-v7a'"),
        ] {
            write_project(&project, &tools, &gradle, abis)?;
            let build = fs::read_to_string(gradle.join("app/build.gradle"))?;
            let filters: Vec<_> = build
                .lines()
                .map(str::trim)
                .filter(|line| line.starts_with("abiFilters"))
                .collect();
            assert_eq!(filters, [expected]);
        }
        Ok(())
    }

    #[test]
    fn location_permissions_follow_the_individual_opt_ins() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let root = folder.path();
        let tools = Toolchain {
            sdk: root.join("sdk"),
            ndk: root.join("ndk"),
            java: "java".into(),
        };
        let mut project = Project {
            icons: Default::default(),
            package: "example".into(),
            version: "1.0".into(),
            config: crate::config::Config::parse(
                &serde_json::json!({"phone": {
                    "id": "com.example.app",
                    "android": { "permissions": ["android.permission.ACCESS_FINE_LOCATION"] }
                }}),
                "example",
            )?,
            dir: root.into(),
            binary: "example".into(),
            target: root.join("target"),
            android_backend: Some(root.join("backend")),
            sources: Vec::new(),
        };
        let gradle = root.join("gradle");
        for (updates, regions) in [(false, false), (true, false), (false, true), (true, true)] {
            project.config.android.background_location = updates;
            project.config.android.geofencing = regions;
            write_project(&project, &tools, &gradle, &ABIS)?;
            let xml = fs::read_to_string(gradle.join("app/src/main/AndroidManifest.xml"))?;
            assert!(!xml.contains("{{"));
            assert_eq!(xml.matches("ACCESS_FINE_LOCATION").count(), 1);
            assert_eq!(xml.contains("ACCESS_BACKGROUND_LOCATION"), regions);
            assert_eq!(xml.contains("phone.GeofenceReceiver"), regions);
            assert_eq!(xml.contains("phone.LocationUpdates"), updates);
            assert_eq!(xml.contains("FOREGROUND_SERVICE_LOCATION"), updates);
            assert_eq!(xml.contains("foregroundServiceType=\"location\""), updates);
            assert_eq!(xml.contains("POST_NOTIFICATIONS"), updates);
            assert!(!xml.contains("RECEIVE_BOOT_COMPLETED"));
        }
        Ok(())
    }

    #[test]
    fn app_links_keep_each_host_and_path_in_its_own_filter() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let root = folder.path();
        let tools = Toolchain {
            sdk: root.join("sdk"),
            ndk: root.join("ndk"),
            java: "java".into(),
        };
        let mut project = Project {
            icons: Default::default(),
            package: "example".into(),
            version: "1.0".into(),
            config: crate::config::Config::parse(
                &serde_json::json!({"phone": {
                    "id": "com.example.app",
                    "scheme": "notes",
                    "https-links": ["https://links.example.org/tasks/*", "https://help.example.org/about"]
                }}),
                "example",
            )?,
            dir: root.into(),
            binary: "example".into(),
            target: root.join("target"),
            android_backend: Some(root.join("backend")),
            sources: Vec::new(),
        };
        let gradle = root.join("gradle");
        let manifest = gradle.join("app/src/main/AndroidManifest.xml");
        write_project(&project, &tools, &gradle, &ABIS)?;
        let xml = fs::read_to_string(&manifest)?;
        let verified: Vec<_> = xml
            .split("<intent-filter android:autoVerify=\"true\">")
            .skip(1)
            .map(|part| part.split_once("</intent-filter>").unwrap().0)
            .collect();
        assert_eq!(verified.len(), 2);
        for filter in &verified {
            assert_eq!(filter.matches("<data ").count(), 1);
            assert!(filter.contains("android:scheme=\"https\""));
            assert!(filter.contains("android.intent.action.VIEW"));
            assert!(filter.contains("android.intent.category.BROWSABLE"));
            assert!(filter.contains("android.intent.category.DEFAULT"));
        }
        assert!(verified[0].contains("android:host=\"links.example.org\""));
        assert!(verified[0].contains("android:pathPrefix=\"/tasks/\""));
        assert!(verified[1].contains("android:host=\"help.example.org\""));
        assert!(verified[1].contains("android:path=\"/about\""));
        assert!(xml.contains("android:scheme=\"notes\""));
        assert!(!xml.contains("{{"));
        project.config.https_links.clear();
        write_project(&project, &tools, &gradle, &ABIS)?;
        let xml = fs::read_to_string(manifest)?;
        assert!(!xml.contains("autoVerify"));
        assert!(xml.contains("android:scheme=\"notes\""));
        Ok(())
    }

    #[test]
    fn jobs_and_sockets_can_be_enabled_independently() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let root = folder.path();
        let tools = Toolchain {
            sdk: root.join("sdk"),
            ndk: root.join("ndk"),
            java: "java".into(),
        };
        let gradle = root.join("gradle");
        for (jobs, sockets) in [(true, false), (false, true), (false, false)] {
            let project = Project {
                icons: Default::default(),
                package: "example".into(),
                version: "1.0".into(),
                binary: "example".into(),
                dir: root.into(),
                target: root.join("target"),
                sources: Vec::new(),
                android_backend: Some(root.join("backend")),
                config: crate::config::Config::parse(
                    &serde_json::json!({"phone": {
                        "id": "com.example.app", "background-jobs": jobs, "websockets": sockets
                    }}),
                    "example",
                )?,
            };
            write_project(&project, &tools, &gradle, &ABIS)?;
            let manifest = fs::read_to_string(gradle.join("app/src/main/AndroidManifest.xml"))?;
            assert_eq!(manifest.contains("phone.RefreshService"), jobs);
            assert_eq!(
                manifest.contains("android.permission.BIND_JOB_SERVICE"),
                jobs
            );
            assert!(!manifest.contains("RECEIVE_BOOT_COMPLETED"));
            assert!(!manifest.contains("{{"));
            let build = fs::read_to_string(gradle.join("app/build.gradle"))?;
            assert_eq!(build.contains("com.squareup.okhttp3:okhttp:"), sockets);
            assert_eq!(build.contains("without-websockets"), !sockets);
        }
        Ok(())
    }

    #[test]
    fn firebase_is_only_in_opted_in_builds() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let root = folder.path();
        let tools = Toolchain {
            sdk: root.join("sdk"),
            ndk: root.join("ndk"),
            java: "java".into(),
        };
        let mut project = Project {
            icons: Default::default(),
            package: "example".into(),
            version: "1.0".into(),
            config: crate::config::Config::parse(
                &serde_json::json!({"phone": {
                    "id": "com.example.app",
                    "android": { "google-services": "client.json" }
                }}),
                "example",
            )?,
            dir: root.into(),
            binary: "example".into(),
            target: root.join("target"),
            android_backend: Some(root.join("backend")),
            sources: Vec::new(),
        };
        let gradle = root.join("gradle");
        let client = gradle.join("app/google-services.json");
        let build = gradle.join("app/build.gradle");
        let manifest = gradle.join("app/src/main/AndroidManifest.xml");
        assert!(write_project(&project, &tools, &gradle, &ABIS).is_err());
        fs::write(root.join("client.json"), "{}")?;
        write_project(&project, &tools, &gradle, &ABIS)?;
        assert_eq!(fs::read_to_string(&client)?, "{}");
        let enabled = fs::read_to_string(&build)?;
        assert!(enabled.contains("com.google.gms.google-services"));
        assert!(enabled.contains("firebase-messaging:"));
        let source = quote_paths(&[root.join("backend").join("fcm")]);
        assert!(enabled.contains(&source));
        let xml = fs::read_to_string(&manifest)?;
        assert!(xml.contains("phone.FcmApplication"));
        assert!(xml.contains("phone.FcmService"));
        assert!(xml.contains("POST_NOTIFICATIONS"));

        project.config.android.google_services = None;
        project.config.notifications = true;
        write_project(&project, &tools, &gradle, &ABIS)?;
        assert!(!client.exists());
        let disabled = fs::read_to_string(build)?;
        assert!(!disabled.contains("firebase"));
        assert!(!disabled.contains("google-services"));
        assert!(!disabled.contains(&source));
        let xml = fs::read_to_string(manifest)?;
        assert!(!xml.contains("Fcm"));
        assert!(xml.contains("phone.Notifications"));
        Ok(())
    }

    #[test]
    fn billing_and_its_permission_are_opt_in() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let root = folder.path();
        let tools = Toolchain {
            sdk: root.join("sdk"),
            ndk: root.join("ndk"),
            java: "java".into(),
        };
        let mut project = Project {
            icons: Default::default(),
            package: "sample".into(),
            version: "1.0".into(),
            config: crate::config::Config::parse(
                &serde_json::json!({"phone": {"id": "com.example.app"}}),
                "sample",
            )?,
            dir: root.into(),
            binary: "sample".into(),
            target: root.join("target"),
            android_backend: Some(root.join("backend")),
            sources: Vec::new(),
        };
        let gradle = root.join("gradle");
        assert!(!project.config.purchases);
        for enabled in [false, true, false] {
            project.config.purchases = enabled;
            write_project(&project, &tools, &gradle, &ABIS)?;
            let build = fs::read_to_string(gradle.join("app/build.gradle"))?;
            assert_eq!(
                build.contains("com.android.billingclient:billing:"),
                enabled
            );
            assert_eq!(build.contains("without-purchases"), !enabled);
            let xml = fs::read_to_string(gradle.join("app/src/main/AndroidManifest.xml"))?;
            assert!(!xml.contains("com.android.vending.BILLING"));
        }
        Ok(())
    }

    #[test]
    fn biometric_permissions_are_opt_in_even_with_transitive_dependencies() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let root = folder.path();
        let tools = Toolchain {
            sdk: root.join("sdk"),
            ndk: root.join("ndk"),
            java: "java".into(),
        };
        let mut project = Project {
            icons: Default::default(),
            package: "example".into(),
            version: "1.0".into(),
            config: crate::config::Config::parse(
                &serde_json::json!({"phone": { "id": "com.example.app" }}),
                "example",
            )?,
            dir: root.into(),
            binary: "example".into(),
            target: root.join("target"),
            android_backend: Some(root.join("backend")),
            sources: Vec::new(),
        };
        let gradle = root.join("gradle");
        let manifest = gradle.join("app/src/main/AndroidManifest.xml");
        write_project(&project, &tools, &gradle, &ABIS)?;
        let disabled = fs::read_to_string(&manifest)?;
        assert!(disabled.contains("USE_BIOMETRIC\" tools:node=\"remove\""));
        assert!(disabled.contains("USE_FINGERPRINT\" tools:node=\"remove\""));

        project
            .config
            .android
            .permissions
            .push("android.permission.USE_BIOMETRIC".into());
        write_project(&project, &tools, &gradle, &ABIS)?;
        let enabled = fs::read_to_string(&manifest)?;
        assert!(enabled.contains("android.permission.USE_BIOMETRIC\" />"));
        assert_eq!(enabled.matches("USE_BIOMETRIC").count(), 1);
        assert!(enabled.contains("USE_FINGERPRINT\" android:maxSdkVersion=\"28\""));
        assert!(!enabled.contains("{{biometrics"));
        Ok(())
    }

    #[test]
    fn maplibre_sources_are_opt_in() {
        let backend = Path::new("backend");
        assert_eq!(
            kotlin_sources(backend, &[]),
            [backend.join("kotlin"), backend.join("without-maps")]
        );
        assert_eq!(
            kotlin_sources(backend, &["org.maplibre.gl:android-sdk:11.13.5".into()]),
            [backend.join("kotlin"), backend.join("maps")]
        );
    }

    #[test]
    fn lists_only_devices_that_are_ready() {
        let list = "List of devices attached\nemulator-5554\tdevice\n0A1B\tunauthorized\n";
        assert_eq!(parse_devices(list), ["emulator-5554"]);
    }

    #[test]
    fn picks_the_newest_version_by_number() -> Result<()> {
        let folder = tempfile::tempdir()?;
        for version in ["9.0.1", "29.0.14206865", "28.2.13676358"] {
            fs::create_dir(folder.path().join(version))?;
        }
        assert_eq!(
            newest(folder.path()),
            Some(folder.path().join("29.0.14206865"))
        );
        Ok(())
    }

    #[test]
    fn text_on_the_accent_stays_readable() {
        assert!(theme(0x171717, &LIGHT).contains("\"colorOnPrimary\">#ffffff"));
        assert!(theme(0xEDEDED, &DARK).contains("\"colorOnPrimary\">#000000"));
    }

    #[test]
    fn quotes_names_that_would_end_a_literal() {
        assert_eq!(quote("Anna's"), r"'Anna\'s'");
        assert_eq!(escape("Q&A <3"), "Q&amp;A &lt;3");
    }
}
