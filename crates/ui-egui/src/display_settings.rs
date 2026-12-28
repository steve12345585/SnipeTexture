//! The Display Settings panel: the view mode, then environment, camera, post effect and viewer settings as sections a tab strip jumps between

use egui::{RichText, Ui};
use egui_phosphor::regular as ic;
use serde_json::json;
use snipetexture_engine::ViewMode;
use snipetexture_engine::camera_cmds::DEFAULT_CAMERA;
use snipetexture_engine::core::ToneMapping;
use snipetexture_engine::core::project::{DisplaySettings, EnvAlignment, ShadowMode};

use crate::SnipeTextureApp;
use crate::i18n::tr;
use crate::project_form::NOT_AVAILABLE;

/// The page's sections, in the reference's tab order
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Part {
    Environment,
    Camera,
    PostEffects,
    Render,
    Visualization,
}

/// The tabs of the page: each section's title and icon
fn sections() -> [JumpSection<Part>; 5] {
    let section = |key, title: &'static str, icon: &'static str| JumpSection::new(key, tr(title), IconId::new(icon).into());
    [
        section(Part::Environment, "Environment settings", "mountains"),
        section(Part::Camera, "Camera settings", "video_camera"),
        section(Part::PostEffects, "Post effects", "function"),
        section(Part::Render, "Render settings", "cube"),
        section(Part::Visualization, "Visualization settings", "checkerboard"),
    ]
}

/// What the greyed wireframe color shows: the 3D wireframe's gray; the color is not settable yet
const WIREFRAME_COLOR_SHOWN: Srgba = Srgba { r: 89.0 / 255.0, g: 89.0 / 255.0, b: 89.0 / 255.0, a: 1.0 };

/// The Display Settings panel body (a dock tab or rail popup)
pub(crate) fn body(app: &mut SnipeTextureApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(tr("View mode"));
        crate::viewport::view_mode_picker(app, ui, "display_view_mode", ui.available_width());
    });

/// The Display Settings panel body (a dock tab or rail popup), which the dock group scrolls; `jumped` is the section the
/// strip's tab click asked for in this pass
pub(crate) fn body(app: &mut TextureCraftApp, ui: &mut Ui, jumped: Option<&Part>) {
    let mut import_hdr = false;
    page_section(ui, Part::Environment, "Environment settings", jumped, |ui| import_hdr |= environment(app, ui));
    page_section(ui, Part::Camera, "Camera settings", jumped, |ui| camera(app, ui));
    // The Post effects section is its own caption: it folds and carries the reset
    let _ = JumpTabs::section(ui, &Part::PostEffects, jumped, None, |ui| post_effects(app, ui));
    page_section(ui, Part::Render, "Render settings", jumped, |ui| render_settings(app, ui));
    page_section(ui, Part::Visualization, "Visualization settings", jumped, |ui| visualization(app, ui));

    if import_hdr {
        let ctx = ui.ctx().clone();
        crate::web_files::import_environment(app, &ctx);
    }
}

/// Take the panel's edited display settings: the camera's field of view follows, and the layers
/// Baked Lighting Environment lights composite again when the environment turned or changed
fn apply_display(app: &mut SnipeTextureApp, display: DisplaySettings) {
    if display.fov != app.session.doc.project.display.fov {
        app.session.camera.fov = display.fov;
        if let Some(glide) = &mut app.camera_glide {
            glide.from.fov = display.fov;
            glide.to.fov = display.fov;
        }
    }

    let before = std::mem::replace(&mut app.session.doc.project.display, display);
    snipetexture_engine::view_cmds::relight_environment(&mut app.session, &before.environment, before.env_rotation);
    app.session.mark_modified();
}

/// A sub-heading inside a section, as the reference's "Environment" and "Shadows"
fn sub_heading(ui: &mut Ui, text: &str) {
    let tokens = Tokens::get(ui.ctx());
    ui.add_space(4.0);
    ui.label(RichText::new(text).color(tokens.text_strong));
}

