//! The Channels panel's Value cells (CHL-50..57, 97..99): each channel
//! type shows and edits its value its own way.
//!
//! - Numbers (units, min/max clamp): the shared channel field with
//!   drag-scrubbing off (CHL-51, 57, 58).
//! - Booleans read "True" / "False"; one click flips (CHL-52).
//! - Choices (item enums, user Choice channels): the label and a drop
//!   arrow; a click opens the list under the cell (CHL-53).
//! - Strings: click to type, Enter commits, Esc cancels (CHL-55, UIC-51).
//! - Item links: the item's name or "(none)", a drop list with a filter
//!   (CHL-56, UIC-42).
//! - Dividers: a greyed "Divider", no value (CHL-99).
//!
//! A merged row sets every listed item (CHL-32) as one undo step
//! ([`Operandi::channels_list_run`]). A locked channel (CHL-97) or a driven
//! one (CHL-98) is greyed and refuses edits.
use crate::anim::channel_row::{DRIVEN, set_line};
use crate::value_display::MIXED;
use crate::*;
use operandi_core::animation::{self, ChannelKey};
use operandi_core::channels::{self, ChannelType, Target};
use operandi_core::rig::UserType;

/// Values closer than this read as equal for "(mixed)" (CHL-31).
const SAME_VALUE: f64 = 1e-9;
/// A drop list longer than this gets a filter field (UIC-42).
const FILTER_FROM: usize = 8;
/// The drop list scrolls past this height.
const LIST_HEIGHT: f32 = 320.;
/// Half the width of the drop arrow, and its height.
const ARROW_HALF: f32 = 4.;
const ARROW_HEIGHT: f32 = 3.5;
/// Space kept right of the text for the drop arrow.
const ARROW_ROOM: f32 = 14.;
/// Why a locked channel's value is greyed (CHL-97).
const LOCKED: &str = "Locked";
/// The label for "no item" in a link's drop list (CHL-56).
const NONE: &str = "(none)";

/// How a channel's value is shown and edited here.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ValueKind {
    Number,
    Bool,
    /// The choice labels, in order (the value is the index).
    Choice(Vec<String>),
    Text,
    ItemRef,
    Divider,
}

/// One edit of a channel's value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Edit {
    /// Stored units (radians, 0-1 fractions, 1/0 for a boolean).
    Number(f64),
    /// A choice's index.
    Index(usize),
    Text(String),
    Item(Option<u64>),
}

/// The kind of `key`'s value.
pub(crate) fn value_kind(scene: &operandi_core::Scene, key: &ChannelKey) -> ValueKind {
    if let Some(u) = scene.animation.rig.user_channel(key.item, &key.channel) {
        return match u.ty {
            UserType::Divider => ValueKind::Divider,
            UserType::String => ValueKind::Text,
            UserType::Boolean => ValueKind::Bool,
            UserType::Choice => ValueKind::Choice(u.choices.clone()),
            _ => ValueKind::Number,
        };
    }
    if key.transform_part().is_some() || key.layer_id().is_some() {
        return if crate::anim::channel_row::kind(scene, key).boolean {
            ValueKind::Bool
        } else {
            ValueKind::Number
        };
    }
    let base = key.channel.split('.').next().unwrap_or("");
    match channels::find(scene, Target::Item(key.item), base).map(|c| c.ty) {
        Some(ChannelType::Bool) => ValueKind::Bool,
        Some(ChannelType::Text) => ValueKind::Text,
        Some(ChannelType::ItemRef) => ValueKind::ItemRef,
        Some(ChannelType::Enum(names)) => {
            ValueKind::Choice(names.iter().map(|n| (*n).to_string()).collect())
        }
        _ => ValueKind::Number,
    }
}

/// Whether `key` is locked (CHL-84, 97). Provisional stub: the lock
/// command is built in the row-menu lane; its saved state is read here.
pub(crate) fn channel_locked(_scene: &operandi_core::Scene, _key: &ChannelKey) -> bool {
    false
}

