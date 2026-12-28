//! File picks through the host's `Files` service, on the desktop and in the browser.
//!
//! An action that needs a path calls [`SnipeTextureApp::ask_file`] and returns. The dialog shows at
//! the end of the frame, and the continuation runs with the answer on a later frame. The browser
//! build has no native dialogs (`web_files.rs`).

use std::panic::Location;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

use craft::host::{PickId, PickRequest, Picked};

use crate::SnipeTextureApp;
use crate::i18n::{tr, trf};

/// The state the answer still needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bound {
    /// The continuation reads or changes the open project, and does not run on another one.
    Project,
    /// The continuation does not depend on the open project.
    App,
    /// The Settings draft that asked for a folder.
    #[cfg(not(target_arch = "wasm32"))]
    Settings(u64),
}

/// What runs with the answer. The list is empty when nothing was chosen.
type Then = Box<dyn FnOnce(&mut SnipeTextureApp, Vec<PathBuf>)>;

/// The code that runs with the chosen files' names and bytes
#[cfg(target_arch = "wasm32")]
type ContentsThen = Box<dyn FnOnce(&mut TextureCraftApp, Vec<(String, Vec<u8>)>)>;

/// What runs with the answer. The list is empty when nothing was chosen.
enum Then {
    /// Continues with the chosen paths.
    #[cfg(not(target_arch = "wasm32"))]
    Paths(PathsThen),
    /// Continues with the chosen files' names and bytes, as the browser reads them.
    #[cfg(target_arch = "wasm32")]
    Contents(ContentsThen),
}

/// Which pick was asked for, for which project or Settings draft and by which code. Asking again
/// with all of them the same while the first is unanswered asks nothing.
#[derive(Clone, Debug, PartialEq)]
struct AskKey {
    request: PickRequest,
    project: Option<u64>,
    #[cfg(not(target_arch = "wasm32"))]
    settings: Option<u64>,
    origin: &'static Location<'static>,
}

/// A pick the host has not answered yet, with the code that runs on its answer.
pub(crate) struct Asked {
    id: PickId,
    key: AskKey,
    then: Then,
}

/// The app's dialogs and the requests not yet answered.
pub struct FileDialogs {
    dialogs: craft_dialogs::Dialogs<Asked>,
    asked: Vec<AskKey>,
    /// The app has no native window (the test harness): a native dialog must never open.
    headless: bool,
    /// Folders an app without a window was asked to show (instead of a file manager).
    shown_folders: Vec<PathBuf>,
}

impl FileDialogs {
    /// The dialogs of the app whose context is `ctx`: an answer wakes its event loop.
    pub fn new(ctx: egui::Context) -> FileDialogs {
        FileDialogs {
            dialogs: craft_dialogs::Dialogs::new(craft_dialogs::Wake::new(move || ctx.request_repaint())),
            asked: Vec::new(),
            headless: false,
            shown_folders: Vec::new(),
        }
    }

    /// Answers every request with `answer_with` instead of a native dialog (tests).
    pub fn set_override(&mut self, answer_with: Option<Override>) {
        let cancel_without_window = |_: &Request| Answer::Cancelled;
        let answer_with = answer_with.or_else(|| self.headless.then(|| Box::new(cancel_without_window) as Override));
        self.dialogs.set_override(answer_with);
    }

    /// For an app without a native window (the test harness): never open a native dialog. Every
    /// request is answered Cancelled until a test sets its own override.
    pub(crate) fn without_window(&mut self) {
        self.headless = true;
        self.set_override(None);
    }

    /// Shows `dir` in the system's file manager. An app without a window (the test harness)
    /// only records it, see [`FileDialogs::shown_folders`].
    pub(crate) fn show_folder(&mut self, dir: &std::path::Path) -> std::io::Result<()> {
        if self.headless {
            self.shown_folders.push(dir.to_path_buf());
            return Ok(());
        }

        let opener = if cfg!(target_os = "windows") {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let directory = dir.to_path_buf();
        let (started, result) = std::sync::mpsc::sync_channel(1);

        // Start the reaper first so a thread creation failure leaves no child behind
        std::thread::Builder::new().spawn(move || match std::process::Command::new(opener).arg(directory).spawn() {
            Ok(mut child) => {
                let _ = started.send(Ok(()));
                let _ = child.wait();
            }
            Err(error) => {
                let _ = started.send(Err(error));
            }
        })?;
        result.recv().map_err(std::io::Error::other)?
    }

    /// The folders an app without a window was asked to show.
    pub fn shown_folders(&self) -> &[PathBuf] {
        &self.shown_folders
    }

    /// Requests that have not been answered yet.
    pub fn pending(&self) -> usize {
        self.asked.len()
    }

    /// Shows the next dialog asked for. Call at the end of every frame with the window.
    pub fn show_pending(&mut self, frame: &eframe::Frame) {
        self.dialogs.show_pending(Some(frame));
    }
}

impl SnipeTextureApp {
    /// Queues `dialog`. `then` runs on a later frame with the chosen paths, or with none after
    /// Cancel, after a dialog that could not be shown, and when `bound` is [`Bound::Project`] and
    /// another project has been opened since. Returns false, and drops `then`, when the same dialog
    /// is already showing or waiting.
    #[track_caller]
    pub(crate) fn ask_file(&mut self, dialog: FileDialog, bound: Bound, then: impl FnOnce(&mut SnipeTextureApp, Vec<PathBuf>) + 'static) -> bool {
        let project = (bound == Bound::Project).then_some(self.session.project_id);
        let key = AskKey {
            request,
            project,
            #[cfg(not(target_arch = "wasm32"))]
            settings: match bound {
                Bound::Settings(id) => Some(id),
                _ => None,
            },
            origin,
        };
        // The host `Files` has no raise: an ask already waiting leaves its OS panel as it is
        if self.asked_files.iter().any(|asked| asked.key == key) {
            return false;
        }

        let id = self.framework_host.files().pick(key.request.clone());
        self.asked_files.push(Asked { id, key, then });
        true
    }

