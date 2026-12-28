//! The dialog that adds and removes a texture set's channels: every channel by group, ticked when the set has it

mod footer_layout;

use egui::{Align2, CornerRadius, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use egui_phosphor::regular as icon;
use serde_json::json;
use snipetexture_engine::core::{Channel, ChannelGroup, TextureSet};

use self::footer_layout::FooterLayout;
use crate::SnipeTextureApp;
use crate::i18n::tr;

/// The columns, left to right, and the groups each lists; the User group splits into two columns of its own
const COLUMNS: [&[ChannelGroup]; 4] = [
    &[ChannelGroup::Base, ChannelGroup::Specular, ChannelGroup::Transmission, ChannelGroup::Subsurface],
    &[ChannelGroup::Coat, ChannelGroup::Sheen, ChannelGroup::Emission, ChannelGroup::ThinFilm],
    &[ChannelGroup::Geometry, ChannelGroup::Miscellaneous],
    &[ChannelGroup::User],
];

/// The automation field of "Apply to all Texture Sets"; every other field is a channel id
const ALL_SETS: &str = "allSets";

/// The Channels dialog on texture set `ts` of mesh `mesh_id`: each channel's tick (indexed like [`Channel::ALL`]) and
/// whether Apply goes to every set
pub(crate) struct ChannelsDialog {
    ts: usize,
    ticked: Vec<bool>,
    all_sets: bool,
    mesh_id: u64,
}

impl ChannelManager {
    fn id() -> egui::Id {
        egui::Id::unique("channel_manager")
    }

    /// Open the dialog on texture set `ts`, ticked as the set is
    pub(crate) fn open(app: &SnipeTextureApp, opener: &egui::Response, ts: usize) {
        let Some(set) = app.session.doc.project.texture_sets.get(ts) else { return };
        let manager = ChannelManager::new(set, ts, app.session.mesh_id, opener.id);
        opener.ctx.data_mut(|data| data.insert_temp(Self::id(), Some(manager)));
    }

    fn new(set: &TextureSet, ts: usize, mesh_id: u64, opener: egui::Id) -> Self {
        let ticked = Channel::ALL.iter().map(|c| set.has_channel(*c)).collect();
        ChannelManager { ts, ticked, all_sets: false, mesh_id, opener }
    }

    /// The open dialog, if any; Apply runs one `textureSet.channels`
    pub(crate) fn show(app: &mut SnipeTextureApp, ctx: &egui::Context) {
        let Some(mut manager) = ctx.data(|data| data.get_temp::<Option<ChannelManager>>(Self::id())).flatten() else {
            // The opener can receive focus again once the modal layer has left egui's focus order
            if ctx.memory(|memory| memory.top_modal_layer().is_none())
                && let Some(opener) = ctx.data_mut(|data| data.remove_temp::<Option<egui::Id>>(Self::id().with("opener")).flatten())
            {
                ctx.memory_mut(|memory| memory.request_focus(opener));
            }
            return;
        };

        if manager.mesh_id != app.session.mesh_id || manager.ts >= app.session.set_count() {
            ctx.data_mut(|data| data.remove::<Option<ChannelManager>>(Self::id()));
            return;
        }

        let opening = ctx.memory(|memory| memory.top_modal_layer().is_none());
        let tokens = Tokens::get(ctx);
        let frame = egui::Frame::new()
            .fill(tokens.panel)
            .stroke(Stroke::new(1.0, tokens.button_border))
            .corner_radius(CornerRadius::same(DIALOG_RADIUS))
            .inner_margin(0);
        let modal = egui::Modal::new(Self::id().with("modal")).frame(frame).show(ctx, |ui| {
            let width = (ctx.content_rect().width() - 2.0 * EDGE_AIR).clamp(1.0, DIALOG_WIDTH);
            ui.set_width(width);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let footer = FooterLayout::new(ui, &tokens);
            let closed = title_bar(ui, &tokens, opening);
            ui.add_space(BODY_AIR);

            // Reserve room for the title and footer so Apply stays visible
            let window_height = ctx.content_rect().height();
            let room = window_height - TITLE_BAR_HEIGHT - BODY_AIR - FOOTER_AIR - footer.height() - EDGE_AIR;
            let max_height = (window_height * MAX_HEIGHT_SHARE).min(room).max(0.0);
            egui::ScrollArea::both().auto_shrink([false, true]).min_scrolled_height(0.0).max_height(max_height).show(ui, |ui| manager.columns(ui));
            ui.add_space(FOOTER_AIR);
            let (apply, cancel) = manager.footer(ui, &tokens, footer);
            ui.add_space(EDGE_AIR);
            (apply, cancel || closed)
        });

        let (apply, cancel) = modal.inner;
        if apply && let Some(set) = app.session.doc.project.texture_sets.get(manager.ts) {
            let (add, remove) = manager.edits(set);
            if !add.is_empty() || !remove.is_empty() {
                let ids = |list: Vec<Channel>| list.into_iter().map(Channel::id).collect::<Vec<_>>();
                app.run("textureSet.channels", json!({ "ts": manager.ts, "add": ids(add), "remove": ids(remove), "allSets": manager.all_sets }));
            }
        }
        if apply || cancel || modal.should_close() {
            ctx.data_mut(|data| {
                data.remove::<Option<ChannelManager>>(Self::id());
                data.insert_temp(Self::id().with("opener"), Some(manager.opener));
            });
            ctx.request_repaint();
        } else {
            ctx.data_mut(|data| data.insert_temp(Self::id(), Some(manager)));
        }
    }

impl ChannelPick {
    /// The channels to add and to remove: against `set` alone, or for every set the whole ticked list
    fn edits(&self, set: &TextureSet) -> (Vec<Channel>, Vec<Channel>) {
        let ticked = |c: &Channel| self.ticked.get(c.index()).copied().unwrap_or(false);
        let (on, off): (Vec<Channel>, Vec<Channel>) = Channel::ALL.into_iter().partition(ticked);
        if self.all_sets {
            // Other sets may differ from this one: send the whole list so every set ends up the same
            return (on, off.into_iter().filter(|c| *c != Channel::BaseColor).collect());
        }

        (on.into_iter().filter(|c| !set.has_channel(*c)).collect(), off.into_iter().filter(|c| set.has_channel(*c)).collect())
    }
}

impl ChannelsDialog {
    fn new(set: &TextureSet, ts: usize, mesh_id: u64) -> Self {
        let ticked = Channel::ALL.iter().map(|c| set.has_channel(*c)).collect();
        ChannelsDialog { ts, ticked, all_sets: false, mesh_id }
    }

    /// The answer Apply gives with the ticks as they stand
    fn pick(&self) -> ChannelPick {
        ChannelPick { ts: self.ts, ticked: self.ticked.clone(), all_sets: self.all_sets }
    }
}

impl StackDialog for ChannelsDialog {
    type Result = ChannelPick;

    fn id(&self) -> DialogId {
        dialog_id("texturecraft.channels")
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<ChannelPick>> {
        let all_sets = &mut self.all_sets;
        let shown = FormDialog::new(tr("Add or remove channels"), Bind::bound(&mut self.ticked))
            .ok_label(tr("Apply"))
            .closable(true)
            .footer_extra(move |ui| footer(ui, all_sets))
            .show(ui, |ui, _, ticked| {
                columns(ui, ticked);
                true
            });
        match (shown.accepted, shown.closed) {
            (Some(ticked), _) => Some(DialogResult::Ok(ChannelPick { ts: self.ts, ticked, all_sets: self.all_sets })),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }

    fn confirm(&mut self, _: &egui::Context) -> Option<ChannelPick> {
        Some(self.pick())
    }

    fn json_fields(&self) -> Option<Value> {
        let mut fields = serde_json::Map::new();
        fields.insert(ALL_SETS.to_owned(), Value::Bool(self.all_sets));
        for channel in Channel::ALL {
            fields.insert(channel.id().to_owned(), Value::Bool(self.ticked.get(channel.index()).copied().unwrap_or(false)));
        }
        Some(Value::Object(fields))
    }

    fn set_json_field(&mut self, ctx: &egui::Context, field: &str, value: Value) -> Result<(), String> {
        let Some(on) = value.as_bool() else { return Err(FieldRefusal::Rejects(&value).message(field)) };
        if field == ALL_SETS {
            self.all_sets = on;
        } else {
            let channel = Channel::ALL.into_iter().find(|channel| channel.id() == field).ok_or_else(|| FieldRefusal::Unknown.message(field))?;

            // Every set has Base color: its check takes no input
            if channel == Channel::BaseColor {
                return Err(FieldRefusal::Inactive.message(field));
            }
            let tick = self.ticked.get_mut(channel.index()).ok_or_else(|| FieldRefusal::Unknown.message(field))?;
            *tick = on;
        }
        ctx.request_repaint();
        Ok(())
    }
}

/// Opens the Channels dialog on texture set `ts`, ticked as the set is; a Channels dialog already open keeps the input
pub(crate) fn open(app: &mut TextureCraftApp, ctx: &egui::Context, ts: usize) {
    let Some(set) = app.session.doc.project.texture_sets.get(ts) else { return };
    let dialog = ChannelsDialog::new(set, ts, app.session.mesh_id);
    let _ = app.framework_dialogs.open_unless_open_in(ctx, dialog);
}

/// Once per frame after the dialog host: closes a dialog whose set is gone, and runs one `textureSet.channels` for an
/// Apply that changes something
pub(crate) fn poll(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let stale =
        app.framework_dialogs.get::<ChannelsDialog>().is_some_and(|dialog| dialog.mesh_id != app.session.mesh_id || dialog.ts >= app.session.set_count());
    if stale {
        app.framework_dialogs.cancel::<ChannelsDialog>(ctx);
    }
    let Some(DialogResult::Ok(pick)) = app.framework_dialogs.take::<ChannelsDialog>() else { return };
    let Some(set) = app.session.doc.project.texture_sets.get(pick.ts) else { return };
    let (add, remove) = pick.edits(set);
    if add.is_empty() && remove.is_empty() {
        return;
    }
    let ids = |list: Vec<Channel>| list.into_iter().map(Channel::id).collect::<Vec<_>>();
    app.run("textureSet.channels", json!({ "ts": pick.ts, "add": ids(add), "remove": ids(remove), "allSets": pick.all_sets }));
}

/// The groups side by side, a check per channel
fn columns(ui: &mut Ui, ticked: &mut [bool]) {
    Row::new().show(ui, |ui, _| {
        for groups in COLUMNS {
            Stack::new().show(ui, |ui, _| {
                for group in groups {
                    GroupBox::new(tr(group.label()), None).show(ui, |ui, _| {
                        let channels = group.channels();
                        if *group != ChannelGroup::User {
                            for channel in channels {
                                check(ui, ticked, *channel);
                            }
                            return;
                        }

                        // The User group's many rows run in two columns
                        let (first, rest) = channels.split_at(channels.len().div_ceil(2));
                        Row::new().show(ui, |ui, _| {
                            for half in [first, rest] {
                                Stack::new().show(ui, |ui, _| {
                                    for channel in half {
                                        check(ui, ticked, *channel);
                                    }
                                });
                            }
                        });
                    });
                }
            });
        }
    });
}

/// A channel's check, and the "Not used by the shader" mark after it on a material channel the shader ignores
fn check(ui: &mut Ui, ticked: &mut [bool], channel: Channel) {
    let Some(on) = ticked.get(channel.index()).copied() else { return };
    let unread = unread(channel);
    let toggled = Row::new()
        .id_salt(("channel", channel.id()))
        .show(ui, |ui, _| {
            let mut checkbox = Checkbox::new(Bind::given(on)).label(tr(channel.label()));

            // Every set has Base color
            if channel == Channel::BaseColor {
                let reason = tr("Base color can't be removed");
                checkbox = checkbox.enabled(false).tooltip(TooltipSpec::new(reason).disabled_text(reason));
            }
            if unread {
                checkbox = checkbox.description(tr("Not used by the shader"));
            }
            let toggled = checkbox.show(ui).value().copied();
            if unread {
                Icon::new(IconSpec::svg(IconId::new("ban"))).show(ui);
            }
            toggled
        })
        .inner
        .flatten();
    if let (Some(value), Some(tick)) = (toggled, ticked.get_mut(channel.index())) {
        *tick = value;
    }
}

/// A material channel the shader doesn't read. User channels are the user's own data for export: reading them is
/// never the shader's job, so they are never marked
fn unread(channel: Channel) -> bool {
    !channel.is_shaded() && !ChannelGroup::User.channels().contains(&channel)
}

/// "Apply to all Texture Sets", then the legend of the "Not used by the shader" mark
fn footer(ui: &mut Ui, all_sets: &mut bool) {
    Row::new().show(ui, |ui, _| {
        Checkbox::new(Bind::bound(&mut *all_sets)).label(tr("Apply to all Texture Sets")).show(ui);
        Icon::new(IconSpec::svg(IconId::new("ban"))).show(ui);
        Text::new(tr("Not used by the shader")).shade(Shade::Muted).show(ui);
    });
}

#[cfg(test)]
mod tests {
    use snipetexture_engine::core::{Channel, TextureSet};

    use super::ChannelsDialog;

    fn set() -> TextureSet {
        snipetexture_engine::sample_session(128, 64).map(|s| s.doc.project.texture_sets[0].clone()).unwrap()
    }

    #[test]
    fn apply_sends_only_what_the_ticks_changed() {
        let set = set();
        let mut manager = ChannelsDialog::new(&set, 0, 0);
        assert_eq!(manager.pick().edits(&set), (vec![], vec![]), "an untouched dialog changes nothing");

        manager.ticked[Channel::Ior.index()] = true;
        manager.ticked[Channel::Height.index()] = false;
        assert!(set.has_channel(Channel::Height));
        assert_eq!(manager.pick().edits(&set), (vec![Channel::Ior], vec![Channel::Height]));
    }

    #[test]
    fn apply_to_all_sets_sends_the_whole_list_but_never_removes_base_color() {
        // Another set may lack a channel this one has: only the full list makes every set match
        let set = set();
        let mut manager = ChannelsDialog::new(&set, 0, 0);
        manager.all_sets = true;
        let (add, remove) = manager.pick().edits(&set);
        assert!(set.channels.iter().all(|(c, _)| add.contains(c)));
        assert_eq!(add.len() + remove.len(), Channel::ALL.len(), "every channel is sent one way or the other");
        assert!(!remove.contains(&Channel::BaseColor) && !remove.iter().any(|c| set.has_channel(*c)));
    }
}
