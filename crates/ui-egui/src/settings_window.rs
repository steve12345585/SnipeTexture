//! Edit > Settings: the framework preferences window over the General, Shortcuts, Libraries and AI Agents pages.
//! Changes wait in a working copy until OK or Apply applies and keeps them; Cancel or closing the window drops them.

use craft::behavior::IconId;
use craft::color_ui::ui::{ColorPopover, PickedColor, ScreenPickGesture};
#[cfg(not(target_arch = "wasm32"))]
use craft::host::PickRequest;
use craft::theme::Srgba;
use craft::theme::variant::Tone;
use craft::ui::buttons::{Button, IconButton};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing, TooltipSpec, clicked};
use craft::ui::layout_components::Row;
use craft::ui::notices::{Notice, NoticeLayout};
#[cfg(not(target_arch = "wasm32"))]
use craft::ui::patterns::form_dialogs::{BrowseLook, PathRow};
use craft::ui::patterns::preferences::{GroupSpec, PrefValue, PreferencesMode, PreferencesWindow, RowKind, RowSpec};
use craft::ui::runtime::env::Label;
#[cfg(not(target_arch = "wasm32"))]
use craft::ui::runtime::env::UnitKind;
use craft::ui::text::{NumberField, TextField};
use egui::Ui;

use crate::SnipeTextureApp;
#[cfg(not(target_arch = "wasm32"))]
use crate::file_dialogs::Bound;
use crate::i18n::{LANGUAGES, SYSTEM_LANGUAGE, n_, tr, trf};
use crate::project_form::NOT_AVAILABLE;
use crate::state::{CAMERA_SPEED_RANGE, Prefs};
use crate::zoom_axis::ZoomAxis;

mod libraries_page;
mod settings_draft;
mod settings_page;
pub(crate) mod shortcuts_page;

#[cfg(not(target_arch = "wasm32"))]
use settings_draft::AGENTS;
pub use settings_draft::SettingsDraft;
use settings_draft::SettingsHost;
pub use settings_page::SettingsPage;

/// The Libraries page's note on when locations can change.
pub const PROJECT_OPEN_NOTE: &str = n_("Library locations can't be added/removed when a project is opened.");
/// The hint of the default library's "-".
pub const DEFAULT_LIBRARY_NOTE: &str = n_("Cannot remove the default library.");
/// The Baking options' note when there is no GPU to trace rays on.
pub const GPU_RAYTRACING_UNAVAILABLE: &str = n_("GPU raytracing not available for your hardware.");
/// The footer's text while two shortcuts share a key combination.
pub const SHORTCUT_ERRORS: &str = n_("One or several errors have been found in Shortcuts settings");

/// The purpose the data folder's folder dialog is filed under.
#[cfg(not(target_arch = "wasm32"))]
const DATA_FOLDER_PICK: &str = "settings.dataFolder";
/// The purpose the Libraries page's folder dialog is filed under.
#[cfg(not(target_arch = "wasm32"))]
const LIBRARY_PICK: &str = "settings.libraryPath";

/// The GPU memory budget in MB that unticking Auto starts from.
const CHOSEN_GPU_MEMORY_START_MB: u32 = 4096;

/// The Settings window, while `windows.settings` is set.
pub(crate) fn show(app: &mut SnipeTextureApp, ctx: &egui::Context) {
    if !app.ui.windows.settings {
        app.ui.windows.settings_draft = None;
        return;
    }

    let mut draft = app.ui.windows.settings_draft.take().unwrap_or_else(|| SettingsDraft::of(app));
    for index in 0..BACKGROUND_SIDES.len() {
        if let Some(linear) = crate::color_bar::take_picked(app, background_owner(index)) {
            draft.prefs.background[index] = linear;
        }
    }

    let mut state = std::mem::take(&mut app.ui.windows.settings_state);
    if SettingsPage::from_id(&state.selected) == Some(SettingsPage::Agents) && !agents_page_shown(app) {
        state.selected = SettingsPage::General.id().to_owned();
    }

    let shown = GeneralShown::of(app, &draft.prefs, ui.ctx());
    // Cores kept for the UI holds this machine's count at most: a preference saved on a larger machine, or an edit
    // past the count, comes down to it
    #[cfg(not(target_arch = "wasm32"))]
    {
        draft.prefs.reserved_cores = draft.prefs.reserved_cores.min(shown.cores);
    }
    let mut host = SettingsHost {
        app: &mut *app,
        draft: &mut draft,
        ctx: ui.ctx().clone(),
        shown,
        #[cfg(not(target_arch = "wasm32"))]
        ask_data_folder: false,
        #[cfg(not(target_arch = "wasm32"))]
        ask_library_folder: false,
    };
    host.follow();
    // In-app like production, with OK and Cancel only.
    // PLAN: assumed `PreferencesWindow::hide_apply()` flag (chrome-w2, ruling #34)
    let output =
        PreferencesWindow::new(Bind::bound(&mut state)).mode(PreferencesMode::Staged).embedded().hide_apply().title(tr("Settings")).show(ui, &mut host);
    #[cfg(not(target_arch = "wasm32"))]
    let (ask_data_folder, ask_library_folder) = (host.ask_data_folder, host.ask_library_folder);

    app.ui.windows.settings_state = state;
    if output.closed.is_some() {
        // OK has applied the working copy already (the window's apply); Cancel and the window's close drop it.
        app.ui.windows.settings = false;
        app.ui.windows.settings_draft = None;
    } else {
        app.ui.windows.settings_draft = Some(draft);
    }

    #[cfg(not(target_arch = "wasm32"))]
    if ask_data_folder {
        ask_folder(app);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if ask_library_folder {
        ask_library_folder_dialog(app);
    }
}

/// The ids of the Settings pages, in page-list order, for the automation's page names.
// PLAN: assumed `page_ids() -> Vec<&'static str>` for chrome-w18 (ruling #42)
pub fn page_ids() -> Vec<&'static str> {
    let pages = SettingsPage::ALL.into_iter().map(SettingsPage::id);
    #[cfg(not(target_arch = "wasm32"))]
    let pages = pages.chain([SettingsPage::Agents.id()]);
    pages.collect()
}

/// The screen pick owner of the Background color row's side `index`.
fn background_owner(index: usize) -> (&'static str, usize) {
    ("settings_background", index)
}

/// Whether Edit > Settings shows the AI Agents page: on the desktop, where the window can take agents (not a Nightly
/// profile or a run without saved settings).
#[cfg(not(target_arch = "wasm32"))]
fn agents_page_shown(app: &SnipeTextureApp) -> bool {
    app.agents.is_some()
}