/// Rows indented under a sub-heading
fn indented(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(ROW_INDENT);
        ui.vertical(add);
    });
}

/// Sets one display field (or a few) through `display.set`, which relights the layers the environment lights and
/// marks the view for a redraw
fn set(app: &mut TextureCraftApp, params: Value) {
    app.run("display.set", params);
}

/// The tooltip of a row that cannot work yet, shown while it is disabled
fn unavailable() -> TooltipSpec {
    TooltipSpec::new(tr(NOT_AVAILABLE)).disabled_text(tr(NOT_AVAILABLE))
}

/// A slider row over `shown`: the edited value, if the pass edited it. The value is stored as `f32` and edited as `f64`,
/// so only an edit event's value goes back.
fn slider(ui: &mut Ui, label: &'static str, shown: f32, range: RangeInclusive<f64>, decimals: usize, enabled: bool, tip: Option<&'static str>) -> Option<f32> {
    let mut value = f64::from(shown);
    let mut field =
        SliderField::new(tr(label), Bind::bound(&mut value), range).typed_decimals(decimals).field_decimals(FieldDecimals::Fixed(decimals)).enabled(enabled);
    if let Some(tip) = tip {
        field = field.tooltip(tr(tip));
    }
    field.show(ui).value().map(|edited| *edited as f32)
}

/// A percent row over a fraction (0..1) shown as 0..100: the edited fraction
fn percent(ui: &mut Ui, label: &'static str, fraction: f32, enabled: bool) -> Option<f32> {
    let mut value = f64::from(fraction) * 100.0;
    let out = SliderField::new(tr(label), Bind::bound(&mut value), 0.0..=100.0)
        .unit_kind(UnitKind::Percent)
        .typed_decimals(0)
        .field_decimals(FieldDecimals::Fixed(0))
        .enabled(enabled)
        .show(ui);
    out.value().map(|edited| (*edited / 100.0).clamp(0.0, 1.0) as f32)
}

/// A check box row: the edited state
fn checkbox(ui: &mut Ui, label: &'static str, on: bool, enabled: bool, tip: Option<&'static str>) -> Option<bool> {
    let mut check = Checkbox::new(Bind::given(on)).label(tr(label)).enabled(enabled);
    if let Some(tip) = tip {
        check = check.tooltip(tr(tip));
    }
    check.show(ui).value().copied()
}

/// A choice row over `entries`: the picked value
fn choice<T: craft::behavior::Value + 'static>(ui: &mut Ui, label: &'static str, current: T, entries: &[Entry<T>], enabled: bool) -> Option<T> {
    Select::new(tr(label), Bind::given(current), entries).enabled(enabled).show(ui).events.committed().cloned()
}

