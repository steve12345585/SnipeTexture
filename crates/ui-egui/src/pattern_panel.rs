//! A pattern's properties under its fill source slot: the Tile Generator's parameters and image inputs

use std::ops::RangeInclusive;

use craft::behavior::EditEvents;
use craft::behavior::IconId;
use craft::theme::TypeRole;
use craft::ui::buttons::Button;
use craft::ui::choice::Switch;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, TooltipSpec};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, FieldDecimals, SliderField, SliderFieldLayout};
use craft::ui::layout::RowAlign;
use craft::ui::layout_components::Row;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::sections::DropAction;
use craft::ui::sections::Section;
use craft::ui::value_drag::AngleDial;
use egui::Ui;
use serde_json::{Value, json};
use snipetexture_engine::core::{
    OutputResolution, Procedural, ProceduralKind, ResolutionMode, TileBlending, TileGenerator, TileInputDistribution, TileShape, TileSizeMode, TileSymmetry,
};

use crate::SnipeTextureApp;
use crate::dock::{image_drop, image_menu};
use crate::i18n::{tr, trf};
use crate::material_sheet::gray_ramp;
use crate::pattern_target::PatternTarget;
use crate::picker_group::PickerGroup;
use crate::picker_tab::PickerTab;
use crate::resource_picker_item::ResourcePickerItem;
use crate::shelf::{Asset, ShelfDrag};
use crate::shelf_drop::{AssetZone, slot_takes};
use crate::tile_edits::TileEdits;
use crate::tile_picture::TilePicture;

/// The pattern scale slider's range (repeats per projection unit)
const SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.1..=100.0;
const CONTRAST_RANGE: std::ops::RangeInclusive<f32> = 0.0..=8.0;

/// The settings of `pattern`: its attributes, resolution, parameters and, for the Tile Generator, its image inputs
pub(crate) fn pattern_properties(app: &mut SnipeTextureApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    let id = |name: &str| format!("pattern_{name}_{}", target.salt);
    section(ui, &id("attributes"), tr("Attributes"), false, |ui| attributes(ui, pattern.kind));
    section(ui, &id("resolution"), tr("Resolution"), false, |ui| resolution(app, ui, target, pattern));
    section(ui, &id("parameters"), tr("Parameters"), true, |ui| {
        seed_row(app, ui, target, pattern);
        match pattern.tile.as_deref() {
            Some(tile) => tile_parameters(app, ui, target, pattern, tile),
            None => pattern_parameters(app, ui, target, pattern),
        }
        restore_row(app, ui, target, pattern);
    });
    if let Some(tile) = pattern.tile.as_deref() {
        section(ui, &id("inputs"), tr("Image inputs"), false, |ui| image_inputs(app, ui, target, pattern, tile));
    }
}

/// A Tile Generator under a slot whose rows already show its scale, contrast, seed and resolution: its own parameters and image inputs
pub(crate) fn tile_generator_sections(app: &mut SnipeTextureApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural, tile: &TileGenerator) {
    let id = |name: &str| format!("pattern_{name}_{}", target.salt);
    Section::new(tr("Parameters")).id_salt(id("parameters")).show(ui, |ui, _| {
        tile_parameters(app, ui, target, pattern, tile);
        restore_row(app, ui, target, pattern);
    });
    Section::new(tr("Image inputs")).initially_open(false).id_salt(id("inputs")).show(ui, |ui, _| image_inputs(app, ui, target, pattern, tile));
}

/// Restore defaults, on the right
fn restore_row(app: &mut SnipeTextureApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr("Restore defaults")).clicked() {
                restore_defaults(app, target, pattern);
            }
        });
    let tip = TooltipSpec::new(tr("Put the parameters and the resolution back to the defaults; the image inputs stay"))
        .disabled_text(tr("The parameters are already the defaults"));
    let clicked = Row::new()
        .fill_width()
        .align(RowAlign::End)
        .show(ui, |ui, _| Button::new(tr("Restore defaults")).enabled(!at_defaults).tooltip(tip.clone()).show(ui).clicks > 0)
        .inner
        .unwrap_or(false);
    if clicked {
        restore_defaults(app, target, pattern);
    }
}

