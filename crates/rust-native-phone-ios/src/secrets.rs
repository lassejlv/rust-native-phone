#![expect(non_upper_case_globals, reason = "Apple names these constants")]

use std::ptr;

use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFRetained, CFString, CFType, kCFBooleanTrue,
};
use objc2_foundation::NSBundle;
use objc2_security::{
    SecCopyErrorMessageString, SecItemAdd, SecItemCopyMatching, SecItemDelete, SecItemUpdate,
    errSecItemNotFound, errSecSuccess, kSecAttrAccessible,
    kSecAttrAccessibleWhenUnlockedThisDeviceOnly, kSecAttrAccount, kSecAttrService, kSecClass,
    kSecClassGenericPassword, kSecReturnData, kSecValueData,
};
use rust_native_phone_core::SecretError;

fn error(status: i32) -> SecretError {
    // SAFETY: The reserved argument must be null.
    let message = unsafe { SecCopyErrorMessageString(status, ptr::null_mut()) };
    SecretError::new(message.map_or_else(
        || format!("the Keychain failed with status {status}"),
        |message| format!("{message} ({status})"),
    ))
}

/// A Keychain query for one of this app's secrets, with extra attributes.
fn query(key: &str, extra: &[(&CFString, &CFType)]) -> CFRetained<CFDictionary<CFString, CFType>> {
    let app = NSBundle::mainBundle()
        .bundleIdentifier()
        .map(|id| id.to_string())
        .unwrap_or_default();
    let app = CFString::from_str(&app);
    let key = CFString::from_str(key);
    // SAFETY: These are constants that the Security framework sets before the app launches.
    let (class, password, service, account) = unsafe {
        (
            kSecClass,
            kSecClassGenericPassword,
            kSecAttrService,
            kSecAttrAccount,
        )
    };
    let mut names: Vec<&CFString> = vec![class, service, account];
    let mut values: Vec<&CFType> = vec![password.as_ref(), (*app).as_ref(), (*key).as_ref()];
    for (name, value) in extra {
        names.push(name);
        values.push(value);
    }
    CFDictionary::from_slices(&names, &values)
}

/// Read a secret from the Keychain.
///
/// # Errors
///
/// If the phone is locked or the Keychain refuses.
pub fn secret_get(key: &str) -> Result<Option<String>, SecretError> {
    // SAFETY: These are constants that the system sets before the app launches.
    let (return_data, yes) = unsafe { (kSecReturnData, kCFBooleanTrue) };
    let yes: &CFBoolean = yes.expect("Core Foundation always has a true value");
    let query = query(key, &[(return_data, yes.as_ref())]);
    let mut found: *const CFType = ptr::null();
    // SAFETY: The query holds valid Keychain attributes, and `found` can hold one result.
    let status = unsafe { SecItemCopyMatching(query.as_opaque(), &raw mut found) };
    match status {
        errSecItemNotFound => return Ok(None),
        errSecSuccess => {}
        _ => return Err(error(status)),
    }
    let found = ptr::NonNull::new(found.cast_mut())
        .ok_or_else(|| SecretError::new("the Keychain returned nothing"))?;
    // SAFETY: The Keychain gives the caller ownership of the result.
    let found = unsafe { CFRetained::from_raw(found) };
    let data = found
        .downcast_ref::<CFData>()
        .ok_or_else(|| SecretError::new("the Keychain returned something other than data"))?;
    String::from_utf8(data.to_vec())
        .map(Some)
        .map_err(|_| SecretError::new("the secret isn't text"))
}

/// Keep a secret in the Keychain, on this phone only.
///
/// # Errors
///
/// If the phone is locked or the Keychain refuses.
pub fn secret_set(key: &str, value: &str) -> Result<(), SecretError> {
    let value = CFData::from_bytes(value.as_bytes());
    // SAFETY: These are constants that the Security framework sets before the app launches.
    let (data, accessible, unlocked) = unsafe {
        (
            kSecValueData,
            kSecAttrAccessible,
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
        )
    };
    let attributes: [(&CFString, &CFType); 2] =
        [(data, (*value).as_ref()), (accessible, unlocked.as_ref())];
    let (names, values) = (attributes.map(|pair| pair.0), attributes.map(|pair| pair.1));
    let changes = CFDictionary::from_slices(&names, &values);
    let existing = query(key, &[]);
    // SAFETY: Both dictionaries hold valid Keychain attributes.
    let mut status = unsafe { SecItemUpdate(existing.as_opaque(), changes.as_opaque()) };
    if status == errSecItemNotFound {
        let new = query(key, &attributes);
        // SAFETY: The query holds valid Keychain attributes, and no result is wanted.
        status = unsafe { SecItemAdd(new.as_opaque(), ptr::null_mut()) };
    }
    match status {
        errSecSuccess => Ok(()),
        _ => Err(error(status)),
    }
}

/// Remove a secret from the Keychain.
///
/// # Errors
///
/// If the Keychain refuses.
pub fn secret_remove(key: &str) -> Result<(), SecretError> {
    let query = query(key, &[]);
    // SAFETY: The query holds valid Keychain attributes.
    match unsafe { SecItemDelete(query.as_opaque()) } {
        errSecSuccess | errSecItemNotFound => Ok(()),
        status => Err(error(status)),
    }
}