/// Under the AI Agents page without the suite's `AI-MCP` flag: SnipeTexture's own consent (`connectAgents`, off by
/// default), what it does, and where the link stands (the shared page shows its status only with the flag).
#[cfg(not(target_arch = "wasm32"))]
fn own_consent(ui: &mut Ui, draft: &mut craft_ui::patterns::preferences::SettingsDraft, status: &craft_automation::agents::AgentLinkStatus) {
    let key = format!("{AGENTS}.{}", snipetexture_automation::agents::CONNECT_AGENTS);
    let mut on = draft.get::<bool>(&key).unwrap_or(false);
    ui.add_space(6.0);
    if ui.checkbox(&mut on, tr("Let AI agents use this window")).changed() {
        draft.set(&key, &on);
    }
    ui.label(tr("AI apps on this computer then reach this window through snipetexture-cli mcp, which finds it by itself."));
    let env = craft_ui::runtime::env::Env::of(ui);
    let words = env.words::<craft_automation::ui::agents::AgentsWords>();
    let line = if status.launch_flags {
        words.managed.as_str().to_owned()
    } else if let Some(problem) = &status.problem {
        words.problem(problem, snipetexture_automation::agents::APP_NAME)
    } else if let Some(port) = status.port {
        words.listening.fill(&[("port", &port.to_string())])
    } else {
        tr("Agents can't connect now.").to_owned()
    };
    // The link's state changes on its own (a busy port retried, a switch elsewhere), so it is announced.
    let response = ui.label(line);
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
}

#[cfg(target_arch = "wasm32")]
fn agents_page_shown(_: &SnipeTextureApp) -> bool {
    false
}

/// OK on the AI Agents page: the agent settings saved where `snipetexture-cli mcp` reads them and applied to the
/// agent link. A save that fails keeps the settings in use and says why.
#[cfg(not(target_arch = "wasm32"))]
fn apply_agent_settings(app: &mut SnipeTextureApp, draft: &SettingsDraft) {
    let Some(agents) = app.agents.as_mut() else { return };
    let Some(next) = draft.agent_settings() else { return };
    let connect_agents = draft.connect_agents().unwrap_or(agents.connect_agents());
    if &next == agents.settings() && connect_agents == agents.connect_agents() {
        return;
    }

    if let Err(error) = agents.set(next, connect_agents) {
        app.toast(trf("The AI agent settings were not saved: {error}", &[("error", &error)]), true);
    }
}

/// OK: the working copy becomes the settings in use.
fn apply(app: &mut SnipeTextureApp, draft: SettingsDraft) {
    #[cfg(not(target_arch = "wasm32"))]
    apply_agent_settings(app, &draft);

    let libraries_changed = draft.prefs.libraries != app.ui.prefs.libraries;
    let previous_autosave_minutes = app.ui.prefs.autosave_minutes;

    // Display Settings can change the texture resolution while this draft is open
    app.ui.prefs = Prefs { viewport_texture: app.ui.prefs.viewport_texture, ..draft.prefs };
    app.ui.trim_recent();
    app.reschedule_autosave_if_changed(previous_autosave_minutes);

    let ids: std::collections::BTreeSet<&String> = draft.keymap.keys().chain(draft.keymap_at_open.keys()).collect();
    for id in ids.into_iter().filter(|id| draft.keymap.get(*id) != draft.keymap_at_open.get(*id)) {
        match draft.keymap.get(id) {
            Some(shortcut) => app.ui.keymap.insert(id.clone(), shortcut.clone()),
            None => app.ui.keymap.remove(id),
        };
    }
    app.ui.prefs.apply_resource_limits();

    // The shelf reads the saved materials of the locations again
    if libraries_changed {
        app.library = None;
    }
}

/// The data folder's folder dialog, answered into the working copy of the window that asked.
#[cfg(not(target_arch = "wasm32"))]
fn ask_folder(app: &mut SnipeTextureApp, pick: SettingsFolder) {
    let Some(draft) = &app.ui.windows.settings_draft else { return };

    let bound = Bound::Settings(draft.id);
    let start = crate::data_folder(&draft.prefs.data_folder);
    app.ask_file(PickRequest::folder(DATA_FOLDER_PICK).directory(start), bound, |app, paths| {
        if let (Some(dir), Some(draft)) = (paths.first(), app.ui.windows.settings_draft.as_mut()) {
            draft.prefs.data_folder = dir.display().to_string();
        }
    });
}

/// The Libraries page's folder dialog, answered into the working copy of the window that asked, so a reopened window
/// never takes an old answer. It starts in the typed folder, else the data folder.
#[cfg(not(target_arch = "wasm32"))]
fn ask_library_folder_dialog(app: &mut TextureCraftApp) {
    let Some(draft) = &app.ui.windows.settings_draft else { return };

    let bound = Bound::Settings(draft.id);
    let typed = draft.library_path.trim();
    let start = if typed.is_empty() { crate::data_dir() } else { std::path::PathBuf::from(typed) };
    app.ask_file(PickRequest::folder(LIBRARY_PICK).directory(start), bound, |app, paths| {
        if let (Some(dir), Some(draft)) = (paths.first(), app.ui.windows.settings_draft.as_mut()) {
            draft.library_path = dir.display().to_string();
        }
    });
}

/// Whether the platform or a missing adapter name rules out GPU baking.
/// The Settings control also checks the bake adapter's compute capabilities.
pub fn gpu_note_shown(adapter: Option<&str>) -> bool {
    adapter.is_none() || cfg!(target_arch = "wasm32")
}

/// The Enable GPU raytracing check box for the hardware and the stored choice: whether it can be
/// changed and whether it shows ticked. Without a GPU to trace on it is off and disabled; the
/// stored choice is kept for a machine that has one.
pub fn gpu_raytracing_check(adapter_supports_raytracing: bool, stored: bool) -> (bool, bool) {
    let supported = adapter_supports_raytracing && !cfg!(target_arch = "wasm32");
    (supported, supported && stored)
}

/// The Max CPU threads field's value for a stored `work_threads`: 0 (every thread) is the
/// field's end, the core count.
#[cfg(not(target_arch = "wasm32"))]
fn work_threads_shown(work_threads: u32, cores: u32) -> u32 {
    if work_threads == 0 { cores } else { work_threads.min(cores).max(1) }
}

/// The stored `work_threads` for the field at `threads`: its end keeps 0, so every thread works
/// on any machine.
#[cfg(not(target_arch = "wasm32"))]
fn work_threads_stored(threads: u32, cores: u32) -> u32 {
    if threads >= cores { 0 } else { threads }
}

/// The note after a core field: how many cores this machine has.
#[cfg(not(target_arch = "wasm32"))]
fn cores_in_total(cores: u32) -> String {
    trf("{count} cores in total", &[("count", &cores)])
}

/// A budget in MiB as a whole-number field gives it: empty is Auto (`None`), a typed size is held to
/// `1..=u32::MAX`.
fn budget_mib(value: Option<f64>) -> Option<u32> {
    value.filter(|value| value.is_finite()).map(|value| value.round().clamp(1.0, f64::from(u32::MAX)) as u32)
}

/// "−" on the local cache budget: half the cap, and Auto once it goes below 1 MB. A saved 0 is Auto too.
fn smaller_cache_budget(budget: Option<u32>) -> Option<u32> {
    budget.map(|mib| mib / 2).filter(|&mib| mib > 0)
}