/// Environment and Shadows, greyed while a mesh map shows (it ignores lighting); true when Import HDR was picked
fn environment(app: &mut SnipeTextureApp, ui: &mut Ui, display: &mut DisplaySettings) -> bool {
    let mesh_map_shown = matches!(app.session.view, ViewMode::MeshMap(_));
    ui.add_enabled_ui(!mesh_map_shown, |ui| {
        let mut import_hdr = false;
        sub_heading(ui, tr("Environment"));
        indented(ui, |ui| {
            import_hdr = crate::environment_picker::show(app, ui, display);
            unavailable::checkbox(ui, false, tr("Override environment map color space"));
            unavailable::greyed(ui, |ui| {
                egui::ComboBox::from_id_salt("env_color_space").width(ui.available_width()).selected_text(tr("Auto")).show_ui(ui, |_| {})
            });
            percent_slider(ui, tr("Environment Opacity"), &mut display.env_opacity);
            slider(ui, tr("Environment Exposure (EV)"), &mut display.env_exposure, -10.0..=10.0, 2);
            percent_slider(ui, tr("Environment Blur"), &mut display.env_blur);
            slider(ui, tr("Environment Rotation"), &mut display.env_rotation, 0.0..=360.0, 0);
            combo(ui, tr("Environment Alignment"), tr(display.env_alignment.label()), |ui| {
                for alignment in EnvAlignment::ALL {
                    ui.selectable_value(&mut display.env_alignment, alignment, tr(alignment.label()));
                }
            });
        });

        // The check box inside is named "Cast shadows" too, so the group takes a name of its own
        let _ = Section::fixed(tr("Cast shadows")).description(tr("Cast shadows settings")).show(ui, |ui, _| {
            if let Some(on) = checkbox(ui, "Cast shadows", display.shadows, true, Some("Key light (shadow-casting light, direct only)")) {
                set(app, json!({"shadows": on}));
            }
            // The shadow settings work only while shadows are on
            let modes: Vec<Entry<ShadowMode>> = ShadowMode::ALL.into_iter().map(|mode| Entry::new(mode, tr(mode.label()).to_owned())).collect();
            if let Some(mode) = choice(ui, "Computation mode", display.shadow_mode, &modes, display.shadows) {
                set(app, json!({"shadowMode": mode.id()}));
            }
            if let Some(opacity) = percent(ui, "Shadows opacity", display.shadow_opacity, display.shadows) {
                set(app, json!({"shadowOpacity": opacity}));
            }
        });
    });
    import_hdr
}

/// The camera preset and its restore, the lens, the saved cameras and depth of field
fn camera(app: &mut SnipeTextureApp, ui: &mut Ui, display: &mut DisplaySettings) {
    let current = snipetexture_engine::camera_cmds::current(&app.session);
    let names: Vec<String> = app.session.doc.project.cameras.iter().map(|camera| camera.name.clone()).collect();
    let shown = current.and_then(|index| names.get(index)).map_or(tr(DEFAULT_CAMERA), String::as_str).to_string();
    ui.horizontal(|ui| {
        ui.label(tr("Preset"));
        let restore_width = ui.spacing().interact_size.x * 1.5;
        egui::ComboBox::from_id_salt("display_camera_preset").width((ui.available_width() - restore_width).max(60.0)).selected_text(shown).show_ui(ui, |ui| {
            if ui.selectable_label(current.is_none(), tr(DEFAULT_CAMERA)).clicked() {
                app.run("camera.select", json!({}));
            }
            for (index, name) in names.iter().enumerate() {
                if ui.selectable_label(current == Some(index), name).clicked() {
                    app.run("camera.select", json!({"index": index}));
                }
            }
        });

        // Back to the preset's own view, after orbiting away from it
        restore |= Button::new(tr("Restore")).tooltip(tr("Return to the preset's view")).show(ui).clicked();
    });
    if let Some(picked) = picked {
        app.run("camera.select", picked.map_or_else(|| json!({}), |index| json!({"index": index})));
    }
    if restore {
        app.run("camera.select", current.map_or_else(|| json!({}), |index| json!({"index": index})));
    }

    if let Some(fov) = slider(ui, "Field of view (deg)", display.fov, 5.0..=120.0, 0, true, None) {
        // A running camera glide takes the edited value too (`settle_camera_glide`), so it does not end on the old one
        set(app, json!({"fov": fov}));
    }
    if let Some(ortho) = checkbox(ui, "Orthographic", app.session.camera.ortho, true, None) {
        app.run("camera.set", json!({"ortho": ortho}));
    }
    let tones = [Entry::new(ToneMapping::Linear, tr("Linear").to_owned()), Entry::new(ToneMapping::AcesFilmic, tr("ACES filmic").to_owned())];
    if let Some(tone) = choice(ui, "Tone mapping", display.tone_mapping, &tones, true) {
        let id = match tone {
            ToneMapping::Linear => "linear",
            ToneMapping::AcesFilmic => "aces",
        };
        set(app, json!({"toneMapping": id}));
    }
    cameras(app, ui);

    let _ = Section::fixed(tr("Depth of field")).show(ui, |ui, _| {
        if let Some(on) = checkbox(ui, "Depth of field (viewport and Rendering mode)", display.dof.enabled, true, None) {
            set(app, json!({"dof": {"enabled": on}}));
        }
        // Focus distance's range follows the orbit distance each pass: an input, not carried state
        let far = f64::from((app.session.camera.distance * 4.0).max(display.dof.focus_distance));
        let on = display.dof.enabled;
        let tip = "Depth of the sharp plane along the view (0: the orbit center)";
        if let Some(distance) = slider(ui, "Focus distance", display.dof.focus_distance, 0.0..=far, 2, on, Some(tip)) {
            set(app, json!({"dof": {"focusDistance": distance}}));
        }
        let tip = "Lens size: how quickly things blur away from the focus distance";
        if let Some(aperture) = slider(ui, "Aperture", display.dof.aperture, 0.0..=1.0, 3, on, Some(tip)) {
            set(app, json!({"dof": {"aperture": aperture}}));
        }
        let mut picking = app.picking_focus_distance;
        let out = ToggleButton::new(tr("Pick focus in the viewport"), Bind::bound(&mut picking)).icon(IconId::new("sampler")).enabled(on).show(ui);
        if let Some(now) = out.edit.value() {
            app.picking_focus_distance = *now;
        }
    });
}