/// Sends `pattern` again (its kind, scale, seed, contrast, balance and invert) with `extra` to its fill
pub(crate) fn send(app: &mut SnipeTextureApp, target: &PatternTarget, pattern: &Procedural, extra: Value) {
    let mut params = target.base.clone();
    let fields = json!({
        "procedural": pattern.kind.label(),
        "scale": pattern.scale,
        "seed": pattern.seed,
        "contrast": pattern.contrast,
        "balance": pattern.balance,
        "invert": pattern.invert,
    });
    if let (Some(params), Value::Object(fields), Value::Object(extra)) = (params.as_object_mut(), fields, extra) {
        params.extend(fields);
        params.extend(extra);
    }
    app.run(target.command, params);
}

/// A select of `entries` on `current`, in a row labelled `label`; the entry picked
fn pick_one<T: Clone + PartialEq + Send + Sync + 'static>(
    ui: &mut Ui,
    label: &'static str,
    current: T,
    entries: &[Entry<T>],
    tip: Option<&'static str>,
) -> Option<T> {
    Field::new(label)
        .show(ui, |ui, _| {
            let mut select = Select::new(label, Bind::given(current.clone()), entries);
            if let Some(tip) = tip {
                select = select.tooltip(tip);
            }
            select.show(ui).value().cloned()
        })
        .inner
        .flatten()
}

/// What the pattern's resolution is based on, the factor applied to it, and the size it comes to
fn resolution(app: &mut SnipeTextureApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    let tokens = Tokens::get(ui.ctx());
    let current = pattern.resolution;
    combo(ui, tr("Resolution"), tr(current.mode.label()), |ui| {
        for mode in ResolutionMode::ALL {
            if ui.selectable_label(mode == current.mode, tr(mode.label())).clicked() {
                send(app, target, pattern, json!({"resolution": format!("{mode:?}")}));
            }
        }
    })
    .on_hover_text(tr("Auto and UV tile use the UV tile's resolution, Texture set the texture set's, Custom a size of its own."));
    if current.mode == ResolutionMode::Custom {
        combo(ui, tr("Size"), format!("{0} × {0}", current.custom), |ui| {
            for size in OutputResolution::CUSTOM_SIZES {
                if ui.selectable_label(size == current.custom, format!("{size} × {size}")).clicked() {
                    send(app, target, pattern, json!({"customResolution": size}));
                }
            }
        });
    }
    combo(ui, tr("Factor"), factor_label(current.factor), |ui| {
        for factor in OutputResolution::FACTORS {
            if ui.selectable_label(factor == current.factor, factor_label(factor)).clicked() {
                send(app, target, pattern, json!({"resolutionFactor": factor}));
            }
        }
    })
    .on_hover_text(tr("Scales the base resolution: below 1 the pattern is drawn coarser and smoothed back up."));

    let Ok(texture_set) = app.session.doc.project.texture_set(app.session.ts()) else { return };
    let size_label = output_size_label(&current, texture_set);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Output size")).color(tokens.text_dim));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(size_label));
    });
}

/// The seed with a button that picks a new one and a pencil that opens a field to type it
fn seed_row(app: &mut SnipeTextureApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    let typing_id = ui.make_persistent_id(("pattern_seed_typing", &target.salt));
    let mut typing = ui.data(|data| data.get_temp::<bool>(typing_id)).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.label(tr("Seed"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.selectable_label(typing, ic::PENCIL_SIMPLE).on_hover_text(tr("Type the seed")).clicked() {
                typing = !typing;
            }
            if typing {
                let mut typed = pattern.seed;
                let field = ui.add(egui::DragValue::new(&mut typed).speed(1.0));
                if field.changed() {
                    let merge = field.dragged() && !field.drag_started();
                    send(app, target, &Procedural { seed: typed, ..pattern.clone() }, json!({"merge": merge}));
                }
            } else if ui.button(tr("Random")).on_hover_text(trf("Seed {seed}", &[("seed", &pattern.seed)])).clicked() {
                send(app, target, &Procedural { seed: random_seed(pattern.seed), ..pattern.clone() }, json!({}));
            }
        });
    });
    ui.data_mut(|data| data.insert_temp(typing_id, typing));
}

/// Scale, contrast and invert of a pattern other than the Tile Generator
fn pattern_parameters(app: &mut SnipeTextureApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    let mut edited = pattern.clone();
    let invert_edit = ui.checkbox(&mut edited.invert, tr("Invert")).changed().then_some(false);
    let scale_edit = slider_edit(ui, tr("Pattern scale"), &mut edited.scale, SCALE_RANGE, 1);
    let contrast_edit = slider_edit(ui, tr("Contrast"), &mut edited.contrast, CONTRAST_RANGE, 2);
    if let Some(merge) = invert_edit.or(scale_edit).or(contrast_edit) {
        send(app, target, &edited, json!({"merge": merge}));
    }
}

