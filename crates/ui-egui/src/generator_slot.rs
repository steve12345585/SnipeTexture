//! The generator picker a generator's slot card opens: picking a kind swaps the generator to it

use craft::behavior::IconId;
use serde_json::json;
use snipetexture_engine::core::GeneratorKind;

use crate::SnipeTextureApp;
use crate::i18n::tr;
use crate::picker_group::PickerGroup;
use crate::picker_tab::PickerTab;
use crate::resource_picker_item::ResourcePickerItem;
use crate::tile_picture::TilePicture;

/// The picker of generator effect `effect` (a `current` generator) under its slot `pick`: a pick runs `effect.set {generator}`
pub(crate) fn picker(app: &mut SnipeTextureApp, pick: &egui::Response, effect: u64, current: GeneratorKind) {
    let ctx = pick.ctx.clone();
    let popup = pick.id.with(("generator_picker", effect));
    if pick.clicked() {
        resource_picker::toggle(&ctx, popup);
    }

    // One kind of resource: one grid in name order, no group captions
    items.sort_by_cached_key(|item| item.label.to_lowercase());
    vec![PickerTab { icon: IconId::new("sparkles"), name: tr("Generators"), groups: vec![PickerGroup { header: None, items }] }]
}

/// Swaps generator effect `effect` (a `current` generator) to the kind `picked` names, when it is another kind
pub(crate) fn pick_kind(app: &mut TextureCraftApp, effect: u64, current: GeneratorKind, picked: &str) {
    if picked != current.id() {
        app.run("effect.set", json!({"effect": effect, "generator": picked}));
    }
}