/// The camera list: rename (edit the name), view or delete saved and imported cameras, save the
/// current view.
fn cameras(app: &mut SnipeTextureApp, ui: &mut Ui) {
    let current = snipetexture_engine::camera_cmds::current(&app.session);
    let names: Vec<String> = app.session.doc.project.cameras.iter().map(|camera| camera.name.clone()).collect();
    let (mut viewed, mut removed, mut renamed) = (None, None, Vec::new());
    for (index, name) in names.iter().enumerate() {
        let _ = Row::new().show(ui, |ui, _| {
            if IconButton::new(IconId::new("video_camera")).label(tr("View through this camera")).selected(current == Some(index)).show(ui).clicked() {
                viewed = Some(index);
            }
            // The field keeps an in-progress name until it commits (Enter or leaving it): the name goes in as a given
            // value, so the typing run is the field's own until the commit comes out
            let field = TextField::new(format!("{} {}", tr("Camera name"), index + 1), Bind::given(name.clone())).show(ui);
            if let Some(committed) = field.events.committed() {
                renamed.push((index, committed.trim().to_owned()));
            }
            if IconButton::new(IconId::new("trash")).label(tr("Delete this camera")).show(ui).clicked() && removed.is_none() {
                removed = Some(index);
            }
        });
    }

    if let Some(index) = viewed {
        app.run("camera.select", json!({"index": index}));
    }
    // A rename commits before a deletion in the same pass shifts the rows it names
    for (index, to) in renamed {
        if !to.is_empty() && names.get(index).is_some_and(|name| *name != to) {
            app.run("camera.rename", json!({"index": index, "to": to}));
        }
    }
    if let Some(index) = removed {
        app.run("camera.remove", json!({"index": index}));
    }

    if Button::new(tr("Save view as camera")).icon(IconId::new("plus")).show(ui).clicked() {
        app.run("camera.add", json!({}));
    }
}