/// Puts the pattern's parameters and resolution back to the defaults of its kind; its image inputs stay
fn restore_defaults(app: &mut SnipeTextureApp, target: &PatternTarget, pattern: &Procedural) {
    let defaults = Procedural::new(pattern.kind);
    let mut extra = json!({
        "resolution": format!("{:?}", defaults.resolution.mode),
        "customResolution": defaults.resolution.custom,
        "resolutionFactor": defaults.resolution.factor,
    });

    // The images stay: Restore defaults puts back the parameters, not the inputs
    if let Some(tile) = pattern.tile.as_deref() {
        extra["tileDefaults"] = json!(true);
        extra["tile"] = json!({"inputs": tile.inputs, "backgroundImage": tile.background_image});
    }
    send(app, target, &defaults, extra);
}

/// A slider on a 0–1 style setting `key`
fn slider(ui: &mut Ui, edits: &mut TileEdits, label: &'static str, key: &str, value: f32, range: RangeInclusive<f32>) {
    let range = f64::from(*range.start())..=f64::from(*range.end());
    for (proposed, merge) in slide(ui, label, f64::from(value), range, 2) {
        edits.set(key, json!(proposed as f32), merge);
    }
}

/// A whole-number slider on `key`
fn count(ui: &mut Ui, edits: &mut TileEdits, label: &'static str, key: &str, value: u32, range: RangeInclusive<u32>) {
    let range = f64::from(*range.start())..=f64::from(*range.end());
    for (proposed, merge) in slide(ui, label, f64::from(value), range, 0) {
        edits.set(key, json!(proposed.round() as u32), merge);
    }
}

/// Two sliders for one `[horizontal, vertical]` setting `key`
fn pair(ui: &mut Ui, edits: &mut TileEdits, labels: [&'static str; 2], key: &str, value: [f32; 2], range: RangeInclusive<f32>) {
    let range = f64::from(*range.start())..=f64::from(*range.end());
    let mut shown = value;
    for (axis, label) in labels.into_iter().enumerate() {
        for (proposed, merge) in slide(ui, label, f64::from(value[axis]), range.clone(), 2) {
            shown[axis] = proposed as f32;
            edits.set(key, json!(shown), merge);
        }
    }
}

/// A switch on `key`
fn check(ui: &mut Ui, edits: &mut TileEdits, label: &'static str, key: &str, value: bool) {
    if let Some(on) = switch(ui, label, value) {
        edits.set(key, json!(on), false);
    }
}

/// An angle in degrees on `key`: a slider with a dial beside it
fn angle(ui: &mut Ui, edits: &mut TileEdits, label: &'static str, key: &str, degrees: f32) {
    let mut dial = EditEvents::new();
    let slider = Field::new(label)
        .trailing(|ui, _| dial = AngleDial::new(Bind::given(f64::from(degrees))).label(label).range(0.0..=360.0).show(ui).events)
        .show(ui, |ui, _| {
            SliderField::new(label, Bind::given(f64::from(degrees)), 0.0..=360.0)
                .layout(SliderFieldLayout::Inline)
                .step(1.0)
                .field_decimals(FieldDecimals::Fixed(0))
                .show(ui)
                .edit
                .events
        })
        .inner
        .unwrap_or_default();
    for (proposed, merge) in folded(ui.ctx(), &slider).into_iter().chain(folded(ui.ctx(), &dial)) {
        edits.set(key, json!(proposed as f32), merge);
    }
}

/// A gray from black to white with a button that inverts it
fn gray(ui: &mut Ui, edits: &mut TileEdits, label: &'static str, key: &str, value: f32) {
    if let Some((picked, merge)) = gray_ramp(ui, label, value, 0.0..=1.0) {
        edits.set(key, json!(picked), merge);
    }
}

/// A select of `choices`, sent by their saved names
fn choice<T: Copy + PartialEq + std::fmt::Debug + Send + Sync + 'static>(
    ui: &mut Ui,
    edits: &mut TileEdits,
    label: &'static str,
    key: &str,
    current: T,
    choices: &[T],
    name: fn(T) -> &'static str,
) {
    let entries: Vec<_> = choices.iter().map(|&option| Entry::new(option, tr(name(option)))).collect();
    if let Some(picked) = pick_one(ui, label, current, &entries, None) {
        edits.set(key, json!(format!("{picked:?}")), false);
    }
}