/// Why `key` can't be edited here (CHL-97, 98), if it can't.
pub(crate) fn refusal(scene: &operandi_core::Scene, key: &ChannelKey) -> Option<&'static str> {
    if channel_locked(scene, key) {
        Some(LOCKED)
    } else if operandi_core::rig::driven_by(scene, key.item, &key.channel).is_some() {
        Some(DRIVEN)
    } else {
        None
    }
}

/// Whether the name and value of this row draw greyed: every channel of it
/// refuses edits, or it is a divider (CHL-97..99).
pub(crate) fn greyed(scene: &operandi_core::Scene, keys: &[ChannelKey]) -> bool {
    value_kind(scene, &keys[0]) == ValueKind::Divider
        || keys.iter().all(|k| refusal(scene, k).is_some())
}

/// The item's name, or "(none)" (CHL-56).
fn item_label(scene: &operandi_core::Scene, id: Option<u64>) -> String {
    id.map_or_else(
        || NONE.to_string(),
        |id| {
            scene
                .item(id)
                .map_or_else(|| "(missing)".to_string(), |i| i.name.clone())
        },
    )
}

/// The text a non-number value shows now (CHL-50).
pub(crate) fn shown_text(scene: &operandi_core::Scene, key: &ChannelKey) -> Option<String> {
    let kind = value_kind(scene, key);
    let user = scene.animation.rig.user_channel(key.item, &key.channel);
    match kind {
        ValueKind::Divider => Some("Divider".into()),
        ValueKind::Number => animation::read(scene, key).map(|v| format!("{v}")),
        ValueKind::Bool => {
            animation::read(scene, key).map(|v| if v >= 0.5 { "True" } else { "False" }.to_string())
        }
        ValueKind::Choice(names) => {
            let i = animation::read(scene, key)?.round().max(0.) as usize;
            Some(names.get(i).cloned().unwrap_or_default())
        }
        ValueKind::Text => match user {
            Some(u) => Some(u.text.clone()),
            None => channels::get(scene, Target::Item(key.item), &key.channel).ok(),
        },
        ValueKind::ItemRef => {
            let text = channels::get(scene, Target::Item(key.item), &key.channel).ok()?;
            Some(item_label(scene, text.trim().parse().ok()))
        }
    }
}

/// A command-line argument holding free text: quoted (the line splitter
/// has no escape, so a quote inside becomes an apostrophe).
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "'"))
}

/// The command line that makes `edit` of `key`, one undo step. `None` when
/// the edit doesn't fit the channel.
pub(crate) fn edit_line(
    scene: &operandi_core::Scene,
    key: &ChannelKey,
    edit: &Edit,
) -> Option<String> {
    let (item, c) = (key.item, &key.channel);
    let user = scene.animation.rig.user_channel(item, c).is_some();
    Some(match edit {
        Edit::Number(v) => set_line(scene, key, *v),
        Edit::Index(i) if user => {
            format!("operandi.rig.userChannelSet item:{item} name:{c} value:{i}")
        }
        Edit::Index(i) => {
            let ValueKind::Choice(names) = value_kind(scene, key) else {
                return None;
            };
            format!(
                "item.channel item:{item} name:{c} value:{}",
                quoted(names.get(*i)?)
            )
        }
        Edit::Text(t) if user => {
            format!(
                "operandi.rig.userChannelSet item:{item} name:{c} text:{}",
                quoted(t)
            )
        }
        Edit::Text(t) => format!("item.channel item:{item} name:{c} value:{}", quoted(t)),
        Edit::Item(id) => format!(
            "item.channel item:{item} name:{c} value:{}",
            id.map_or_else(|| "none".to_string(), |i| i.to_string())
        ),
    })
}

/// The lines that set every editable key in `keys` to `edit` (CHL-32);
/// locked and driven ones are skipped (CHL-97, 98).
pub(crate) fn edit_lines(
    scene: &operandi_core::Scene,
    keys: &[ChannelKey],
    edit: &Edit,
) -> Vec<String> {
    keys.iter()
        .filter(|k| refusal(scene, k).is_none())
        .filter_map(|k| edit_line(scene, k, edit))
        .collect()
}