/// The post effects switch and amounts, with a reset on their header
fn post_effects(app: &mut TextureCraftApp, ui: &mut Ui) {
    // The switch gates all four amounts (the engine has one switch for the group); each amount 0 leaves that effect out
    let display = app.session.doc.project.display.clone();
    let fields = |d: &DisplaySettings| (d.post_effects, d.bloom, d.vignette, d.sharpen, d.grain);
    let defaults = DisplaySettings::default();
    let changed = fields(&display) != fields(&defaults);
    let mut reset = false;
    let _ = Section::new(tr("Post effects"))
        .initially_open(false)
        .controls(|ui, _| {
            reset = IconButton::new(IconId::new("reset")).label(tr("Post effects: Reset to defaults")).enabled(changed).show(ui).clicked();
        })
        .show(ui, |ui, _| {
            if let Some(on) = checkbox(ui, "Post effects (viewport and Rendering mode)", display.post_effects, true, None) {
                set(app, json!({"postEffects": on}));
            }
            let on = display.post_effects;
            if let Some(glow) = slider(ui, "Glow", display.bloom, 0.0..=1.0, 2, on, Some("Bright areas bleed light into their surroundings")) {
                set(app, json!({"bloom": glow}));
            }
            if let Some(vignette) = slider(ui, "Vignette", display.vignette, 0.0..=1.0, 2, on, Some("Darkens the corners of the view")) {
                set(app, json!({"vignette": vignette}));
            }
            if let Some(sharpen) = slider(ui, "Sharpen", display.sharpen, 0.0..=1.0, 2, on, Some("Brings out fine detail")) {
                set(app, json!({"sharpen": sharpen}));
            }
            if let Some(grain) = slider(ui, "Film grain", display.grain, 0.0..=1.0, 2, on, Some("Adds fine noise over the view")) {
                set(app, json!({"grain": grain}));
            }
        });
    if reset {
        let (post_effects, bloom, vignette, sharpen, grain) = fields(&defaults);
        set(app, json!({"postEffects": post_effects, "bloom": bloom, "vignette": vignette, "sharpen": sharpen, "grain": grain}));
    }
}

/// Temporal anti-aliasing and the viewport texture resolution (an app setting, not the project's)
fn render_settings(app: &mut SnipeTextureApp, ui: &mut Ui, display: &mut DisplaySettings) {
    ui.checkbox(&mut display.taa, tr("Temporal anti-aliasing (refines the 3D view while it is still)"));
    ui.horizontal(|ui| {
        ui.label(tr("Texture resolution"));
        for (value, label) in [(0_u8, tr("Full")), (1, tr("Half")), (2, tr("Quarter"))] {
            ui.selectable_value(&mut app.ui.prefs.viewport_texture, value, label);
        }
    })
    .response
    .on_hover_text(tr(
        "Size of the textures the viewport shows: lower uses less GPU memory with large texture sets. Painting and export keep full resolution.",
    ));
}