/// The Tile Generator's settings, in the reference app's sections
fn tile_parameters(app: &mut SnipeTextureApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural, tile: &TileGenerator) {
    let mut edits = TileEdits::default();
    let mut invert = pattern.invert;
    if let Some(on) = switch(ui, tr("Invert"), invert) {
        invert = on;
        edits.merge = Some(false);
    }
    slider(ui, &mut edits, tr("Position"), "position", tile.position, 0.0..=1.0);
    slider(ui, &mut edits, tr("Contrast"), "contrast", tile.contrast, 0.0..=1.0);
    let mut amount = tile.amount;
    for (axis, label) in [tr("X amount"), tr("Y amount")].into_iter().enumerate() {
        let range = f64::from(*TileGenerator::AMOUNT.start())..=f64::from(*TileGenerator::AMOUNT.end());
        for (proposed, merge) in slide(ui, label, f64::from(tile.amount[axis]), range, 0) {
            amount[axis] = proposed.round() as u32;
            edits.set("amount", json!(amount), merge);
        }
    }
    check(ui, &mut edits, tr("Non-square expansion"), "nonSquareExpansion", tile.non_square_expansion);

    let id = |name: &str| format!("tile_{name}_{}", target.salt);
    Section::new(tr("Pattern")).level(1).initially_open(false).id_salt(id("pattern")).show(ui, |ui, _| shape_section(ui, &mut edits, tile));
    Section::new(tr("Size")).level(1).initially_open(false).id_salt(id("size")).show(ui, |ui, _| size_section(ui, &mut edits, tile));
    Section::new(tr("Position")).level(1).initially_open(false).id_salt(id("position")).show(ui, |ui, _| position_section(ui, &mut edits, tile));
    Section::new(tr("Rotation")).level(1).initially_open(false).id_salt(id("rotation")).show(ui, |ui, _| {
        angle(ui, &mut edits, tr("Rotation"), "rotation", tile.rotation);
        slider(ui, &mut edits, tr("Rotation random"), "rotationRandom", tile.rotation_random, 0.0..=1.0);
    });
    Section::new(tr("Color")).level(1).initially_open(false).id_salt(id("color")).show(ui, |ui, _| color_section(ui, &mut edits, tile));

    if let Some(merge) = edits.merge {
        let edited = (invert != pattern.invert).then(|| Procedural { invert, ..pattern.clone() });
        send(app, target, edited.as_ref().unwrap_or(pattern), json!({"tile": Value::Object(edits.settings), "merge": merge}));
    }
}

/// The shape each tile draws and how it is turned and mirrored
fn shape_section(ui: &mut Ui, edits: &mut TileEdits, tile: &TileGenerator) {
    choice(ui, edits, tr("Type"), "shape", tile.shape, &TileShape::ALL, TileShape::label);
    for (index, (label, size)) in [tr("Resolution X"), tr("Resolution Y")].into_iter().zip(tile.shape_resolution).enumerate() {
        let entries: Vec<_> = TileGenerator::SHAPE_RESOLUTIONS.into_iter().map(|option| Entry::new(option, option.to_string())).collect();
        if let Some(picked) = pick_one(ui, label, size, &entries, None) {
            let mut resolution = tile.shape_resolution;
            if let Some(side) = resolution.get_mut(index) {
                *side = picked;
            }
            edits.set("shapeResolution", json!(resolution), false);
        }
    }
    slider(ui, edits, tr("Specific"), "specific", tile.specific, 0.0..=1.0);
    angle(ui, edits, tr("Angle"), "shapeAngle", tile.shape_angle);
    slider(ui, edits, tr("Scale"), "shapeScale", tile.shape_scale, 0.0..=1.0);
    pair(ui, edits, [tr("Size X"), tr("Size Y")], "shapeSize", tile.shape_size, 0.0..=1.0);
    count(ui, edits, tr("Tiling"), "shapeTiling", tile.shape_tiling, TileGenerator::SHAPE_TILING);
    check(ui, edits, tr("Rotation 45°"), "shapeDiagonal", tile.shape_diagonal);
    check(ui, edits, tr("Non-square expansion"), "shapeNonSquareExpansion", tile.shape_non_square_expansion);
    choice(ui, edits, tr("Input distribution"), "inputDistribution", tile.input_distribution, &TileInputDistribution::ALL, TileInputDistribution::label);
    let turns: Vec<_> = (0..4u8).map(|turns| Entry::new(turns, format!("{}°", u32::from(turns) * 90))).collect();
    if let Some(turns) = pick_one(ui, tr("Rotation"), tile.quarter_turns, &turns, None) {
        edits.set("quarterTurns", json!(turns), false);
    }
    slider(ui, edits, tr("Rotation random"), "quarterTurnRandom", tile.quarter_turn_random, 0.0..=1.0);
    check(ui, edits, tr("Quincunx flip"), "quincunxFlip", tile.quincunx_flip);
    slider(ui, edits, tr("Symmetry random"), "symmetryRandom", tile.symmetry_random, 0.0..=1.0);
    choice(ui, edits, tr("Symmetry mode"), "symmetry", tile.symmetry, &TileSymmetry::ALL, TileSymmetry::label);
}

