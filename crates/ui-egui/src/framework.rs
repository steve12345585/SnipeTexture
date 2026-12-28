//! The craft-ui runtime, hosted from SnipeTexture's own eframe `App` (craft-libs docs/craft-framework.md, section 2.2).
//! The desktop app calls [`install`] once, [`SnipeTextureApp::before_input`] in `raw_input_hook`,
//! [`SnipeTextureApp::close_path`] last in `logic`, and [`before_ui`] first in `ui`; the browser build and tests
//! install with [`install_headless`]. The framework dialogs run on [`SnipeTextureApp::framework_dialogs`] after
//! SnipeTexture's own UI.
//!
//! The runtime takes Escape, Tab and the clipboard events for the whole window unless one of SnipeTexture's own egui
//! widgets has the keyboard. The window's Escape is read with [`escape_pressed`] and taken with
//! [`take_window_cancel`], its plain Enter taken with [`take_window_submit`]; the 3D and 2D views are declared to the runtime with [`host_canvas`], which keeps the edit
//! chords and the clipboard events in egui's input for SnipeTexture's shortcuts. A bare Tab with nothing or a view
//! focused toggles the window's chrome in the runtime ([`RootEnv::tab_toggles_chrome`]), which `frame_input` turns into
//! Hide UI. A focused view leaves the keyboard to the shortcuts ([`widget_has_keyboard`]).

use std::sync::Arc;

use craft::host::target::ShellInfo;
use craft::host::{AppIconSource, AppInfo, Host};
use craft::ui::runtime::commands::CommandInput;
use craft::ui::runtime::env::{RootEnv, Scale};
use craft::ui::runtime::frame::{FrameInput, FrameOutput};
use craft::ui::runtime::keys::{Intent, with_window_intents};
use craft::ui::runtime::overlay::{self, OpenFilter};
#[cfg(not(target_arch = "wasm32"))]
use craft::ui::runtime::pen::PenSource;
use craft::ui::runtime::windows::{WindowAction, WindowHost};
use craft::ui::shell::embed::{self, CloseDecision};
use craft::ui::text::NumberKeys;
use craft::window::policy::Decision;
use craft::window::system::WindowSystem;

use crate::SnipeTextureApp;

#[cfg(any(windows, all(test, not(target_arch = "wasm32"))))]
mod pen_contact_filter;
#[cfg(any(windows, all(test, not(target_arch = "wasm32"))))]
pub(crate) mod pen_contacts;
#[cfg(windows)]
pub use pen_contacts::PenContacts;

/// Each pass of the root window, first in `App::ui`: hands the runtime the native window it answers the hit test of
/// (Windows) and fits the window to its monitor once.
#[cfg(not(target_arch = "wasm32"))]
pub use craft::ui::shell::embed::before_ui;

/// The scripts of the interface languages, for the font stack.
static SCRIPTS: I18nScripts = I18nScripts;

/// The runtime's first font stack: egui's bundled faces and no installed system fonts. SnipeTexture's own definitions
/// ([`crate::theme::install`]) replace it before anything is drawn.
fn ui_fonts() -> UiFonts<'static> {
    UiFonts::new(&SCRIPTS).system_fonts(SystemFonts::Off)
}

/// The context slot the installed [`Windowing`] is kept under.
fn windowing_id() -> egui::Id {
    egui::Id::unique("texturecraft.windowing")
}

/// The window system the runtime was installed with on `ctx`; [`Windowing::None`] before any install.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn windowing(ctx: &egui::Context) -> Windowing {
    ctx.data(|data| data.get_temp::<Windowing>(windowing_id())).unwrap_or(Windowing::None)
}

/// The context slot the installed [`PenSource`] is kept under, for [`feed_pen`].
#[cfg(not(target_arch = "wasm32"))]
fn pen_id() -> egui::Id {
    egui::Id::unique("texturecraft.pen")
}

fn install_with(ctx: &egui::Context, shell: ShellInfo, windows: Arc<dyn WindowSystem>, windowing: Windowing, frame: Option<Decision>) -> Result<(), String> {
    let mut spec = craft::ui::InstallSpec::new(shell, windows).app_id(crate::os_window::app_id());
    if let Some(frame) = frame {
        spec = spec.frame(frame);
    }

    // The pen pressure craft-tablet's adapter reads reaches the canvases through the runtime's tablet feed
    #[cfg(not(target_arch = "wasm32"))]
    {
        let pen = PenSource::default();
        ctx.data_mut(|data| data.insert_temp(pen_id(), pen.clone()));
        spec = spec.pen(pen);
    }

    ctx.data_mut(|data| data.insert_temp(windowing_id(), windowing));
    let fonts = crate::fonts::ui_fonts(crate::i18n::current().code);
    embed::install(ctx, spec, &fonts).map(drop).map_err(|error| format!("the UI runtime could not be installed: {error}"))?;

    // Let the runtime track the pen before hiding its touch events from egui
    #[cfg(windows)]
    ctx.add_plugin(pen_contact_filter::PenContactFilter);

    Ok(())
}

