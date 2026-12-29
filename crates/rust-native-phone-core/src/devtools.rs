//! Debug launches. App code chooses both the preview factories and every byte of reload state.

mod inspector;

use std::{fs, io, path::PathBuf};

use crate::{App, NodeId, Slot, Tree};
pub(crate) use inspector::inspect;

const LIMIT: usize = 4096;

type Preview<S, M> = (&'static str, fn() -> App<S, M>);

struct Reload<S, M> {
    save: fn(&S) -> Option<Vec<u8>>,
    read: fn(&[u8]) -> Option<M>,
}

pub(crate) struct Development<S, M> {
    previews: Vec<Preview<S, M>>,
    reload: Option<Reload<S, M>>,
    cache: Option<Cache>,
    pub(crate) restore: Option<M>,
    last_tree: Option<String>,
}

impl<S, M> Development<S, M> {
    pub(crate) fn new() -> Self {
        Self {
            previews: Vec::new(),
            reload: None,
            cache: None,
            restore: None,
            last_tree: None,
        }
    }

    pub(crate) fn preview(&self, name: &str) -> Option<App<S, M>> {
        self.previews
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, make)| make())
    }

    pub(crate) fn snapshot(&self, state: &S) -> Option<Vec<u8>> {
        let bytes = (self.reload.as_ref()?.save)(state)?;
        if bytes.len() > LIMIT {
            eprintln!("phone: reload checkpoint exceeds {LIMIT} bytes; discarding it");
            return None;
        }
        Some(bytes)
    }

    pub(crate) fn recover(&mut self, bytes: Option<&[u8]>) {
        if let (Some(reload), Some(bytes)) = (&self.reload, bytes) {
            self.restore = (reload.read)(bytes);
            if self.restore.is_none() {
                eprintln!("phone: ignored incompatible reload checkpoint");
            }
        }
    }

    pub(crate) fn input(&self, node: NodeId, slot: Slot) {
        if self.last_tree.is_some() {
            eprintln!("phone: #{node} {slot:?}");
        }
    }

    pub(crate) fn rendered(&mut self, state: &S, tree: &Tree) {
        if let Some(last) = &mut self.last_tree {
            let next = inspect(tree);
            if *last != next {
                eprintln!("phone: view tree\n{next}");
                *last = next;
            }
        }
        if self.cache.is_some() {
            let bytes = self.snapshot(state);
            if let Some(cache) = &mut self.cache
                && cache.write(bytes).is_err()
            {
                eprintln!("phone: can't save reload checkpoint; disabling reload");
                self.cache = None;
            }
        }
    }
}

impl<S: 'static, M: 'static> App<S, M> {
    /// Register a named, interactive debug app for `cargo phone run --preview NAME`.
    /// The factory runs only when selected. The main app's launch hooks do not run.
    #[must_use]
    pub fn preview(mut self, name: &'static str, make: fn() -> Self) -> Self {
        self.development.previews.push((name, make));
        self
    }

    /// Opt in to `cargo phone run --watch --reload` for this debug app or preview.
    ///
    /// After each render, `save` supplies up to 4096 bytes of **non-sensitive** state for
    /// the phone's local cache. Return `None` to clear it. Never include user data or secrets.
    /// On relaunch, `read` can reject an old format with `None`, or return a message to
    /// deliver after `on_start`, before the first render. Both functions run on the UI thread.
    #[must_use]
    pub fn on_reload(
        mut self,
        save: fn(&S) -> Option<Vec<u8>>,
        read: fn(&[u8]) -> Option<M>,
    ) -> Self {
        self.development.reload = Some(Reload { save, read });
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn development_launch(
        mut self,
        preview: Option<&str>,
        inspect: bool,
        session: Option<u128>,
        cache_dir: impl FnOnce() -> Option<PathBuf>,
    ) -> Self {
        if let Some(name) = preview {
            self = self.development.preview(name).unwrap_or_else(|| {
                let choices: Vec<_> = self.development.previews.iter().map(|p| p.0).collect();
                let error = format!("Unknown preview: {name}. Available: {}", choices.join(", "));
                eprintln!("phone: {error}");
                Self::new(
                    self.state,
                    move |_, v| {
                        v.label(&error);
                    },
                    |_, _, _| {},
                )
            });
        }
        let dev = &mut self.development;
        dev.last_tree = inspect.then(String::new);
        if let Some(session) = session {
            if dev.reload.is_none() {
                eprintln!("phone: reload requires App::on_reload on the selected app");
            } else if let Some(dir) = cache_dir() {
                let cache = Cache::open(dir, session);
                dev.recover(cache.last.as_deref());
                dev.cache = Some(cache);
            } else {
                eprintln!("phone: no cache directory; reload disabled");
            }
        }
        self
    }
}

struct Cache {
    path: PathBuf,
    session: [u8; 16],
    last: Option<Vec<u8>>,
}

impl Cache {
    fn open(dir: PathBuf, session: u128) -> Self {
        let session = session.to_le_bytes();
        let path = dir.join(".rust-native-phone-reload");
        let last = fs::metadata(&path)
            .ok()
            .filter(|file| file.len() <= (session.len() + LIMIT) as u64)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|bytes| bytes.strip_prefix(&session).map(<[u8]>::to_vec));
        if last.is_none() {
            let _ = fs::remove_file(&path);
        }
        Self {
            path,
            session,
            last,
        }
    }

    fn write(&mut self, bytes: Option<Vec<u8>>) -> io::Result<()> {
        if self.last == bytes {
            return Ok(());
        }
        if let Some(data) = &bytes {
            let tmp = self.path.with_extension("tmp");
            let full = [self.session.as_slice(), data].concat();
            fs::write(&tmp, full)?;
            fs::rename(tmp, &self.path)?;
        } else if let Err(error) = fs::remove_file(&self.path)
            && error.kind() != io::ErrorKind::NotFound
        {
            return Err(error);
        }
        self.last = bytes;
        Ok(())
    }
}