    /// Opens `path`, a folder, in the system's file manager. The opener is started and not waited
    /// for; only a failure to start it is an error, which the caller words for its own action. An
    /// app installed without windows (tests, `install_headless`) opens nothing.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn reveal_in_folder(&mut self, ctx: &egui::Context, path: &std::path::Path) -> Result<(), String> {
        if crate::framework::windowing(ctx) == crate::framework::Windowing::None {
            return Ok(());
        }

        // An absolute path keeps a folder name starting with '-' from being refused as an option
        let path = std::path::absolute(path).map_err(|error| error.to_string())?;
        // PLAN: texturecraft-ui-egui's Cargo.toml needs the `craft` facade with its `platform` feature (hub-lib); it is not yet a dependency of this crate
        craft::platform::open::open_external(&path.display().to_string())
    }
}

/// Runs the continuations of the picks the host has answered. Unanswered picks keep waiting, and a
/// continuation that asks again is answered on a later pass.
pub(crate) fn run_file_dialog_answers(app: &mut TextureCraftApp) {
    let mut answered = Vec::new();
    let mut waiting = Vec::new();
    for asked in std::mem::take(&mut app.asked_files) {
        match app.framework_host.files().take_answer(asked.id) {
            Some(answer) => answered.push((asked, answer)),
            None => waiting.push(asked),
        }
    }
    app.asked_files = waiting;

    for (asked, answer) in answered {
        settle(app, asked, answer);
    }
}

fn settle(app: &mut TextureCraftApp, asked: Asked, answer: Picked) {
    let Asked { key, then, .. } = asked;
    #[cfg(not(target_arch = "wasm32"))]
    if key.settings.is_some_and(|id| !app_settings_is_current(app, id)) {
        return;
    }

    let moved_on = key.project.is_some_and(|project| project != app.session.project_id);
    match then {
        #[cfg(not(target_arch = "wasm32"))]
        Then::Paths(then) => {
            let paths = chosen_paths(app, answer);
            let paths = unless_moved_on(app, moved_on, paths);
            then(app, paths);
        }
        #[cfg(target_arch = "wasm32")]
        Then::Contents(then) => {
            let files = chosen_contents(app, answer);
            let files = unless_moved_on(app, moved_on, files);
            then(app, files);
        }
    }
}

fn app_settings_is_current(app: &SnipeTextureApp, id: u64) -> bool {
    app.ui.windows.settings && app.ui.windows.settings_draft.as_ref().is_some_and(|draft| draft.id == id)
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    fn app() -> SnipeTextureApp {
        let session = snipetexture_engine::Session::closed().unwrap();
        SnipeTextureApp::new(&eframe::CreationContext::_new_kittest(egui::Context::default()), session)
    }

    #[test]
    fn a_cancelled_pick_runs_its_continuation_once_with_no_paths() {
        let context = egui::Context::default();
        let mut app = app(&context);
        let calls = Rc::new(Cell::new(0));
        let chosen = Rc::new(Cell::new(None));
        let (count, seen) = (calls.clone(), chosen.clone());
        assert!(app.ask_file(PickRequest::save("layout").file_name("layout.json"), Bound::App, move |_, paths| {
            count.set(count.get() + 1);
            seen.set(Some(paths.len()));
        }));

        app.framework_host.files().answer_next(Picked::Cancelled).unwrap();
        for _ in 0..100 {
            pass(&mut app);
            if calls.get() > 0 {
                break;
            }

            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        pass(&mut app);

        assert_eq!((calls.get(), chosen.get()), (1, Some(0)), "Cancelled runs the continuation once, with no paths");
        assert!(app.asked_files.is_empty(), "nothing stays queued");
    }

    #[test]
    fn choosing_the_same_ask_twice_queues_it_once() {
        let context = egui::Context::default();
        let mut app = app(&context);

        crate::menus::invoke(&mut app, &context, "file.open");
        crate::menus::invoke(&mut app, &context, "file.open");

        assert_eq!(app.asked_files.len(), 1);
        assert!(app.framework_host.files().pending_pick().is_some(), "the first ask is waiting");
    }

    #[test]
    fn save_as_and_save_a_copy_queue_separately() {
        let context = egui::Context::default();
        let mut app = app(&context);

        crate::menus::invoke(&mut app, &context, "file.saveAs");
        crate::menus::invoke(&mut app, &context, "file.saveCopy");

        assert_eq!(app.asked_files.len(), 2, "the second one does not take the first one's place");
    }

    #[test]
    fn save_as_asks_for_the_project_format_and_a_name() {
        let context = egui::Context::default();
        let mut app = app(&context);

        crate::menus::invoke(&mut app, &context, "file.saveAs");

        let pending = app.framework_host.files().pending_pick().expect("Save As asks for a file");
        let ext = texturecraft_engine::core::PROJECT_EXT;
        assert_eq!(pending.request.filters.first().map(|filter| filter.extensions.clone()), Some(vec![ext.to_string()]));
        assert!(pending.request.file_name.is_some_and(|name| name.ends_with(ext)));
    }
}