/// Whether the keys of a merged row read differently (CHL-31).
fn is_mixed(scene: &operandi_core::Scene, keys: &[ChannelKey], kind: &ValueKind) -> bool {
    if *kind == ValueKind::Number {
        let values: Vec<Option<f64>> = keys.iter().map(|k| animation::read(scene, k)).collect();
        return values.windows(2).any(|w| match (w[0], w[1]) {
            (Some(a), Some(b)) => (a - b).abs() > SAME_VALUE,
            (a, b) => a.is_some() != b.is_some(),
        });
    }
    let texts: Vec<Option<String>> = keys.iter().map(|k| shown_text(scene, k)).collect();
    texts.windows(2).any(|w| w[0] != w[1])
}

fn paint_arrow(ui: &Ui, c: Pos2, colour: Color32) {
    ui.painter().add(Shape::convex_polygon(
        vec![
            pos2(c.x - ARROW_HALF, c.y - ARROW_HEIGHT / 2.),
            pos2(c.x + ARROW_HALF, c.y - ARROW_HEIGHT / 2.),
            pos2(c.x, c.y + ARROW_HEIGHT / 2.),
        ],
        colour,
        Stroke::NONE,
    ));
}

/// A value cell with a drop arrow; a click opens `options` under it.
/// Answers the index picked this frame (CHL-53, 56, UIC-42).
fn dropdown_cell(
    ui: &mut Ui,
    id: Id,
    shown: &str,
    options: &[String],
    current: Option<usize>,
) -> Option<usize> {
    let rect = ui.max_rect();
    let response = ui.interact(rect, id, Sense::click());
    let colour = if ui.is_enabled() {
        ui.visuals().text_color()
    } else {
        theme::weak_text()
    };
    let text_rect = rect.with_max_x(rect.right() - ARROW_ROOM);
    ui.painter().with_clip_rect(text_rect).text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        shown,
        crate::typography::standard_font(),
        colour,
    );
    paint_arrow(
        ui,
        pos2(rect.right() - ARROW_ROOM / 2., rect.center().y),
        colour,
    );
    if !ui.is_enabled() {
        return None;
    }
    let filter_id = id.with("filter");
    egui::Popup::menu(&response)
        .width(rect.width().max(120.))
        .show(|ui| {
            let mut filter: String = ui.data_mut(|d| d.get_temp(filter_id).unwrap_or_default());
            if options.len() > FILTER_FROM {
                let edit = ui.add(
                    TextEdit::singleline(&mut filter)
                        .hint_text("Filter")
                        .desired_width(f32::INFINITY),
                );
                if !edit.has_focus() && filter.is_empty() {
                    edit.request_focus();
                }
            }
            let needle = filter.to_lowercase();
            let mut picked = None;
            egui::ScrollArea::vertical()
                .max_height(LIST_HEIGHT)
                .show(ui, |ui| {
                    for (i, option) in options.iter().enumerate() {
                        if !needle.is_empty() && !option.to_lowercase().contains(&needle) {
                            continue;
                        }
                        if ui.selectable_label(Some(i) == current, option).clicked() {
                            picked = Some(i);
                        }
                    }
                });
            if picked.is_some() {
                filter.clear();
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(filter_id, filter));
            picked
        })
        .and_then(|r| r.inner)
}