/// How big each shape is: the controls of its size mode, then scale and its randomness
fn size_section(ui: &mut Ui, edits: &mut TileEdits, tile: &TileGenerator) {
    choice(ui, edits, tr("Size mode"), "sizeMode", tile.size_mode, &TileSizeMode::ALL, TileSizeMode::label);
    pair(ui, edits, [tr("Middle size horizontal"), tr("Middle size vertical")], "middleSize", tile.middle_size, 0.0..=1.0);
    match tile.size_mode {
        TileSizeMode::NormalInterstice => {
            // Each axis's gap, then its randomness, as the reference lists them
            let (mut gap, mut random) = (tile.interstice, tile.interstice_random);
            let labels = [(tr("Interstice X"), tr("Interstice X random")), (tr("Interstice Y"), tr("Interstice Y random"))];
            for (axis, (gap_label, random_label)) in labels.into_iter().enumerate() {
                for (value, merge) in slide(ui, gap_label, f64::from(tile.interstice[axis]), 0.0..=1.0, 2) {
                    gap[axis] = value as f32;
                    edits.set("interstice", json!(gap), merge);
                }
                for (value, merge) in slide(ui, random_label, f64::from(tile.interstice_random[axis]), 0.0..=1.0, 2) {
                    random[axis] = value as f32;
                    edits.set("intersticeRandom", json!(random), merge);
                }
            }
        }
        TileSizeMode::NormalSize => pair(ui, edits, [tr("Size X"), tr("Size Y")], "size", tile.size, 0.0..=1.0),

        // The shape is the largest square its cell holds: no size of its own
        TileSizeMode::KeepRatio => {}
        TileSizeMode::Absolute => pair(ui, edits, [tr("Size X"), tr("Size Y")], "sizeAbsolute", tile.size_absolute, 0.0..=1.0),
        TileSizeMode::Pixel => pair(ui, edits, [tr("Size X"), tr("Size Y")], "sizePixel", tile.size_pixel, 0.0..=TileGenerator::MAX_SIZE_PIXELS),
    }
    if matches!(tile.size_mode, TileSizeMode::Absolute | TileSizeMode::Pixel) {
        pair(ui, edits, [tr("Size random X"), tr("Size random Y")], "sizeRandom", tile.size_random, 0.0..=1.0);
    }
    slider(ui, edits, tr("Scale"), "scale", tile.scale, 0.0..=TileGenerator::MAX_SCALE);
    slider(ui, edits, tr("Scale random"), "scaleRandom", tile.scale_random, 0.0..=1.0);
    count(ui, edits, tr("Scale random seed"), "scaleRandomSeed", tile.scale_random_seed, 0..=TileGenerator::MAX_RANDOM_SEED);
}

/// Where each shape sits: the row offset, its randomness and the shift of the whole grid
fn position_section(ui: &mut Ui, edits: &mut TileEdits, tile: &TileGenerator) {
    slider(ui, edits, tr("Offset"), "offset", tile.offset, 0.0..=1.0);
    slider(ui, edits, tr("Offset random"), "offsetRandom", tile.offset_random, 0.0..=1.0);
    count(ui, edits, tr("Offset random seed"), "offsetRandomSeed", tile.offset_random_seed, 0..=TileGenerator::MAX_RANDOM_SEED);
    check(ui, edits, tr("Vertical offset"), "verticalOffset", tile.vertical_offset);
    pair(ui, edits, [tr("Position random X"), tr("Position random Y")], "positionRandom", tile.position_random, 0.0..=1.0);
    pair(ui, edits, [tr("Global offset X"), tr("Global offset Y")], "globalOffset", tile.global_offset, 0.0..=1.0);
}

