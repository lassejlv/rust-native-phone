use rust_native_phone::{
    ButtonStyle, Color, Commands, Document, DocumentError, DocumentExport, DocumentPicker,
    TextStyle, View,
};

use crate::state::Msg as AppMsg;

#[derive(Debug, Default)]
pub struct State {
    saved: usize,
    busy: bool,
    status: String,
    names: Vec<String>,
}

#[derive(Debug)]
pub enum Msg {
    Save,
    Saved(Result<(), DocumentError>),
    Open,
    OpenSeveral,
    Selected(Result<Vec<Document>, DocumentError>),
}

pub fn view(s: &State, v: &mut View<AppMsg>) {
    v.label("Text files").style(TextStyle::Headline);
    v.label("Save two samples, then open them together.")
        .color(Color::Secondary);
    v.button("Save a sample", AppMsg::Documents(Msg::Save))
        .enabled(!s.busy);
    v.button("Open one file", AppMsg::Documents(Msg::Open))
        .style(ButtonStyle::Tonal)
        .enabled(!s.busy);
    v.button("Open multiple files", AppMsg::Documents(Msg::OpenSeveral))
        .style(ButtonStyle::Tonal)
        .enabled(!s.busy);
    if !s.status.is_empty() {
        v.label(&s.status).color(Color::Secondary);
    }
    for name in &s.names {
        v.label(name);
    }
}

pub fn update(s: &mut State, msg: Msg, commands: &mut Commands<AppMsg>) {
    s.names.clear();
    s.busy = matches!(msg, Msg::Save | Msg::Open | Msg::OpenSeveral);
    s.status = match msg {
        Msg::Save => {
            let number = s.saved + 1;
            let sample = DocumentExport::new(
                format!("sample-{number}.txt"),
                "text/plain",
                format!("Text sample {number} from Gallery.\n"),
            )
            .expect("a short text file with a numbered name");
            commands.export_document(sample, |result| AppMsg::Documents(Msg::Saved(result)));
            "Saving…".into()
        }
        Msg::Open | Msg::OpenSeveral => {
            let picker = DocumentPicker::new(["text/plain"]).expect("a plain text MIME type");
            let picker = if matches!(msg, Msg::OpenSeveral) {
                picker.multiple()
            } else {
                picker
            };
            commands.pick_documents(picker, |result| AppMsg::Documents(Msg::Selected(result)));
            "Opening…".into()
        }
        Msg::Saved(Ok(())) => {
            s.saved += 1;
            "Sample saved".into()
        }
        Msg::Selected(Ok(files)) => {
            s.names = files.iter().map(|file| file.name().to_owned()).collect();
            match files.len() {
                1 => "Opened 1 file".into(),
                count => format!("Opened {count} files"),
            }
        }
        Msg::Selected(Err(error)) | Msg::Saved(Err(error)) => error.to_string(),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{App, EffectKind, Reply, Tester};

    #[test]
    fn save_samples_then_import_them_together() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Documents");
        for number in 1..=2 {
            app.tap("Save a sample");
            let requests = app.take_document_requests();
            let EffectKind::ExportDocument(export) = &requests[0].kind else {
                panic!("expected a save")
            };
            assert_eq!(export.name(), format!("sample-{number}.txt"));
            assert_eq!(export.mime_type(), "text/plain");
            assert!(export.bytes().starts_with(b"Text sample "));
            app.answer(&requests[0], Reply::DocumentExported(Ok(())));
            assert!(app.shows("Sample saved"));
        }
        app.tap("Open multiple files");
        let requests = app.take_document_requests();
        let EffectKind::PickDocuments(picker) = &requests[0].kind else {
            panic!("expected a picker")
        };
        assert!(picker.allows_multiple());
        assert_eq!(picker.types(), ["text/plain"]);
        app.answer(
            &requests[0],
            Reply::Documents(Ok(vec![
                Document::new("sample-1.txt", "private-a"),
                Document::new("sample-2.txt", "private-b"),
            ])),
        );
        assert!(app.shows("Opened 2 files"));
        assert!(app.shows("sample-2.txt"));
        app.tap("Open one file");
        let requests = app.take_document_requests();
        let EffectKind::PickDocuments(picker) = &requests[0].kind else {
            panic!("expected a picker")
        };
        assert!(!picker.allows_multiple());
        app.answer(
            &requests[0],
            Reply::Documents(Err(DocumentError::Cancelled)),
        );
        assert!(app.shows("Cancelled"));
        assert!(!app.shows("sample-2.txt"));
        app.tap("Save a sample");
        app.reply(Reply::DocumentExported(Err(DocumentError::AccessDenied)));
        assert!(app.shows("The provider denied access to the file"));
    }
}