/// The mesh wireframe and the single-channel views
fn visualization(app: &mut SnipeTextureApp, ui: &mut Ui, display: &mut DisplaySettings) {
    sub_heading(ui, tr("Mesh wireframe"));
    indented(ui, |ui| {
        // One switch for the mesh edges in the 3D view and the UV edges in the 2D view
        if let Some(on) = checkbox(ui, "Show mesh wireframe", app.ui.mesh_wireframe, true, None) {
            app.ui.mesh_wireframe = on;
        }
        let _ = Swatch::new(tr("Wireframe color"), WIREFRAME_COLOR_SHOWN).enabled(false).tooltip(unavailable()).show(ui);
        if let Some(opacity) = slider(ui, "Wireframe opacity", app.ui.wireframe_opacity, 0.0..=100.0, 0, true, None) {
            app.ui.wireframe_opacity = opacity;
        }
    });
    let solo_unlit = app.session.doc.project.display.solo_unlit;
    if let Some(on) = checkbox(ui, "Display solo view without lighting (unlit)", solo_unlit, true, None) {
        set(app, json!({"soloUnlit": on}));
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    use super::*;

    fn display_harness() -> Harness<'static, SnipeTextureApp> {
        let session = snipetexture_engine::sample_session(128, 32).unwrap();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1600.0, 1200.0))
            .with_step_dt(0.01)
            .with_context_setup(crate::framework::install_headless)
            .build_eframe(|cc| SnipeTextureApp::new(cc, session));
        harness.state_mut().ui.prefs.language = "en".into();
        // Display sits in the icon column: it shows in its flyout, as Window ▸ Display Settings opens it
        crate::docking::open_panel(harness.state_mut(), crate::docking::Panel::Display);
        harness.run_steps(4);
        harness.get_by_role_and_label(egui::Role::Tab, "Camera settings").click();
        harness.run_steps(25);
        harness
    }

    /// Focuses the slider field named `label` and presses `key` on it
    fn press_on(harness: &mut Harness<'static, TextureCraftApp>, label: &str, key: egui::Key) {
        harness.get_by_role_and_label(egui::Role::Slider, label).focus();
        harness.run_steps(2);
        harness.key_press(key);
        harness.run_steps(3);
    }

    #[test]
    fn feedback_editing_fov_during_a_glide_keeps_the_new_value() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut harness = display_harness();
        let app = harness.state_mut();
        app.run("camera.set", json!({"yaw": 70, "pitch": 30})).unwrap();
        app.run("camera.view.front", json!({})).unwrap();
        assert!(app.camera_glide.is_some());

        press_on(&mut harness, "Field of view (deg)", egui::Key::End);
        let edited = harness.state().session.doc.project.display.fov;
        assert_ne!(edited, DisplaySettings::default().fov, "the slider changed");
        harness.run_steps(40);

        let camera = harness.state().session.camera;
        assert_eq!(camera.fov, edited, "the finished glide keeps the edited FOV");
        assert!(camera.yaw.abs() < 1e-5, "the glide reaches the front view");
    }

    #[test]
    fn feedback_deleting_an_earlier_camera_keeps_the_later_rename() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut harness = display_harness();
        for name in ["First", "Second", "Third"] {
            harness.state_mut().run("camera.add", json!({"name": name})).unwrap();
        }
        harness.run_steps(4);

        let second = harness.get_all_by_role(egui::Role::TextInput).find(|node| node.value().as_deref() == Some("Second")).unwrap();
        second.click();
        harness.run_steps(2);
        harness.event(egui::Event::Text("Edited".into()));
        harness.run_steps(2);
        let edited = harness.get_all_by_role(egui::Role::TextInput).find_map(|node| node.value().filter(|text| text.contains("Edited"))).unwrap();
        // Delete the earlier row while the rename is in progress: the click takes the focus to the delete button, so
        // the field commits its rename in the same pass that the deletion shifts the rows. The harness runs a frame
        // per queued event, so no second event can join that pass.
        harness
            .get_all_by_role_and_label(egui::Role::Button, "Delete this camera")
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .unwrap()
            .click_accesskit();
        for _ in 0..4 {
            harness.step();
        }

        let names: Vec<_> = harness.state().session.doc.project.cameras.iter().map(|camera| camera.name.as_str()).collect();
        assert_eq!(names, [edited.as_str(), "Third"]);
    }

    /// The panel's turned environment composites the layers Baked Lighting Environment lights
    /// again, as `display.set` does: the CPU material keeps the old light otherwise
    #[test]
    fn a_turned_environment_on_the_panel_relights_the_layers_lit_by_it() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut harness = display_harness();
        let app = harness.state_mut();
        app.run("layer.add.fill", json!({})).unwrap();
        app.run("effect.add.filter", json!({"target": "content", "filter": "bakedLightingEnvironment"})).unwrap();
        let revisions = |app: &SnipeTextureApp| app.session.caches.iter().map(|cache| cache.material_revision).collect::<Vec<_>>();
        let before = revisions(app);

        let rotation = app.session.doc.project.display.env_rotation;
        harness.get_by_role_and_label(egui::Role::Tab, "Environment settings").click();
        harness.run_steps(25);
        press_on(&mut harness, "Environment Rotation", egui::Key::End);
        let app = harness.state();
        assert_ne!(app.session.doc.project.display.env_rotation, rotation, "the panel turned the environment");

        // Only the set holding the lit layer composites again
        let (after, lit) = (revisions(app), app.session.ts());
        let changed: Vec<usize> = before.iter().zip(&after).enumerate().filter(|(_, (before, after))| before != after).map(|(set, _)| set).collect();
        assert_eq!(changed, [lit], "{before:?} {after:?}");
    }
}