/// Each shape's brightness, the tiles hidden and how overlapping shapes combine
fn color_section(ui: &mut Ui, edits: &mut TileEdits, tile: &TileGenerator) {
    gray(ui, edits, tr("Color"), "color", tile.color);
    slider(ui, edits, tr("Luminance random"), "luminanceRandom", tile.luminance_random, 0.0..=1.0);
    check(ui, edits, tr("Luminance by number"), "luminanceByNumber", tile.luminance_by_number);
    check(ui, edits, tr("Luminance by scale"), "luminanceByScale", tile.luminance_by_scale);
    check(ui, edits, tr("Checker mask"), "checkerMask", tile.checker_mask);
    check(ui, edits, tr("Horizontal mask"), "horizontalMask", tile.horizontal_mask);
    check(ui, edits, tr("Vertical mask"), "verticalMask", tile.vertical_mask);
    slider(ui, edits, tr("Random mask"), "randomMask", tile.random_mask, 0.0..=1.0);
    check(ui, edits, tr("Invert mask"), "invertMask", tile.invert_mask);
    choice(ui, edits, tr("Blending"), "blending", tile.blending, &TileBlending::ALL, TileBlending::label);
    gray(ui, edits, tr("Background"), "background", tile.background);
    slider(ui, edits, tr("Global opacity"), "opacity", tile.opacity, 0.0..=1.0);
    check(ui, edits, tr("Reverse rendering order"), "reverseOrder", tile.reverse_order);
}

/// The images the Tile Generator can draw in its tiles, and the one under them
fn image_inputs(app: &mut SnipeTextureApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural, tile: &TileGenerator) {
    let tokens = Tokens::get(ui.ctx());
    let mut inputs = tile.inputs.clone();
    let mut changed = false;
    for index in 0..TileGenerator::MAX_INPUTS {
        let current = inputs.get(index).cloned();
        let label = trf("Pattern input {number}", &[("number", &(index + 1))]);
        if let Some(picked) = input_slot(app, ui, label, current.as_deref(), &format!("{}_{index}", target.salt)) {
            match (picked, inputs.get_mut(index)) {
                (Some(name), Some(slot)) => *slot = name,
                (Some(name), None) => inputs.push(name),
                (None, Some(_)) => {
                    inputs.remove(index);
                }
                (None, None) => {}
            }
            changed = true;
        }

        // Inputs fill in order: one empty slot after the last image
        if current.is_none() {
            break;
        }
    }
    if changed {
        send(app, target, pattern, json!({"tile": {"inputs": inputs}}));
    }
    if let Some(picked) = input_slot(app, ui, tr("Background"), tile.background_image.as_deref(), &format!("{}_background", target.salt)) {
        send(app, target, pattern, json!({"tile": {"backgroundImage": picked}}));
    }
    if tile.shape != TileShape::Image {
        Text::new(tr("The pattern inputs are drawn when the shape type is Custom image input.")).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
    }
}

/// One image input: its name and image, a menu to pick another and a button that empties it. `Some(pick)` when changed (`None`: emptied)
fn input_slot(app: &mut SnipeTextureApp, ui: &mut Ui, label: &str, current: Option<&str>) -> Option<Option<String>> {
    let tokens = Tokens::get(ui.ctx());
    let mut picked = None;
    let group = ui.group(|ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).strong());
                ui.label(RichText::new(current.unwrap_or(tr("Empty"))).size(NOTE_FONT_SIZE).color(tokens.text_dim));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if current.is_some() && ui.button(ic::X).on_hover_text(tr("Empty this input")).clicked() {
                    picked = Some(None);
                }
                ui.menu_button(ic::IMAGE, |ui| {
                    if let Some(name) = image_menu(app, ui) {
                        picked = Some(Some(name));
                    }
                })
                .response
                .on_hover_text(tr("Pick an image"));
            });
        });
    });
    let dropped = slot.output.dropped.and_then(|drag| match drag.asset {
        Asset::Texture(name) => Some(name),
        _ => None,
    });
    let out = slot.inner;
    // The one action row is Import...
    if out.as_ref().is_some_and(|out| out.action == Some(0)) {
        crate::menus::invoke(app, ui.ctx(), "resource.import");
    }
    match (dropped, out) {
        (Some(name), _) => Some(Some(name)),
        (None, Some(out)) if out.cleared => Some(None),
        (None, Some(out)) => out.picked.map(Some),
        (None, None) => None,
    }
}