impl Operandi {
    /// The Value cell of a Channels panel row (`keys`: one key, or one per
    /// item of a merged row). The command lines for any edit made this
    /// frame come back; run them with [`Self::channels_list_run`].
    pub(crate) fn channel_value_cell(&mut self, ui: &mut Ui, keys: &[ChannelKey]) -> Vec<String> {
        let scene = &self.editor.scene;
        let kind = value_kind(scene, &keys[0]);
        if kind == ValueKind::Divider {
            ui.add_enabled(false, Label::new("Divider"));
            return Vec::new();
        }
        let mixed = is_mixed(scene, keys, &kind);
        let blocked = keys.iter().all(|k| refusal(scene, k).is_some());
        let why = refusal(scene, &keys[0]);
        let Some(shown) =
            shown_text(scene, &keys[0]).or_else(|| (kind == ValueKind::Number).then(String::new))
        else {
            ui.weak("—");
            return Vec::new();
        };
        if mixed {
            ui.weak("(mixed)");
            if kind == ValueKind::Number {
                return Vec::new();
            }
        }
        let id = Id::new(("channels-value", &keys[0]));
        let edit = match kind {
            ValueKind::Number => {
                let first = keys[0].clone();
                let r =
                    ui.add_enabled_ui(!blocked, |ui| self.channel_field_edit(ui, &first, false));
                if blocked && let Some(why) = why {
                    r.response.on_hover_text(why);
                }
                r.inner.map(Edit::Number)
            }
            ValueKind::Bool => {
                let on = shown == "True";
                let label = if mixed { MIXED } else { &shown };
                let mut r = ui.add_enabled(!blocked, Label::new(label).sense(Sense::click()));
                if let (true, Some(why)) = (blocked, why) {
                    r = r.on_disabled_hover_text(why);
                }
                r.clicked()
                    .then_some(Edit::Number(if on && !mixed { 0. } else { 1. }))
            }
            ValueKind::Choice(names) => {
                let current = animation::read(&self.editor.scene, &keys[0])
                    .map(|v| v.round().max(0.) as usize);
                let label = if mixed { MIXED } else { &shown };
                let r = ui.add_enabled_ui(!blocked, |ui| {
                    dropdown_cell(ui, id, label, &names, current.filter(|_| !mixed))
                });
                r.inner.map(Edit::Index)
            }
            ValueKind::ItemRef => {
                let scene = &self.editor.scene;
                let others: Vec<(u64, String)> = scene
                    .items
                    .iter()
                    .filter(|i| i.id != keys[0].item)
                    .map(|i| (i.id, i.name.clone()))
                    .collect();
                let mut options = vec![NONE.to_string()];
                options.extend(others.iter().map(|(_, n)| n.clone()));
                let current = channels::get(scene, Target::Item(keys[0].item), &keys[0].channel)
                    .ok()
                    .and_then(|t| t.trim().parse::<u64>().ok())
                    .and_then(|id| others.iter().position(|(i, _)| *i == id))
                    .map_or(0, |p| p + 1);
                let label = if mixed { MIXED } else { &shown };
                let r = ui.add_enabled_ui(!blocked, |ui| {
                    dropdown_cell(ui, id, label, &options, (!mixed).then_some(current))
                });
                r.inner
                    .map(|p| Edit::Item(p.checked_sub(1).map(|i| others[i].0)))
            }
            ValueKind::Text => self.text_value_cell(ui, id, &shown, mixed, !blocked),
            ValueKind::Divider => None,
        };
        edit.map(|e| edit_lines(&self.editor.scene, keys, &e))
            .unwrap_or_default()
    }

    /// A string value: click to type; Enter or leaving commits, Esc puts
    /// the old text back (CHL-55, UIC-51).
    fn text_value_cell(
        &mut self,
        ui: &mut Ui,
        id: Id,
        shown: &str,
        mixed: bool,
        enabled: bool,
    ) -> Option<Edit> {
        let start = if mixed { "" } else { shown };
        let mut text: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_else(|| start.to_string()));
        let r = ui.add_enabled(
            enabled,
            TextEdit::singleline(&mut text)
                .hint_text(if mixed { MIXED } else { "" })
                .desired_width(f32::INFINITY),
        );
        self.text_editors.insert(r.id);
        crate::numeric_tab::register(ui, &r, Some(&text));
        if r.changed() {
            ui.data_mut(|d| d.insert_temp(id, text.clone()));
        }
        if r.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(id));
            if crate::numeric_tab::accepted(&r) && (mixed || text != shown) {
                return Some(Edit::Text(text));
            }
        }
        None
    }

    /// Runs the panel's command lines. The lines one frame makes (a merged
    /// row sets every item) fold into one undo step (CHL-32, 78).
    pub(crate) fn channels_list_run(&mut self, lines: Vec<String>) {
        let mark = self.editor.history_mark();
        for l in &lines {
            self.execute(l);
        }
        if self.editor.steps_since(mark) > 1 {
            operandi_core::command_exec::fold_steps(&mut self.editor, mark, "Set channel values");
        }
    }
}
