use std::fmt::Write;

use crate::config::Android;

pub(super) fn manifest(config: &Android) -> String {
    let mut xml = String::new();
    let mut permission = |name: &str, attributes: &str| {
        let full = format!("android.permission.{name}");
        if !config.permissions.contains(&full) {
            let _ = writeln!(
                xml,
                r#"    <uses-permission android:name="{full}"{attributes} />"#
            );
        }
    };
    if config.nfc {
        permission("NFC", "");
    }
    if config.bluetooth {
        permission(
            "BLUETOOTH_SCAN",
            r#" android:usesPermissionFlags="neverForLocation""#,
        );
        permission("BLUETOOTH_CONNECT", "");
        if config.min_sdk <= 30 {
            for name in ["BLUETOOTH", "BLUETOOTH_ADMIN", "ACCESS_FINE_LOCATION"] {
                permission(name, r#" android:maxSdkVersion="30""#);
            }
        }
    }
    if config.nfc {
        xml.push_str("    <uses-feature android:name=\"android.hardware.nfc\" android:required=\"false\" />\n");
    }
    if config.bluetooth {
        for feature in ["bluetooth", "bluetooth_le"] {
            let _ = writeln!(
                xml,
                r#"    <uses-feature android:name="android.hardware.{feature}" android:required="false" />"#
            );
        }
    }
    xml
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_is_optional_and_permissions_follow_the_feature_and_os() {
        let mut config = Android::default();
        assert!(manifest(&config).is_empty());
        config.nfc = true;
        let nfc = manifest(&config);
        assert!(nfc.contains("permission.NFC"));
        assert!(!nfc.contains("BLUETOOTH"));
        config.nfc = false;
        config.bluetooth = true;
        let ble = manifest(&config);
        assert!(!ble.contains("NFC"));
        assert!(ble.contains("neverForLocation"));
        assert!(ble.contains("ACCESS_FINE_LOCATION\" android:maxSdkVersion=\"30\""));
        assert!(ble.contains("bluetooth_le\" android:required=\"false\""));
        config
            .permissions
            .push("android.permission.ACCESS_FINE_LOCATION".into());
        assert!(!manifest(&config).contains("ACCESS_FINE_LOCATION"));
        config.min_sdk = 31;
        config.permissions.clear();
        let modern = manifest(&config);
        assert!(!modern.contains("LOCATION"));
        assert!(!modern.contains("BLUETOOTH_ADMIN"));
    }
}
