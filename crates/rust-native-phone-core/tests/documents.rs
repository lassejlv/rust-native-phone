//! Document commands through the headless platform.

use rust_native_phone_core::{
    App, Document, DocumentError, DocumentExport, DocumentPicker, EffectKind, Reply, Tester,
};

#[test]
fn a_selection_replies_once_and_keeps_the_order() {
    enum Msg {
        Pick,
        Picked(Result<Vec<Document>, DocumentError>),
    }
    let picker = DocumentPicker::new(["text/plain", "application/pdf"])
        .unwrap()
        .multiple();
    let expected = picker.clone();
    let mut app = Tester::new(App::new(
        Vec::new(),
        |_, v| {
            v.button("Open", Msg::Pick);
        },
        move |results, msg, commands| match msg {
            Msg::Pick => commands.pick_documents(picker.clone(), Msg::Picked),
            Msg::Picked(result) => results.push(result),
        },
    ));
    app.tap("Open");
    let requests = app.take_document_requests();
    assert_eq!(requests[0].kind, EffectKind::PickDocuments(expected));
    let documents = vec![Document::new("a.txt", "1"), Document::new("a.txt", "2")];
    app.answer(&requests[0], Reply::Documents(Ok(documents.clone())));
    app.answer(&requests[0], Reply::Documents(Err(DocumentError::Failed)));
    app.tap("Open");
    app.reply(Reply::Documents(Err(DocumentError::Cancelled)));
    assert_eq!(*app.state(), [Ok(documents), Err(DocumentError::Cancelled)]);
}

#[test]
fn export_checks_the_suggested_leaf_name_and_mime_before_staging_bytes() {
    for name in [
        "",
        "..",
        " ../bad",
        "/bad",
        "a\\b.txt",
        "ab\0c",
        "a\nb",
        "a\u{202e}txt",
    ] {
        assert_eq!(
            DocumentExport::new(name, "text/plain", "data"),
            Err(DocumentError::InvalidRequest)
        );
    }
    for kind in [
        "invalid",
        "text/*",
        "image//png",
        "text/plain; charset=utf-8",
        "text/",
    ] {
        assert_eq!(
            DocumentPicker::new([kind]),
            Err(DocumentError::InvalidRequest)
        );
        assert_eq!(
            DocumentExport::new("a", kind, "data"),
            Err(DocumentError::InvalidRequest)
        );
    }
    let export = DocumentExport::new("Notes.txt", "Text/Plain", "private content").unwrap();
    assert_eq!(export.mime_type(), "text/plain");
    assert_eq!(export.bytes(), b"private content");
    let log = format!("{:?}", EffectKind::ExportDocument(export));
    assert!(!log.contains("Notes.txt"));
    assert!(!log.contains(&format!("{:?}", b"private content")));
    assert_eq!(
        DocumentExport::new("large.txt", "text/plain", vec![0; 8 * 1024 * 1024 + 1]),
        Err(DocumentError::TooLarge)
    );
}

#[test]
fn imported_copies_live_until_the_last_handle_drops() {
    let path = std::env::temp_dir().join(format!("rnp-import-{}", std::process::id()));
    std::fs::File::create_new(&path).unwrap();
    drop(Document::new("fixture", &path));
    assert!(path.exists());
    let document = Document::temporary("../original.txt".into(), path.clone());
    assert_eq!(document.name(), "Document");
    let retained = document.clone();
    drop(document);
    assert_eq!(retained.path(), path);
    assert!(path.exists());
    drop(retained);
    assert!(!path.exists());
}