/// "+" on the local cache budget: twice the cap, or from Auto (a saved 0 too) a cap at what the caches hold now,
/// `held_mib`.
fn larger_cache_budget(budget: Option<u32>, held_mib: u32) -> Option<u32> {
    Some(budget.filter(|&mib| mib > 0).map_or(held_mib, |mib| mib.saturating_mul(2)))
}

    row(ui, tr("GPU memory budget"), |ui, label| {
        let mut automatic = prefs.gpu_memory_budget_mb == 0;
        let toggle = ui.checkbox(&mut automatic, tr("Auto"));
        toggle.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, toggle.enabled(), automatic, tr("Auto GPU memory budget")));
        toggle.on_hover_text(tr(
            "This session uses the graphics driver's allocation limits. Auto frees cached layer inputs and retries when a GPU allocation fails. The budget in megabytes applies only to cached layer inputs. When the cache exceeds the budget, SnipeTexture frees inputs from other texture sets, least recently used first. The active texture set keeps its inputs even if they exceed the budget.",
        ));
        prefs.gpu_memory_budget_mb = match (automatic, prefs.gpu_memory_budget_mb) {
            (true, _) => 0,
            (false, 0) => CHOSEN_GPU_MEMORY_START_MB,
            (false, chosen) => chosen,
        };
        if !automatic {
            ui.add(egui::DragValue::new(&mut prefs.gpu_memory_budget_mb).range(1..=u32::MAX).suffix(" MB")).labelled_by(label);
        }
    });

/// A whole-number field's value as a stored count: below 0 is 0, past what `T` holds is `max`.
fn count<T: TryFrom<i64>>(value: i64, max: T) -> T {
    T::try_from(value.max(0)).unwrap_or(max)
}

/// What the General page shows besides the working copy, read once per pass: which languages a font draws, the
/// machine's cores and memory, the hardware's GPU raytracing, and the texts built from them.
struct GeneralShown {
    /// For each of [`LANGUAGES`], whether a font on this system draws it.
    drawable: Vec<bool>,
    gpu_raytracing_supported: bool,
    gpu_budget_help: &'static str,
    /// The folder the reference's (unavailable) Cache directory row shows.
    cache_directory: String,
    #[cfg(not(target_arch = "wasm32"))]
    let gpu_bake_supported = snipetexture_render::gpu_bake::raytracing_available();
    #[cfg(target_arch = "wasm32")]
    let gpu_bake_supported = false;
    let (gpu_raytracing_enabled, mut gpu_raytracing_ticked) = gpu_raytracing_check(gpu_bake_supported, prefs.gpu_raytracing);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        let gpu_raytracing = ui
            .add_enabled(gpu_raytracing_enabled, egui::Checkbox::new(&mut gpu_raytracing_ticked, tr("Enable GPU raytracing")))
            .on_hover_text(tr("Bakes cast their rays on the graphics card when one is available. Off, they run on the CPU."));
        if gpu_raytracing.changed() {
            prefs.gpu_raytracing = gpu_raytracing_ticked;
        }
    });
    if !gpu_raytracing_enabled {
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(tr(GPU_RAYTRACING_UNAVAILABLE)).color(tokens.danger));
        });
    }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let default = crate::local_cache_folder("").display().to_string();
            ui.add(egui::TextEdit::singleline(&mut prefs.local_cache_directory).hint_text(default).desired_width(CONTROL_WIDTH - 24.0)).labelled_by(label);
            let reset = ui.add(egui::Button::new("R").frame(false)).on_hover_text(tr("Reset to the default folder"));

            // Screen readers hear what the single letter does
            let name = format!("R, {}", tr("Reset to the default folder"));
            reset.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            if reset.clicked() {
                prefs.local_cache_directory.clear();
            }
        }

        // The browser has no folders
        #[cfg(target_arch = "wasm32")]
        ui.add_enabled_ui(false, |ui| {
            let mut path = String::new();
            not_available(ui.add(egui::TextEdit::singleline(&mut path).desired_width(CONTROL_WIDTH - 24.0))).labelled_by(label);
            not_available(ui.add(egui::Button::new("R").frame(false)));
        });
    });

    #[cfg(not(target_arch = "wasm32"))]
    ui.small(tr("Cooked material maps and packages for MaterialCraft go to its work folder."));

    row(ui, tr("Local cache budget (in MB)"), |ui, label| {
        ui.spacing_mut().item_spacing.x = 2.0;

        // − halves the cap and goes back to Auto below 1 MB; + doubles it, starting from what the caches hold now
        let smaller = ui.add(egui::Button::new("−").frame(false)).on_hover_text(tr("Smaller cache budget"));
        let name = format!("−, {}", tr("Smaller cache budget"));
        smaller.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        if smaller.clicked() {
            prefs.cache_budget_mib = prefs.cache_budget_mib.map(|mib| mib / 2).filter(|&mib| mib > 0);
        }
        let larger = ui.add(egui::Button::new("+").frame(false)).on_hover_text(tr("Larger cache budget"));
        let name = format!("+, {}", tr("Larger cache budget"));
        larger.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        if larger.clicked() {
            let held_mib = snipetexture_engine::compose::cache_budget::ledger().held_bytes().div_ceil(1 << 20);
            let held_mib = u32::try_from(held_mib).unwrap_or(u32::MAX).max(1);

            // A saved 0 is Auto too
            prefs.cache_budget_mib = Some(prefs.cache_budget_mib.filter(|&mib| mib > 0).map_or(held_mib, |mib| mib.saturating_mul(2)));
        }

        // 0 shows and types as Auto: no cap
        let mut mib = prefs.cache_budget_mib.unwrap_or(0);
        let auto = tr("Auto");
        let changed = ui
            .add(
                egui::DragValue::new(&mut mib)
                    .range(0..=u32::MAX)
                    .speed(CACHE_BUDGET_DRAG_SPEED)
                    .custom_formatter(move |value, _| if value < 1.0 { auto.to_owned() } else { format!("{value:.0}") })
                    .custom_parser(move |text| if text.trim().eq_ignore_ascii_case(auto) { Some(0.0) } else { text.trim().parse().ok() }),
            )
            .labelled_by(label)
            .on_hover_text(tr("Memory for maps SnipeTexture can rebuild: generator fields, curvature and micro details, layers below the painted one, path tiles and thumbnails. On Auto they are kept while the system has memory to spare and the least recently used go first when it gets tight or they pass Max RAM for file work. A number caps them in MB as well."))
            .changed();
        if changed {
            prefs.cache_budget_mib = (mib > 0).then_some(mib);
        }
    });
    row(ui, tr("Material preview shader"), |ui, _| {
        let text = format!("{}\n{}", tr("Select a preview shader"), tr("(default)"));
        not_available(ui.add_enabled(false, egui::Button::new(text).min_size(vec2(CONTROL_WIDTH, 40.0))));
    });

    section(ui, n_("FILES"));
    row(ui, tr("Cache directory"), |ui, label| {
        #[cfg(not(target_arch = "wasm32"))]
        let mut path = std::env::temp_dir().display().to_string();
        #[cfg(target_arch = "wasm32")]
        let mut path = String::new();
        ui.add_enabled_ui(false, |ui| {
            not_available(ui.add(egui::TextEdit::singleline(&mut path).desired_width(CONTROL_WIDTH - 24.0))).labelled_by(label);
            not_available(ui.add(egui::Button::new("R").frame(false)));
        });
    });
    #[cfg(not(target_arch = "wasm32"))]
    row(ui, tr("Data folder"), |ui, label| {
        // The launcher fixes the Nightly data folder before the app starts
        if crate::has_data_root() {
            ui.label(RichText::new(crate::data_dir().display().to_string()).small().color(tokens.text_dim))
                .labelled_by(label)
                .on_hover_text(tr("SnipeTexture Nightly keeps its data in its own profile."));
            return;
        }

        let default = crate::data_folder("").display().to_string();
        ui.add(egui::TextEdit::singleline(&mut prefs.data_folder).hint_text(default).desired_width(CONTROL_WIDTH - 30.0))
            .labelled_by(label)
            .on_hover_text(tr("Applies on restart."));
        if ui.button("...").on_hover_text(tr("Choose the data folder")).clicked() {
            *pick = Some(SettingsFolder::DataFolder);
        }
    });

    section(ui, n_("SPARSE VIRTUAL TEXTURE"));
    disabled_text_check(ui, n_("Hardware support acceleration"), true);

    section(ui, n_("RESOURCES"));
    #[cfg(not(target_arch = "wasm32"))]
    {
        row(ui, tr("Max CPU threads for work"), |ui, label| {
            let mut threads = work_threads_shown(prefs.work_threads, available_cores);
            let slider = ui
                .add(egui::Slider::new(&mut threads, 1..=available_cores.max(1)).step_by(1.0))
                .labelled_by(label)
                .on_hover_text(tr("Threads that paint, bake and export. Applies on restart."));
            if slider.changed() {
                prefs.work_threads = work_threads_stored(threads, available_cores);
            }
            cores_in_total(ui, available_cores);
        });
        row(ui, tr("Cores kept for the UI"), |ui, label| {
            ui.add(egui::Slider::new(&mut prefs.reserved_cores, 0..=available_cores).step_by(1.0))
                .labelled_by(label)
                .on_hover_text(tr("Cores that saving, export, import, baking and previews leave free so the window stays responsive."));
            cores_in_total(ui, available_cores);
        });
        row(ui, tr("Max RAM for file work"), |ui, label| {
            ui.add(egui::Slider::new(&mut prefs.save_ram_percent, 0..=100).step_by(1.0).suffix(" %"))
                .labelled_by(label)
                .on_hover_text(tr("Share of free memory that saving and imports may use. 0 % uses at least 1 %"));
            let budget_bytes = snipetexture_engine::formats::save_ram_budget(available_ram_bytes, prefs.save_ram_percent);
            ui.label(format!("≈ {:.2} GiB", budget_bytes as f64 / (1_u64 << 30) as f64));
        });
    }
    row(ui, tr("Max project size on open"), |ui, label| {
        ui.add(egui::DragValue::new(&mut prefs.project_open_limit_gib).range(1..=u32::MAX).suffix(" GiB"))
            .labelled_by(label)
            .on_hover_text(tr("Maximum decompressed project data. Increase this limit to open larger projects."));
    });
    row(ui, tr("Undo history steps"), |ui, label| {
        ui.add(egui::DragValue::new(&mut prefs.undo_history_steps).range(0..=u32::MAX))
            .labelled_by(label)
            .on_hover_text(tr("Undo steps each project keeps; the oldest are dropped beyond them. 0 keeps every step."));
    });
    row(ui, tr("Recent projects limit"), |ui, label| {
        ui.add(egui::DragValue::new(&mut prefs.recent_projects_limit).range(0..=u16::MAX))
            .labelled_by(label)
            .on_hover_text(tr("Number of recent projects to remember. 0 disables recent-project history."));
    });

    #[cfg(not(target_arch = "wasm32"))]
    {
        section(ui, n_("AUTOSAVE"));
        row(ui, tr("Autosave every"), |ui, label| {
            ui.add(egui::DragValue::new(&mut prefs.autosave_minutes).range(0..=u32::MAX).suffix(format!(" {}", tr("min")))).labelled_by(label);
        });
    }
}