/// Installs the runtime on the desktop window's context, once, before the first pass, with the window's `frame`
/// ([`crate::titlebar::TitleBar::decide`]) and the `backend` the window opened on.
#[cfg(not(target_arch = "wasm32"))]
pub fn install(ctx: &egui::Context, frame: Decision, backend: craft::host::target::Backend) -> Result<(), String> {
    let shell = ShellInfo::default().backend(backend);
    install_with(ctx, shell, Arc::new(craft::window::system::SystemWindows), Windowing::Os, Some(frame))
}

/// Installs the runtime on a context with no native window of its own: the browser build's canvas and test windows.
pub fn install_headless(ctx: &egui::Context) {
    if let Err(error) = install_with(ctx, ShellInfo::default(), Arc::new(craft::window::system::NoWindows), Windowing::None, None) {
        log::warn!("{error}");
    }
}

/// Who SnipeTexture is to the framework's dialogs (the update dialogs show its name and icon).
pub(crate) fn host() -> Arc<Host> {
    Arc::new(
        Host::builder(AppInfo { id: "snipetexture", name: "SnipeTexture", version: snipetexture_engine::VERSION })
            .icon_png(include_bytes!("../../../assets/app-icon/hicolor/128x128/apps/com.snipebrowser.snipetexture.png"))
            .build(),
    )
}

/// SnipeTexture's own shortcut table keeps the keys the framework binds by default: Ctrl+Q is `ui.quit`, F6 is
/// `camera.orthographic` (and Shift+F6 stays free for it), so the framework's quit and pane moves are unbound, as is
/// Shift+Tab's panels toggle except tools (SnipeTexture has one Hide UI, on Tab).
/// Overrides are keyed by command id, which the command sets give.
fn command_overrides() -> Arc<Overrides> {
    static OVERRIDES: OnceLock<Arc<Overrides>> = OnceLock::new();
    OVERRIDES
        .get_or_init(|| {
            let mut overrides = Overrides::new();
            for id in [QuitCommand::Quit.id(), NavCommand::NextPane.id(), NavCommand::PreviousPane.id(), ChromeCommand::TogglePanelsKeepTools.id()] {
                overrides.insert(id, Vec::new());
            }
            Arc::new(overrides)
        })
        .clone()
}

impl SnipeTextureApp {
    /// The framework's part of `App::raw_input_hook`, once per frame before the first pass: takes what the runtime
    /// gathered since the last frame and gives the coming passes the root values and the commands.
    pub fn before_input(&mut self, ctx: &egui::Context) {
        // SnipeTexture applies the interface scale itself (`logic`), so the runtime keeps the zoom it applied last.
        let scale = ctx.zoom_factor();
        embed::before_input(ctx, |output| self.frame_input(ctx, output, scale));
    }

    /// The root values of this frame. SnipeTexture registers no commands with the runtime (its own shortcut table
    /// runs every key, [`command_overrides`]). The runtime toggles the chrome on a bare Tab with nothing or a
    /// view focused (`tab_toggles_chrome`, the views being the registered canvases) and takes it out of egui's input, and
    /// each panels toggle it recorded for the root window flips Hide UI, as the `ui.hideUi` command does. While one of
    /// SnipeTexture's own egui modals shows in the root window, the runtime blocks the panels floated into windows of
    /// their own.
    pub(crate) fn frame_input(&mut self, ctx: &egui::Context, output: FrameOutput, scale: f32) -> FrameInput {
        self.fired.extend(output.fired);

        // The one keymap sync and command-state refresh of the frame, before the pass reads them
        self.bindings.sync(&self.ui.keymap, craft::keymap::egui::platform(ctx));
        crate::menus::sync(self, ctx);

        let (theme, mode) = self.ui.prefs.brightness.theme();
        let mut root = RootEnv::new().theme(theme).mode(mode).scale(Scale::new(scale)).accents(Some(self.ui.prefs.accent.seeds()));

        // Enter commits a typed number and returns subsequent keys to the shortcuts
        root.values.set(NumberKeys::Bar);

        // As the shortcuts always did, a held key runs its command again on each repeat
        root.shortcuts_repeat = true;

        // Show or Hide Panels on another key leaves Tab to focus traversal and the shortcuts
        let tab = craft::keymap::Chord::parse("Tab").ok();
        root.tab_toggles_chrome = tab.is_some() && self.bindings.map().shown_chord(&craft::keymap::CommandRef::new("window.toggle_panels")) == tab;

        let mut commands = CommandInput::new().overrides(self.bindings.overrides_arc()).states(&self.command_states);
        if let Some(catalog) = self.bindings.catalog() {
            commands = commands.catalog(catalog);
        }

        FrameInput::new(root).commands(commands).host(Arc::clone(&self.framework_host))
    }

