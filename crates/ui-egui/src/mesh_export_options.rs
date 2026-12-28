//! File > Export Mesh asks for the mesh export options first; Export then leads to the file choice

use craft::behavior::IconId;
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{Bind, FieldLayout, Props as _, Show as _, ShowContainer as _, TooltipSpec};
use craft::ui::dialog::Dialog;
use craft::ui::display::Icon;
use craft::ui::form::Field;
use craft::ui::primitives::IconSpec;
use craft::ui::sections::{DialogRole, FooterButton};
use egui::Ui;

use crate::SnipeTextureApp;
use crate::i18n::tr;
use crate::theme::Tokens;
use crate::unavailable;

/// Value of the "Without displacement/tessellation" choice, the only one SnipeTexture offers.
const WITHOUT_DISPLACEMENT: u8 = 1;
/// Value of the "With displacement/tessellation" choice.
const WITH_DISPLACEMENT: u8 = 2;
/// Index of the Export button in the dialog's `buttons` array, which `DialogOutput::picked` reports.
const EXPORT: usize = 0;

/// The prompt, while File > Export Mesh waits on it
pub(crate) fn show(app: &mut SnipeTextureApp, ctx: &egui::Context) {
    if app.ui.windows.mesh_export_options != Some(app.session.project_id) {
        app.ui.windows.mesh_export_options = None;
        return;
    }

    let mut open = true;
    let (mut export, mut cancel) = (false, false);
    let mut triangulated = true;
    crate::windows::dialog(ctx, "mesh_export_options", tr("Mesh Export Options"), &mut open).show(ctx, |ui| {
        ui.set_width(DIALOG_WIDTH);

        // SnipeTexture exports the mesh as it is: triangulated, without displacement
        ui.add(egui::RadioButton::new(true, tr("Without displacement/tessellation")));
        option(
            ui,
            &mut triangulated,
            false,
            tr("Apply triangulation"),
            &[
                tr("Splits every face with more than three corners into triangles; triangles stay as they are."),
                tr("SnipeTexture keeps meshes as triangles, so the exported mesh is always triangulated."),
            ],
        );
        option(
            ui,
            &mut app.ui.mesh_recompute_normals,
            true,
            tr("Recompute vertex normals"),
            &[
                tr("Replaces the mesh's vertex normals with newly computed ones in the exported file."),
                tr("On: smooth area-weighted normals from the exported geometry. Off: the project's stored normals. The project itself is not changed."),
            ],
        );
        ui.add_space(GROUP_GAP);
        unavailable::greyed(ui, |ui| ui.add(egui::RadioButton::new(false, tr("With displacement/tessellation"))));
        ui.add_space(8.0);

        // One row keeps the window to its contents; a bare right-to-left layout fills the screen height
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let size = egui::vec2(BUTTON_WIDTH, ui.spacing().interact_size.y);
                export = ui.add(egui::Button::new(tr("Export")).min_size(size)).clicked();
                cancel = ui.add(egui::Button::new(tr("Cancel")).min_size(size)).clicked();
            });
        });

    if output.closed.is_some() || !open {
        app.ui.windows.mesh_export_options = None;
    }
    if output.picked == Some(EXPORT) {
        let ctx = ui.ctx().clone();
        crate::windows::file_action(app, &ctx, "file.exportMesh");
    }
}

/// An option row under the "Without displacement" choice, named `name`: the check box `check` shows, its name after
/// it, the row a child of the radio, and an info icon at the line's end whose tooltip holds the paragraphs `info`,
/// separated by a blank line. The icon is named for its option, so each one is told apart. A row that is not
/// `enabled` shows its name greyed with its greyed check box, as it always did.
fn option(ui: &mut Ui, name: &str, enabled: bool, mut check: impl FnMut(&mut Ui), info: &[&str]) {
    let about = trf("About {option}", &[("option", &name)]);
    let note = info.join("\n\n");
    Field::new(name.to_owned())
        .enabled(enabled)
        .level(1)
        .layout(FieldLayout::After)
        .trailing(move |ui, _| {
            Icon::new(IconSpec::svg(IconId::new("info"))).label(about.clone()).tooltip(TooltipSpec::new(note.clone())).show(ui);
        })
        .show(ui, |ui, _| check(ui));
}