/// The built-in library locations as (name, path): the user's assets in the data folder, the
/// assets built into SnipeTexture, and the font folders text alphas read.
pub fn built_in_locations() -> Vec<(String, String)> {
    let starter = ("starter_assets".to_owned(), tr("(built in)").to_owned());
    #[cfg(target_arch = "wasm32")]
    {
        vec![starter]
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (system, user) = snipetexture_engine::formats::fonts::font_folders();
        let joined = |dirs: Vec<std::path::PathBuf>| dirs.iter().map(|dir| dir.display().to_string()).collect::<Vec<_>>().join("; ");
        vec![
            ("your_assets".to_owned(), crate::data_dir().display().to_string()),
            starter,
            ("system_fonts".to_owned(), joined(system)),
            ("user_fonts".to_owned(), joined(user)),
        ]
    }
}

/// `text` cut at its start with "…" to fit `width` points in `font`.
fn elide_start(ui: &Ui, text: &str, font: &egui::FontId, width: f32) -> String {
    let fits = |text: &str| ui.painter().layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE).rect.width() <= width;
    if fits(text) {
        return text.to_owned();
    }

    let chars: Vec<char> = text.chars().collect();
    let shown = |from: usize| format!("…{}", chars.get(from..).unwrap_or_default().iter().collect::<String>());

    // The longest tail that fits; every shorter tail fits too
    let (mut low, mut high) = (1, chars.len());
    while low < high {
        let mid = low + (high - low) / 2;
        if fits(&shown(mid)) {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
}

/// The General page's groups, in the reference window's order.
fn general_groups<'a>(prefs: &'a Prefs, shown: &'a GeneralShown) -> Vec<GroupSpec<'a>> {
    let not_available = tr(NOT_AVAILABLE);

    // A language whose script no font draws is listed by its English name and disabled
    let mut languages = vec![Entry::new(SYSTEM_LANGUAGE, tr("Default (System Language)"))];
    for (language, drawable) in LANGUAGES.iter().zip(&shown.drawable).filter(|(language, _)| crate::i18n::available(language.code)) {
        languages.push(if *drawable {
            Entry::new(language.code, language.name)
        } else {
            Entry::new(language.code, language.english).disabled_reason(tr("No font on this system can show this language"))
        });
    }
    let language = if LANGUAGES.iter().any(|language| language.code == prefs.language) { prefs.language.as_str() } else { SYSTEM_LANGUAGE };
    let interface = vec![
        RowSpec::new(key::LANGUAGE, tr("Language"), RowKind::choice(language, languages)).keywords("language locale"),
        RowSpec::new(key::KEYBOARD_HELPER, tr("Show keyboard helper"), RowKind::Bool(prefs.show_keyboard_helper)),
        RowSpec::new(key::WORLD_AXES, tr("Show world axes"), RowKind::Bool(prefs.show_world_axes)),
        RowSpec::new(key::BACKGROUND, tr("Background color"), RowKind::Custom).keywords("top bottom background colour eyedropper"),
        RowSpec::new(key::ONLY_SELECTED, tr("Only display the selected material when painting"), RowKind::Bool(prefs.only_selected_material_when_painting))
            .tooltip(tr("The keyboard helper and selected-material view preferences are saved for future use.")),
        RowSpec::new(
            key::VIEWPORT_SCALING,
            tr("Viewport Scaling"),
            RowKind::choice(VIEWPORT_SCALING_AUTO, vec![Entry::new(VIEWPORT_SCALING_AUTO, tr("Auto"))]),
        ),
    ];

    let compositing = if prefs.gpu_compositing { COMPOSITING_GPU } else { COMPOSITING_CPU };
    let compositors = vec![Entry::new(COMPOSITING_GPU, tr("GPU (Automatic)")), Entry::new(COMPOSITING_CPU, tr("CPU"))];
    let layer_stack = vec![
        RowSpec::new(key::COMPOSITING, tr("Layer compositing"), RowKind::choice(compositing, compositors))
            // PLAN: assumed `RowSpec::tooltip(&str)` (chrome-w2, ruling #5): production's hover texts stay hover texts
            .tooltip(tr("GPU uses the CPU on unsupported devices or layer stacks. CPU forces software composition.")),
        RowSpec::new(key::GPU_BUDGET, tr("GPU memory budget"), RowKind::Custom).tooltip(shown.gpu_budget_help).keywords("gpu memory budget auto megabytes"),
        RowSpec::new(key::START_PREVIEW, tr("Low-resolution material preview"), RowKind::Bool(prefs.material_start_preview)).tooltip(tr(
            "Show a quick preview after opening or resizing until the detailed CPU tiles or the first GPU composite are ready. Turn off to see the finished result as it arrives.",
        )),
        RowSpec::new(key::UV_SCALE, tr("Default UV scale for materials"), RowKind::float(1.0, 0.0..=10.0, 0)).enabled(false).tooltip(not_available),
        RowSpec::new(key::SIMPLIFIED_THUMBNAILS, tr("Use simplified thumbnails (improves performance)"), RowKind::Bool(true))
            .enabled(false)
            .tooltip(not_available),
    ];

    let speeds = f64::from(*CAMERA_SPEED_RANGE.start())..=f64::from(*CAMERA_SPEED_RANGE.end());
    let speed = |key: &'a str, label: &'a str, value: f32| RowSpec::new(key, label, RowKind::float(f64::from(value), speeds.clone(), 1)).step(0.1);
    let zoom_axes: Vec<_> = ZoomAxis::ALL.into_iter().map(|axis| Entry::new(axis.label(), tr(axis.label()))).collect();
    let camera = vec![
        speed(key::ROTATION_SPEED, tr("Rotation speed"), prefs.rotation_speed),
        speed(key::ZOOM_SPEED, tr("Zoom speed"), prefs.zoom_speed),
        RowSpec::new(key::ZOOM_INVERSE, tr("Inverse direction"), RowKind::Bool(prefs.zoom_inverse)),
        speed(key::WHEEL_SPEED, tr("Wheel speed"), prefs.wheel_speed),
        RowSpec::new(key::WHEEL_INVERSE, tr("Inverse direction"), RowKind::Bool(prefs.wheel_inverse)),
        RowSpec::new(key::ZOOM_AXIS, tr("Zoom axis"), RowKind::choice(prefs.zoom_axis.label(), zoom_axes))
            .tooltip(tr("Choose the drag axis for the 3D view and the Zoom buttons in both views.")),
    ];

    let (gpu_raytracing_enabled, gpu_raytracing_ticked) = gpu_raytracing_check(shown.gpu_raytracing_supported, prefs.gpu_raytracing);
    let baking = vec![
        // The browser has no local cache directory to keep them in
        RowSpec::new(key::SAVE_PREPROCESSED, tr("Save preprocessed scene files"), RowKind::Bool(prefs.save_preprocessed_scene_files))
            .visible(cfg!(not(target_arch = "wasm32")))
            .tooltip(tr("Keeps the prepared high poly meshes in the local cache directory, so loading the same files again starts sooner.")),
        RowSpec::new(key::LIVE_PREVIEW_BAKING, tr("Enable live preview baking process"), RowKind::Bool(prefs.live_preview_baking)),
        RowSpec::new(key::GPU_RAYTRACING, tr("Enable GPU raytracing"), RowKind::Bool(gpu_raytracing_ticked))
            .enabled(gpu_raytracing_enabled)
            .tooltip(tr("Bakes cast their rays on the graphics card when one is available. Off, they run on the CPU.")),
        RowSpec::new(key::GPU_RAYTRACING_NOTE, tr(GPU_RAYTRACING_UNAVAILABLE), RowKind::CustomRows).visible(!gpu_raytracing_enabled),
    ];

    #[cfg(not(target_arch = "wasm32"))]
    let local_cache = RowSpec::new(key::LOCAL_CACHE, tr("Local cache directory"), RowKind::Custom)
        .tooltip(tr("Cooked material maps and packages for MaterialCraft go to its work folder."));
    // The browser has no folders
    #[cfg(target_arch = "wasm32")]
    let local_cache = RowSpec::new(key::LOCAL_CACHE, tr("Local cache directory"), RowKind::Custom).enabled(false).tooltip(not_available);
    let preview = vec![
        local_cache,
        RowSpec::new(key::CACHE_BUDGET, tr("Local cache budget (in MB)"), RowKind::Custom).tooltip(tr(
            "Memory for maps TextureCraft can rebuild: generator fields, curvature and micro details, layers below the painted one, path tiles and thumbnails. On Auto they are kept while the system has memory to spare and the least recently used go first when it gets tight or they pass Max RAM for file work. A number caps them in MB as well.",
        )),
        RowSpec::new(key::PREVIEW_SHADER, tr("Material preview shader"), RowKind::Custom).enabled(false).tooltip(not_available),
    ];

    // The launcher fixes the Nightly data folder before the app starts
    #[cfg(not(target_arch = "wasm32"))]
    let data_folder = Some(match &shown.data_root {
        Some(root) => RowSpec::new(key::DATA_FOLDER, tr("Data folder"), RowKind::Text(root))
            .enabled(false)
            .tooltip(tr("TextureCraft Nightly keeps its data in its own profile.")),
        None => RowSpec::new(key::DATA_FOLDER, tr("Data folder"), RowKind::Custom).tooltip(tr("Applies on restart.")),
    });
    #[cfg(target_arch = "wasm32")]
    let data_folder = None;
    let cache_directory =
        RowSpec::new(key::CACHE_DIRECTORY, tr("Cache directory"), RowKind::Text(&shown.cache_directory)).enabled(false).tooltip(not_available);
    let files = std::iter::once(cache_directory).chain(data_folder).collect();

    let sparse = vec![RowSpec::new(key::HARDWARE_ACCELERATION, tr("Hardware support acceleration"), RowKind::Bool(true)).enabled(false).tooltip(not_available)];

    // The browser does no file work on threads of its own
    #[cfg(not(target_arch = "wasm32"))]
    let machine = {
        let cores = i64::from(shown.cores.max(1));
        let threads = i64::from(work_threads_shown(prefs.work_threads, shown.cores));
        vec![
            RowSpec::new(key::WORK_THREADS, tr("Max CPU threads for work"), RowKind::int(threads, 1..=cores).unit_text(&shown.cores_note))
                .tooltip(tr("Threads that paint, bake and export. Applies on restart.")),
            RowSpec::new(
                key::RESERVED_CORES,
                tr("Cores kept for the UI"),
                RowKind::int(i64::from(prefs.reserved_cores), 0..=cores).unit_text(&shown.cores_note),
            )
            .tooltip(tr("Cores that saving, export, import, baking and previews leave free so the window stays responsive.")),
            RowSpec::new(key::SAVE_RAM, tr("Max RAM for file work"), RowKind::int(i64::from(prefs.save_ram_percent), 0..=100).counting(UnitKind::Percent))
                .help(&shown.save_ram_estimate)
                .tooltip(&shown.save_ram_help),
        ]
    };
    #[cfg(target_arch = "wasm32")]
    let machine = Vec::new();
    let resources = machine
        .into_iter()
        .chain([
            RowSpec::new(
                key::PROJECT_OPEN_LIMIT,
                tr("Max project size on open"),
                RowKind::int(i64::from(prefs.project_open_limit_gib), 1..=i64::from(u32::MAX)).unit_text(tr("GiB")),
            )
            .tooltip(tr("Maximum decompressed project data. Increase this limit to open larger projects.")),
            RowSpec::new(key::UNDO_STEPS, tr("Undo history steps"), RowKind::int(i64::from(prefs.undo_history_steps), 0..=i64::from(u32::MAX)))
                .tooltip(tr("Undo steps each project keeps; the oldest are dropped beyond them. 0 keeps every step.")),
            RowSpec::new(key::RECENT_PROJECTS, tr("Recent projects limit"), RowKind::int(i64::from(prefs.recent_projects_limit), 0..=i64::from(u16::MAX)))
                .tooltip(tr("Number of recent projects to remember. 0 disables recent-project history.")),
        ])
        .collect();

    // The browser has no autosave
    #[cfg(not(target_arch = "wasm32"))]
    let autosave = Some(GroupSpec::new(
        Some(tr("AUTOSAVE")),
        vec![RowSpec::new(
            key::AUTOSAVE,
            tr("Autosave every"),
            RowKind::int(i64::from(prefs.autosave_minutes), 0..=i64::from(u32::MAX)).counting(UnitKind::Minutes),
        )],
    ));
    #[cfg(target_arch = "wasm32")]
    let autosave = None;
    [
        GroupSpec::new(Some(tr("INTERFACE OPTIONS")), interface),
        GroupSpec::new(Some(tr("LAYER STACK OPTIONS")), layer_stack),
        GroupSpec::new(Some(tr("CAMERA OPTIONS")), camera),
        GroupSpec::new(Some(tr("BAKING OPTIONS")), baking),
        GroupSpec::new(Some(tr("PREVIEW OPTIONS")), preview),
        GroupSpec::new(Some(tr("FILES")), files),
        GroupSpec::new(Some(tr("SPARSE VIRTUAL TEXTURE")), sparse),
        GroupSpec::new(Some(tr("RESOURCES")), resources),
    ]
    .into_iter()
    .chain(autosave)
    .collect()
}

/// A General page row's edit, written into the working copy.
fn set_general(prefs: &mut Prefs, shown: &GeneralShown, key: &str, value: PrefValue) {
    #[cfg(target_arch = "wasm32")]
    let _ = shown;
    match (key, value) {
        (key::LANGUAGE, PrefValue::Choice(code)) => prefs.language = code,
        (key::KEYBOARD_HELPER, PrefValue::Bool(on)) => prefs.show_keyboard_helper = on,
        (key::WORLD_AXES, PrefValue::Bool(on)) => prefs.show_world_axes = on,
        (key::ONLY_SELECTED, PrefValue::Bool(on)) => prefs.only_selected_material_when_painting = on,
        (key::COMPOSITING, PrefValue::Choice(id)) => prefs.gpu_compositing = id == COMPOSITING_GPU,
        (key::START_PREVIEW, PrefValue::Bool(on)) => prefs.material_start_preview = on,
        (key::ROTATION_SPEED, PrefValue::Float(value)) => prefs.rotation_speed = camera_speed(value),
        (key::ZOOM_SPEED, PrefValue::Float(value)) => prefs.zoom_speed = camera_speed(value),
        (key::ZOOM_INVERSE, PrefValue::Bool(on)) => prefs.zoom_inverse = on,
        (key::WHEEL_SPEED, PrefValue::Float(value)) => prefs.wheel_speed = camera_speed(value),
        (key::WHEEL_INVERSE, PrefValue::Bool(on)) => prefs.wheel_inverse = on,
        (key::ZOOM_AXIS, PrefValue::Choice(id)) => prefs.zoom_axis = ZoomAxis::ALL.into_iter().find(|axis| axis.label() == id).unwrap_or_default(),
        (key::SAVE_PREPROCESSED, PrefValue::Bool(on)) => prefs.save_preprocessed_scene_files = on,
        (key::LIVE_PREVIEW_BAKING, PrefValue::Bool(on)) => prefs.live_preview_baking = on,
        (key::GPU_RAYTRACING, PrefValue::Bool(on)) => prefs.gpu_raytracing = on,
        #[cfg(not(target_arch = "wasm32"))]
        (key::WORK_THREADS, PrefValue::Int(threads)) => prefs.work_threads = work_threads_stored(count(threads, u32::MAX), shown.cores),
        #[cfg(not(target_arch = "wasm32"))]
        (key::RESERVED_CORES, PrefValue::Int(cores)) => prefs.reserved_cores = count(cores, u32::MAX),
        #[cfg(not(target_arch = "wasm32"))]
        (key::SAVE_RAM, PrefValue::Int(percent)) => prefs.save_ram_percent = count(percent.min(100), 100),
        (key::PROJECT_OPEN_LIMIT, PrefValue::Int(gib)) => prefs.project_open_limit_gib = count(gib, u32::MAX).max(1),
        (key::UNDO_STEPS, PrefValue::Int(steps)) => prefs.undo_history_steps = count(steps, u32::MAX),
        (key::RECENT_PROJECTS, PrefValue::Int(limit)) => prefs.recent_projects_limit = count(limit, u16::MAX),
        #[cfg(not(target_arch = "wasm32"))]
        (key::AUTOSAVE, PrefValue::Int(minutes)) => prefs.autosave_minutes = count(minutes, u32::MAX),
        // Viewport Scaling offers only Auto, and the reference rows the app lacks are disabled
        _ => {}
    }
}

/// Draws the General page's custom row `key`; returns whether it changed the working copy.
fn general_row(host: &mut SettingsHost<'_>, ui: &mut Ui, key: &str) -> bool {
    match key {
        key::BACKGROUND => background_row(host, ui),
        key::GPU_BUDGET => {
            use craft::ui::choice::Checkbox;
            use craft::ui::contract::FieldLayout;
            use craft::ui::form::Field;

            let stored = host.draft.prefs.gpu_memory_budget_mb;
            // Auto is the stored 0; the box beside the field says so, as production's did
            let auto = stored == 0;
            let mut next = None;
            Row::new().show(ui, |ui, _| {
                Field::new(tr("Auto GPU memory budget")).id_salt("gpu_auto").layout(FieldLayout::After).show(ui, |ui, _| {
                    if let Some(on) = Checkbox::new(Bind::given(auto)).show(ui).events.landed().copied() {
                        next = Some(if on { 0 } else { CHOSEN_GPU_MEMORY_START_MB });
                    }
                });
                let shown = (!auto).then(|| f64::from(stored));
                let field = NumberField::new(tr("GPU memory budget"), Bind::given(shown))
                    .automatic(true)
                    .whole_only(true)
                    .range(1.0..=f64::from(u32::MAX))
                    .unit(tr("MB"))
                    .enabled(!auto)
                    .show(ui);
                if let Some(value) = field.edit.events.landed().copied() {
                    next = Some(budget_mib(value).unwrap_or(0));
                }
            });
            let changed = next.is_some_and(|next| next != stored);
            if let Some(next) = next {
                host.draft.prefs.gpu_memory_budget_mb = next;
            }
            changed
        }
        key::LOCAL_CACHE => local_cache_row(host, ui),
        key::CACHE_BUDGET => cache_budget_row(host, ui),
        key::PREVIEW_SHADER => {
            let _ = Button::new(tr("Select a preview shader")).detail(tr("(default)")).enabled(false).show(ui);
            false
        }
        #[cfg(not(target_arch = "wasm32"))]
        key::DATA_FOLDER => {
            let before = host.draft.prefs.data_folder.clone();
            let row = PathRow::new(tr("Data folder"), Bind::bound(&mut host.draft.prefs.data_folder))
                .placeholder(Label::from(host.shown.data_folder_default.clone()))
                .button(tr("Choose the data folder"))
                .browse_look(BrowseLook::Icon)
                .show(ui);
            host.ask_data_folder |= row.browse;
            host.draft.prefs.data_folder != before
        }
        key::GPU_RAYTRACING_NOTE => {
            let _ = Notice::new(Tone::Bad, tr(GPU_RAYTRACING_UNAVAILABLE)).layout(NoticeLayout::Inline).show(ui);
            false
        }
        _ => false,
    }
}

/// The Background color row: for the top then the bottom side, a colour well and an eyedropper that picks the side's
/// colour from the screen, answered on a later pass through the app's screen pick ([`show`]).
fn background_row(host: &mut SettingsHost<'_>, ui: &mut Ui) -> bool {
    let mut changed = false;
    let setup = crate::color_bar::picker_setup(host.app.picker_space, host.app.picker_model);
    Row::new().show(ui, |ui, _| {
        for (index, side) in BACKGROUND_SIDES.into_iter().enumerate() {
            let name = tr(side);
            let current = PickedColor::rgb(Srgba::from_linear_rgb(host.draft.prefs.background[index]));
            let well = ColorPopover::new(name, Bind::given(current)).picker(&setup).show(ui);
            if let Some(picked) = well.events.value() {
                let linear = picked.color.to_linear_rgb();
                changed |= linear != host.draft.prefs.background[index];
                host.draft.prefs.background[index] = linear;
            }
            if let Some(space) = well.space {
                host.app.picker_space = space;
            }
            if let Some(model) = well.model {
                host.app.picker_model = Some(model);
            }

            let label = trf("Pick the {overlay} Color from the Screen", &[("overlay", &name)]);
            let eyedropper = IconButton::new(IconId::new("eyedropper")).label(label).id_salt(("eyedropper", index)).show(ui);
            if clicked(&eyedropper) || matches!(well.screen_pick, Some(ScreenPickGesture::Clicked)) {
                host.app.screen_pick.arm(background_owner(index));
            }
        }
    });
    changed
}

/// The Local cache directory row: the folder typed over the default it shows, and "R", which goes back to the default.
fn local_cache_row(host: &mut SettingsHost<'_>, ui: &mut Ui) -> bool {
    let before = host.draft.prefs.local_cache_directory.clone();
    #[cfg(not(target_arch = "wasm32"))]
    let placeholder = Label::from(host.shown.local_cache_default.clone());
    #[cfg(target_arch = "wasm32")]
    let placeholder = Label::from("");
    Row::new().sizing(Sizing::FillWidth).show(ui, |ui, _| {
        let _ = TextField::new(tr("Local cache directory"), Bind::bound(&mut host.draft.prefs.local_cache_directory))
            .placeholder(placeholder.clone())
            .sizing(Sizing::FillWidth)
            .id_salt("folder")
            .show(ui);
        // Screen readers hear what the single letter does
        let reset = Button::new(format!("R, {}", tr("Reset to the default folder")))
            .painted("R")
            .tooltip(TooltipSpec::new(Label::from(tr("Reset to the default folder"))))
            .id_salt("reset")
            .show(ui);
        if clicked(&reset) {
            host.draft.prefs.local_cache_directory.clear();
        }
    });
    host.draft.prefs.local_cache_directory != before
}

/// The Local cache budget row: "−" and "+" over the cap, and the cap typed in MB, empty for Auto.
fn cache_budget_row(host: &mut SettingsHost<'_>, ui: &mut Ui) -> bool {
    let before = host.draft.prefs.cache_budget_mib;
    Row::new().show(ui, |ui, _| {
        let step = |icon: &'static str, glyph: &str, words: &'static str| {
            IconButton::new(IconId::new(icon)).label(format!("{glyph}, {}", tr(words))).tooltip(TooltipSpec::new(Label::from(tr(words)))).id_salt(icon)
        };
        if clicked(&step("minus", "−", "Smaller cache budget").show(ui)) {
            host.draft.prefs.cache_budget_mib = smaller_cache_budget(host.draft.prefs.cache_budget_mib);
        }
        if clicked(&step("plus", "+", "Larger cache budget").show(ui)) {
            let held_mib = texturecraft_engine::compose::cache_budget::ledger().held_bytes().div_ceil(1 << 20);
            let held_mib = u32::try_from(held_mib).unwrap_or(u32::MAX).max(1);
            host.draft.prefs.cache_budget_mib = larger_cache_budget(host.draft.prefs.cache_budget_mib, held_mib);
        }

        // A saved 0 shows as Auto: no cap
        let shown = host.draft.prefs.cache_budget_mib.filter(|&mib| mib > 0).map(f64::from);
        let field =
            NumberField::new(tr("Local cache budget (in MB)"), Bind::given(shown)).automatic(true).whole_only(true).range(1.0..=f64::from(u32::MAX)).show(ui);
        if let Some(next) = field.edit.events.landed().copied() {
            host.draft.prefs.cache_budget_mib = budget_mib(next);
        }
    });
    host.draft.prefs.cache_budget_mib != before
}

/// The logical CPUs and free RAM, read once a second while Settings is open (not every frame).
#[cfg(not(target_arch = "wasm32"))]
fn settings_resources(ctx: &egui::Context) -> (u32, u64) {
    let id = egui::Id::unique("settings_resources");
    let now = ctx.input(|input| input.time);
    ctx.request_repaint_after(std::time::Duration::from_secs(1));

    if let Some((sampled_at, cores, available_ram_bytes)) = ctx.data(|data| data.get_temp::<(f64, u32, u64)>(id))
        && (0.0..1.0).contains(&(now - sampled_at))
    {
        return (cores, available_ram_bytes);
    }

    let (cores, available_ram_bytes) = snipetexture_engine::formats::available_save_resources();
    let cores = u32::try_from(cores).unwrap_or(u32::MAX);
    ctx.data_mut(|data| data.insert_temp(id, (now, cores, available_ram_bytes)));
    (cores, available_ram_bytes)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn feedback_control_preferences_survive_confirming_an_open_draft() {
        let context = egui::Context::default();
        let session = snipetexture_engine::Session::closed().unwrap();
        let mut app = SnipeTextureApp::new(&eframe::CreationContext::_new_kittest(context.clone()), session);
        let mut draft = SettingsDraft::of(&app);
        draft.keymap.insert("file.save".into(), "Ctrl+Alt+S".into());
        draft.library_name = "Studio".into();
        draft.prefs.autosave_minutes = 30;
        app.ui.windows.settings = true;
        app.ui.windows.settings_draft = Some(draft);

        let layout = serde_json::json!({"layout": "Only3D"});
        assert_eq!(crate::control::handle(&mut app, &context, "ui.set", &layout)["ok"], true);
        assert_eq!(app.ui.windows.settings_draft.as_ref().unwrap().prefs.autosave_minutes, 30);

        let prefs = serde_json::json!({"prefs": {"gpu_raytracing": false}});
        assert_eq!(crate::control::handle(&mut app, &context, "ui.set", &prefs)["ok"], true);
        let draft = app.ui.windows.settings_draft.take().unwrap();
        assert_eq!(draft.prefs.autosave_minutes, 30, "an unrelated control update keeps the pending interval");
        assert_eq!(draft.library_name, "Studio");
        apply(&mut app, draft);

        assert!(!app.ui.prefs.gpu_raytracing, "confirming Settings keeps the control update");
        assert_eq!(app.ui.prefs.autosave_minutes, 30, "confirming Settings applies the pending interval");
        assert_eq!(app.ui.keymap.get("file.save").map(String::as_str), Some("Ctrl+Alt+S"));
    }

    #[test]
    fn feedback_control_refreshes_changed_preferences_in_an_open_draft() {
        let context = egui::Context::default();
        let session = snipetexture_engine::Session::closed().unwrap();
        let mut app = SnipeTextureApp::new(&eframe::CreationContext::_new_kittest(context.clone()), session);
        app.ui.prefs.language = "fr".into();
        let mut draft = SettingsDraft::of(&app);
        draft.prefs.autosave_minutes = 30;
        draft.prefs.language = "ja".into();
        draft.prefs.data_folder = "pending-data".into();
        app.ui.windows.settings = true;
        app.ui.windows.settings_draft = Some(draft);

        let invalid = serde_json::json!({"prefs": {"autosave_minutes": -1}});
        assert_eq!(crate::control::handle(&mut app, &context, "ui.set", &invalid)["ok"], false);
        assert_eq!(app.ui.prefs.autosave_minutes, Prefs::default().autosave_minutes);
        assert_eq!(app.ui.windows.settings_draft.as_ref().unwrap().prefs.autosave_minutes, 30);

        let update = serde_json::json!({"prefs": {"autosave_minutes": 45}});
        assert_eq!(crate::control::handle(&mut app, &context, "ui.set", &update)["ok"], true);
        let draft = app.ui.windows.settings_draft.take().unwrap();

        assert_eq!(draft.prefs.autosave_minutes, 45, "the external change takes precedence for the same field");
        assert_eq!(draft.prefs.language, Prefs::default().language, "an omitted field reset by the request counts as a change");
        assert_eq!(draft.prefs.data_folder, "pending-data", "an unchanged live field keeps its pending edit");
    }

    #[test]
    fn feedback_changing_the_autosave_interval_reschedules_the_deadline() {
        let context = egui::Context::default();
        let session = snipetexture_engine::sample_session(128, 32).unwrap();
        let mut app = SnipeTextureApp::new(&eframe::CreationContext::_new_kittest(context), session);
        app.session.modified = true;
        app.ui.prefs.autosave_minutes = 120;
        app.last_time = 10.0;
        app.next_autosave = 120.0 * 60.0;
        let mut draft = SettingsDraft::of(&app);
        draft.prefs.autosave_minutes = 1;

        apply(&mut app, draft);

        assert_eq!(app.next_autosave, 70.0, "the new interval starts at the current frame time");
        app.last_time = 20.0;
        let draft = SettingsDraft::of(&app);
        apply(&mut app, draft);
        assert_eq!(app.next_autosave, 70.0, "an unchanged interval keeps the deadline");
    }

    #[test]
    fn max_cpu_threads_shows_every_thread_at_the_slider_end_and_keeps_it_as_every_thread() {
        let cores = 8;

        assert_eq!(work_threads_shown(0, cores), cores, "every thread is the slider's end");
        assert_eq!(work_threads_shown(64, cores), cores, "a larger machine's choice stays inside this one");
        assert_eq!(work_threads_stored(cores, cores), 0, "the end follows any machine's core count");
        assert_eq!(work_threads_stored(work_threads_shown(3, cores), cores), 3);
    }

    #[test]
    fn a_folder_answer_cannot_edit_a_reopened_settings_window() {
        let session = snipetexture_engine::Session::closed().unwrap();
        let context = egui::Context::default();
        let mut app = SnipeTextureApp::new(&eframe::CreationContext::_new_kittest(context), session);
        let folder = std::path::PathBuf::from("chosen-folder");
        app.file_dialogs.set_override(Some(Box::new(move |_| crate::file_dialogs::Answer::Paths(vec![folder.clone()]))));
        app.ui.windows.settings = true;

        // The window that asked takes the answer
        app.ui.windows.settings_draft = Some(SettingsDraft::of(&app));
        ask_folder(&mut app);
        assert!(app.framework_host.files().pending_pick().is_some(), "the folder dialog is open");
        answer(&mut app, "answered-folder");
        assert_eq!(app.ui.windows.settings_draft.as_ref().unwrap().prefs.data_folder, "answered-folder");

        // A window opened again after the ask does not
        app.ui.windows.settings_draft = Some(SettingsDraft::of(&app));
        let before = app.ui.windows.settings_draft.as_ref().unwrap().prefs.data_folder.clone();
        ask_folder(&mut app);
        app.ui.windows.settings_draft = Some(SettingsDraft::of(&app));
        answer(&mut app, "chosen-folder");

        assert!(app.framework_host.files().pending_pick().is_none(), "the answer ends the ask");
        assert_eq!(app.ui.windows.settings_draft.unwrap().prefs.data_folder, before);
    }
}
