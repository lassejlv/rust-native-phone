//! Android document replies without an emulator.

#[path = "../src/documents.rs"]
mod documents;

use documents::decode;
use rust_native_phone_core::{DocumentError, Reply};

#[test]
fn provider_labels_are_not_paths_and_copies_are_released() {
    let path = std::env::temp_dir().join(format!("rnp-selected-{}", std::process::id()));
    std::fs::File::create_new(&path).unwrap();
    let encoded = serde_json::json!([{"name":"../../data","path":path}]);
    let Reply::Documents(Ok(files)) = decode(150, 152, Some(encoded.to_string())) else {
        panic!("expected one file")
    };
    assert_eq!(files[0].name(), "Document");
    assert_eq!(files[0].path(), path);
    drop(files);
    assert!(!path.exists());
}

#[test]
fn cancellation_is_not_a_save_and_broken_selections_do_not_succeed() {
    assert_eq!(
        decode(151, 153, None),
        Reply::DocumentExported(Err(DocumentError::Cancelled))
    );
    assert_eq!(decode(151, 152, None), Reply::DocumentExported(Ok(())));
    assert_eq!(
        decode(150, 157, None),
        Reply::Documents(Err(DocumentError::TooLarge))
    );
    for payload in ["", "[]", "not JSON", r#"[{"path":"relative","name":"a"}]"#] {
        assert_eq!(
            decode(150, 152, Some(payload.into())),
            Reply::Documents(Err(DocumentError::Failed))
        );
    }
}