    /// The framework's part of `App::logic`, after SnipeTexture's own: the root window's close path. Unsaved changes
    /// hold the window open while the Unsaved Changes dialog asks ([`crate::windows::close_requested`]); otherwise
    /// it closes.
    pub fn close_path(&mut self, ctx: &egui::Context) {
        let confirmed_quit = self.confirmed_quit_project.take() == Some(self.session.project_id);

        embed::logic(ctx, || {
            if (!confirmed_quit && overlay::any_open(ctx, OpenFilter::Modal)) || crate::windows::close_requested(self) {
                CloseDecision::Hold
            } else {
                CloseDecision::Close
            }
        });
    }
}

/// The Copy, Cut and Paste events the runtime took from windows with no canvas of their own (a floating panel) and ran as
/// its `edit.copy`, `edit.cut` and `edit.paste`: the clipboard events SnipeTexture's shortcuts read in the root window.
/// The other edit commands are not read here: SnipeTexture's own loop still forwards their keys.
#[cfg(not(target_arch = "wasm32"))]
fn feed_pen(ctx: &egui::Context) {
    let Some(pen) = ctx.data(|data| data.get_temp::<PenSource>(pen_id())) else { return };
    pen.set(craft::tablet::egui::pen_force(ctx).map(craft::behavior::PointerSample::new));
}

/// Declares the view `id`, an egui widget drawn in this pass, as a document canvas of the window. With nothing or the
/// view focused, the edit chords and the clipboard events stay in egui's input for SnipeTexture's shortcuts, and a bare
/// Tab is the runtime's chrome toggle (`frame_input`). Tab and Shift+Tab stop at the view, Shift+Tab moves on from it,
/// and a click gives it no focus.
pub(crate) fn host_canvas(ctx: &egui::Context, id: egui::Id) {
    const KEYS: KeyUse = KeyUse::CANVAS.with_edits(EditSet::ALL);
    craft_ui::runtime::focus::host_canvas(ctx, id, KEYS);
}

/// The widget that has the keyboard, the 3D and 2D views left out: a focused view leaves the keyboard to
/// SnipeTexture's shortcuts, as with nothing focused.
pub(crate) fn focused_widget(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.memory(|memory| memory.focused()).filter(|_| !craft::ui::runtime::focus::document_focused(ctx))
}

/// Whether a control has the keyboard.
pub(crate) fn widget_has_keyboard(ctx: &egui::Context) -> bool {
    focused_widget(ctx).is_some()
}

/// Whether Escape was pressed in this pass: from egui while one of SnipeTexture's own widgets or popups has the
/// keyboard, otherwise the window's cancel, which the runtime routes to no component. Leaves it for later readers.
pub(crate) fn escape_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape)) || window_cancel(ctx, false)
}

/// Takes the window's cancel (an Escape while nothing has framework focus) when it is there: no later reader sees it.
pub(crate) fn take_window_cancel(ctx: &egui::Context) -> bool {
    let mut taken = false;
    with_window_intents(ctx, false, |intents| {
        taken = intents.take(Intent::Cancel);
        taken
    });
    taken
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use craft::ui::runtime::commands::{EditCommands, FirePhase, FireSource, Fired};
    use egui_kittest::Harness;

    fn fired(command: EditCommands) -> Fired {
        Fired::new(command.into(), FireSource::Key, FirePhase::Press, 0.0)
    }

    /// With nothing focused in a floating panel, the runtime runs the chord as `edit.copy` and takes the clipboard event
    /// from egui's input, so SnipeTexture's own loop never sees it: the fired command reaches the layer clipboard once.
    #[test]
    fn fired_copy_and_paste_from_a_float_reach_the_layer_clipboard_once() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let session = snipetexture_engine::sample_session(256, 64).unwrap();
        let mut h =
            Harness::builder().with_size(egui::vec2(1600.0, 960.0)).with_context_setup(install_headless).build_eframe(|cc| SnipeTextureApp::new(cc, session));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        let layers = |h: &Harness<'_, SnipeTextureApp>| h.state().session.doc.project.layers.len();
        let before = layers(&h);

        let (release, hold) = crate::paint_release::tests::held(h.state().session.project_id, 1);
        h.state_mut().paint_release = release;
        let mut output = FrameOutput::default();
        output.fired.push(fired(EditCommands::Copy));
        h.state_mut().frame_input(&ctx, output, 1.0);
        h.run_steps(3);

        assert!(h.state().session.clipboard.is_none(), "floating Copy must wait for the pending paint");
        drop(hold);
        h.run_steps(3);

        assert!(h.state().session.clipboard.is_some(), "the fired Copy copied the layer");
        assert_eq!(layers(&h), before);

        let mut output = FrameOutput::default();
        output.fired.push(fired(EditCommands::Paste));
        h.state_mut().frame_input(&ctx, output, 1.0);
        h.run_steps(3);

        assert_eq!(layers(&h), before + 1, "the fired Paste pasted the layer once");
    }
}
