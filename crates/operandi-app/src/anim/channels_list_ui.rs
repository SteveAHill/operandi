//! The Channels panel (PanelKind::Channels, spec CHL-xx): the raw list of
//! every channel of the items it shows, one row per channel (CHL-01).
//! Built on the shared tree list (UIC-130, bible section 10).
//!
//! - Follows the item selection unless Lock is on; Load adds the
//!   selection to a locked list (CHL-10..12).
//! - Header toggles: Animated Only, Transform Channels, Item Channels
//!   (CHL-14..17); the Options menu picks Group by Item or Flat List
//!   (CHL-20, 23) and Show Merged (CHL-30).
//! - By item: each item is a node; its Position, Rotation and Scale sit in
//!   their own nodes, titled "Position (Item)" (CHL-21), then the item's
//!   other channels in their own order, user channels last (CHL-24).
//! - Rows show display names; the internal name is in the tooltip (CHL-29).
//! - Merged: one row per channel for all the items (the union, CHL-31a);
//!   values that differ show "(mixed)" (CHL-31).
//! - Columns: the channel status light (UIC-112, CHL-60), Name, Value.
//!   The light click keys the channel and selects its row (CHL-61, 61a).
//!   Name click selects the channel; Shift for a range, Cmd/Ctrl adds or
//!   removes (CHL-64, UIC-30..32). Value uses the shared channel field
//!   with drag-scrubbing off (CHL-58, CHL-121).
//!
//! Value cells live in channel_value_editors.rs; the right-click menu is
//! in channels_list_menu.rs (CHL-80..95).
//!
//! Not here yet (other files, see the spec's v1 scope CHL-120): user channel rows and dialogs, Group Members (CHL-13), Show All (CHL-28: no
//! internal channels are listed today), the Source column (CHL-42).
use crate::form::status::ChannelStatus;
use crate::tree_list::{
    self, Cell, ClickHow, Column, NameStyle, Selected, Side, TreeEvent, TreeHooks, TreeRow,
    TreeSpec, TreeState,
};
use crate::unavailable::Gate;
use crate::*;
use operandi_core::animation::{self, ChannelKey};
use operandi_core::channel_state::{self, ChannelState};
use operandi_core::channels::{self, ChannelType, Target};
use std::collections::{BTreeSet, HashMap};

/// Column indices. Jason (2026-12-11) chose the reference's order for
/// this panel over UIC-135's state-first order: Name, Value, S, Source
/// (CHL-40). S and Source are word-headed value columns.
const VALUE: usize = 1;
const LIGHT: usize = 2;
const SOURCE: usize = 3;
/// The Value column's starting width: room for "-1234.567 m" (UIC-113).
const VALUE_WIDTH: f32 = 110.;
/// The S column: one status light wide (UIC-112).
const S_WIDTH: f32 = 22.;
/// The Source column's starting width (it fills what's left).
const SOURCE_WIDTH: f32 = 60.;

pub(crate) fn spec() -> TreeSpec {
    TreeSpec {
        id: "channels-list",
        columns: vec![
            Column::name(),
            Column::value("Value", VALUE_WIDTH, "The channel's value now"),
            Column::value(
                "S",
                S_WIDTH,
                "Channel status: click a channel's light to set a key here",
            ),
            Column::value(
                "Source",
                SOURCE_WIDTH,
                "Where the value comes from: keys, an edit not keyed yet, a link, or a render pass",
            ),
        ],
        own_search: false,
        last_fills: true,
    }
}

/// How rows are grouped (CHL-20, 23).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Grouping {
    #[default]
    ByItem,
    Flat,
}

/// The panel's view options (not scene data, not undone, CHL-110).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ViewOptions {
    pub grouping: Grouping,
    /// CHL-30: off in the docked tab by default.
    pub merged: bool,
    pub animated_only: bool,
    pub transforms: bool,
    pub item_channels: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            grouping: Grouping::ByItem,
            merged: false,
            animated_only: false,
            transforms: true,
            item_channels: true,
        }
    }
}

/// What a row stands for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RowFor {
    /// An item's node (with merged items, the first item's).
    Item(u64),
    /// An item's Position, Rotation or Scale node ("pos", "rot", "scl").
    Transform(u64, &'static str),
    /// One channel; merged, the same channel of every listed item that
    /// has it (the first item's first).
    Channel(Vec<ChannelKey>),
    /// The greyed "(add user channel)" row at the end of an item's node
    /// (CHL-25, channels_list_user.rs).
    AddUser(u64),
}

/// The panel's view state (not scene data, not undone).
#[derive(Default)]
pub(crate) struct ChannelsList {
    pub(crate) tree: TreeState<u32>,
    /// What each row key stood for when last drawn (key = index).
    pub(crate) rows: Vec<RowFor>,
    /// Folded nodes by their row (UIC-35, CHL-27).
    pub(crate) closed: BTreeSet<String>,
    pub(crate) options: ViewOptions,
    /// CHL-11: the items a locked list keeps showing.
    pub(crate) locked: Option<Vec<u64>>,
    /// The open Create / Edit / Change Type dialog (channels_list_user.rs).
    pub(crate) user_dialog: Option<crate::anim::channels_list_user::UserDialog>,
}

/// The transform node groups, in order, with their titles (CHL-21).
const TRANSFORM_GROUPS: [(&str, &str); 3] =
    [("pos", "Position"), ("rot", "Rotation"), ("scl", "Scale")];

/// The channel names the panel lists for item `id`, in order: every
/// keyable channel (transforms first, animation.rs), then the channels
/// that hold text or another item (they can't be keyed but can be set).
pub(crate) fn listed_channels(scene: &operandi_core::Scene, id: u64) -> Vec<String> {
    let mut out = animation::keyable_channels(scene, id);
    if scene.item(id).is_none() {
        return out;
    }
    // Text and divider user channels hold no number, so they aren't keyable.
    for u in scene.animation.rig.user.iter().filter(|u| u.item == id) {
        if !u.ty.numeric() {
            out.push(u.name.clone());
        }
    }
    for c in channels::TABLES.iter().flat_map(|t| t.iter()) {
        let settable_only = matches!(c.ty, ChannelType::Text | ChannelType::ItemRef);
        if settable_only && (c.applies)(scene, Target::Item(id)) && !out.iter().any(|n| n == c.name)
        {
            out.push(c.name.to_string());
        }
    }
    // String and Divider user channels (CHL-74, channels_list_user.rs).
    out.extend(crate::anim::channels_list_user::text_user_channels(
        scene, id,
    ));
    out
}

/// "drawSize" -> "Draw Size", "pivot.X" -> "Pivot X": a display name
/// from an internal one (provisional until channels carry labels).
pub(crate) fn title_case(name: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for ch in name.chars() {
        if ch == '.' || ch == '_' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if ch.is_uppercase() && prev_lower {
            out.push(' ');
        }
        if out.is_empty() || out.ends_with(' ') {
            out.extend(ch.to_uppercase());
        } else {
            out.push(ch);
        }
        prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
    }
    out
}

/// A channel row's display name (CHL-29): "Position X", a user channel's
/// username, else the internal name in title case.
pub(crate) fn display_name(scene: &operandi_core::Scene, key: &ChannelKey) -> String {
    if let Some((group, axis)) = key.transform_part() {
        let title = TRANSFORM_GROUPS
            .iter()
            .find(|(g, _)| *g == group)
            .map_or(group, |(_, t)| t);
        return format!("{title} {}", ["X", "Y", "Z"][axis]);
    }
    if let Some(u) = scene
        .animation
        .rig
        .user_channel(key.item, &key.channel)
        .filter(|u| !u.display.is_empty())
    {
        let part = key.channel.strip_prefix(&u.name).unwrap_or("");
        return format!("{}{}", u.display, part.replace('.', " "));
    }
    title_case(&key.channel)
}

/// An item row's name.
fn item_name(scene: &operandi_core::Scene, id: u64) -> String {
    let label = crate::anim::channel_panel_ui::row_label(scene, &ChannelKey::new(id, ""));
    label
        .split_once(" : ")
        .map_or(label.clone(), |(i, _)| i.to_owned())
}

/// Whether `key` passes the header toggles (CHL-14..16).
fn shown(scene: &operandi_core::Scene, o: &ViewOptions, key: &ChannelKey) -> bool {
    let transform = key.transform_part().is_some();
    if transform && !o.transforms || !transform && !o.item_channels {
        return false;
    }
    !o.animated_only
        || scene
            .animation
            .channels
            .get(key)
            .is_some_and(|c| !c.curve.is_empty())
}

/// Each node's channel rows: one node per item, or merged one node for
/// all of them whose rows are the union by name (CHL-31a), each row
/// holding every item's key for that channel.
fn node_channels(
    scene: &operandi_core::Scene,
    items: &[u64],
    o: &ViewOptions,
) -> Vec<(u64, Vec<Vec<ChannelKey>>)> {
    if !o.merged {
        return items
            .iter()
            .map(|&id| {
                let rows = listed_channels(scene, id)
                    .into_iter()
                    .map(|n| vec![ChannelKey::new(id, &n)])
                    .filter(|ks| shown(scene, o, &ks[0]))
                    .collect();
                (id, rows)
            })
            .collect();
    }
    let lists: Vec<(u64, Vec<String>)> = items
        .iter()
        .map(|&id| (id, listed_channels(scene, id)))
        .collect();
    let mut names: Vec<&String> = Vec::new();
    for (_, list) in &lists {
        for n in list {
            if !names.contains(&n) {
                names.push(n);
            }
        }
    }
    let rows = names
        .into_iter()
        .map(|n| {
            lists
                .iter()
                .filter(|(_, list)| list.contains(n))
                .map(|(id, _)| ChannelKey::new(*id, n))
                .collect::<Vec<_>>()
        })
        .filter(|ks| shown(scene, o, &ks[0]))
        .collect();
    items
        .first()
        .map(|&id| vec![(id, rows)])
        .unwrap_or_default()
}

/// The rows the panel shows for `items` with options `o`, and what each
/// stands for (index = key). `closed` folds nodes away.
pub(crate) fn build_rows(
    scene: &operandi_core::Scene,
    items: &[u64],
    o: &ViewOptions,
    closed: &BTreeSet<String>,
    selected: &BTreeSet<ChannelKey>,
    columns: usize,
) -> (Vec<TreeRow<u32>>, Vec<RowFor>) {
    let mut out = Rows {
        rows: Vec::new(),
        what: Vec::new(),
        columns,
        selected,
        scene,
    };
    let merged_count = if o.merged { items.len() } else { 1 };
    for (id, channels) in node_channels(scene, items, o) {
        if o.grouping == Grouping::Flat {
            for keys in channels {
                out.channel(keys, 0);
            }
            continue;
        }
        let name = item_name(scene, id);
        let title = if merged_count > 1 {
            format!("{name} [{merged_count}]")
        } else {
            name.clone()
        };
        let open = !closed.contains(&format!("item:{id}"));
        out.node(RowFor::Item(id), title, 0, open, !channels.is_empty(), true);
        if !open {
            continue;
        }
        for (group, label) in TRANSFORM_GROUPS {
            let in_group: Vec<&Vec<ChannelKey>> = channels
                .iter()
                .filter(|ks| ks[0].transform_part().is_some_and(|(g, _)| g == group))
                .collect();
            if in_group.is_empty() {
                continue;
            }
            let open = !closed.contains(&format!("{group}:{id}"));
            let title = format!("{label} ({name})");
            out.node(RowFor::Transform(id, group), title, 1, open, true, false);
            if open {
                for keys in in_group {
                    out.channel(keys.clone(), 2);
                }
            }
        }
        for keys in channels {
            if keys[0].transform_part().is_none() {
                out.channel(keys, 1);
            }
        }
        out.add_user_row(id, 1);
    }
    (out.rows, out.what)
}

/// Collects rows as `build_rows` makes them.
struct Rows<'a> {
    rows: Vec<TreeRow<u32>>,
    what: Vec<RowFor>,
    columns: usize,
    selected: &'a BTreeSet<ChannelKey>,
    scene: &'a operandi_core::Scene,
}

impl Rows<'_> {
    fn node(
        &mut self,
        what: RowFor,
        title: String,
        depth: usize,
        open: bool,
        kids: bool,
        bold: bool,
    ) {
        let mut row = TreeRow::new(self.what.len() as u32, depth, title, self.columns);
        row.disclosure = kids.then_some(open);
        row.style = NameStyle {
            bold,
            ..Default::default()
        };
        row.tip = Some("Click to select all of these channels".into());
        self.rows.push(row);
        self.what.push(what);
    }

    /// CHL-25: the greyed row that opens Create User Channel.
    fn add_user_row(&mut self, item: u64, depth: usize) {
        let mut row = TreeRow::new(
            self.what.len() as u32,
            depth,
            crate::anim::channels_list_user::ADD_ROW_LABEL.to_string(),
            self.columns,
        );
        row.style = NameStyle {
            dimmed: true,
            ..Default::default()
        };
        row.tip = Some("Click to add a channel of your own to this item".into());
        row.fixed = true;
        self.rows.push(row);
        self.what.push(RowFor::AddUser(item));
    }

    fn channel(&mut self, keys: Vec<ChannelKey>, depth: usize) {
        let first = &keys[0];
        let mut row = TreeRow::new(
            self.what.len() as u32,
            depth,
            display_name(self.scene, first),
            self.columns,
        );
        row.cells[LIGHT] = Cell::Custom;
        row.cells[VALUE] = Cell::Custom;
        row.cells[SOURCE] = Cell::Custom;
        row.selected = if keys.iter().any(|k| self.selected.contains(k)) {
            Selected::Yes
        } else {
            Selected::No
        };
        let items = if keys.len() > 1 {
            format!(", {} items", keys.len())
        } else {
            String::new()
        };
        row.tip = Some(format!(
            "{}{items}: click to select the channel",
            first.channel
        ));
        row.fixed = true;
        // CHL-97..99: locked, driven and divider rows draw greyed.
        row.style.dimmed = crate::anim::channel_value_editors::greyed(self.scene, &keys);
        self.rows.push(row);
        self.what.push(RowFor::Channel(keys));
    }
}

/// The keys of every channel row under the node at `index` (an item
/// node's transform nodes' channels too).
fn channels_under(rows: &[RowFor], index: usize) -> Vec<String> {
    let (id, group) = match rows.get(index) {
        Some(RowFor::Item(id)) => (*id, None),
        Some(RowFor::Transform(id, g)) => (*id, Some(*g)),
        _ => return Vec::new(),
    };
    rows.iter()
        .filter_map(|r| match r {
            RowFor::Channel(ks) if ks.iter().any(|k| k.item == id) => Some(ks),
            _ => None,
        })
        .filter(|ks| group.is_none_or(|g| ks[0].transform_part().is_some_and(|(p, _)| p == g)))
        .flat_map(|ks| ks.iter().map(ChannelKey::text))
        .collect()
}

/// What a light click runs (CHL-61, 61a): select the row, then key the
/// channels that have no key at `at` yet. A key already there stays:
/// the click never removes one (Jason, 2026-12-11; Remove Key is in the
/// row menu).
pub(crate) fn light_click_lines(
    scene: &operandi_core::Scene,
    at: operandi_core::time_tick::Tick,
    keys: &[ChannelKey],
) -> Vec<String> {
    let all: Vec<String> = keys.iter().map(ChannelKey::text).collect();
    let mut lines = vec![format!(
        "operandi.channel.select channels:{}",
        all.join(",")
    )];
    let unkeyed: Vec<String> = keys
        .iter()
        .filter(|k| channel_state::state(scene, k, at) != ChannelState::Key)
        .map(ChannelKey::text)
        .collect();
    if !unkeyed.is_empty() {
        lines.push(format!(
            "operandi.key.toggle channels:{}",
            unkeyed.join(",")
        ));
    }
    lines
}

/// The Source column (CHL-42, provisional): the active render pass's name
/// when it holds the channel, "keys" for an animated channel, "edit" for
/// an edit not keyed yet, "link" for a driven one, else empty. Operandi
/// has no setup or action layers yet.
pub(crate) fn source(
    scene: &operandi_core::Scene,
    at: operandi_core::time_tick::Tick,
    key: &ChannelKey,
) -> String {
    let addr = operandi_core::render_passes::ChannelAddr::item(key.item, &key.channel);
    if let Some(p) = scene
        .current_pass_group()
        .and_then(|g| g.active_pass())
        .filter(|p| p.values.contains_key(&addr))
    {
        return p.name.clone();
    }
    match channel_state::state(scene, key, at) {
        ChannelState::Key | ChannelState::Animated => "keys",
        ChannelState::Edited => "edit",
        ChannelState::Driven => "link",
        _ => "",
    }
    .into()
}

struct Hooks<'a> {
    app: &'a mut Operandi,
    keys: HashMap<u32, Vec<ChannelKey>>,
    lights: HashMap<u32, Option<ChannelStatus>>,
    lines: Vec<String>,
    /// What the row menu chose this frame (CHL-80..95).
    chosen: Option<crate::anim::channels_list_menu::Action>,
}

impl Hooks<'_> {
    fn light_cell(&mut self, ui: &mut Ui, key: u32, keys: &[ChannelKey], rect: Rect) {
        let status = self.lights.get(&key).copied().flatten();
        crate::form::status::paint(
            ui.painter(),
            rect.center(),
            status.unwrap_or(ChannelStatus::None),
            crate::anim_switch::enabled(),
        );
        let s = &self.app.editor.scene;
        let keyable = keys
            .iter()
            .all(|k| animation::keyable(s, k.item, &k.channel) || k.transform_part().is_some());
        if !(keyable && crate::anim_switch::enabled()) {
            return;
        }
        let hit = ui
            .interact(
                rect,
                ui.id().with(("channels-list-light", key)),
                Sense::click(),
            )
            .on_hover_text("Click to set a key here (Remove Key is in the right-click menu)");
        if hit.clicked() {
            let at = self.app.editor.key_time();
            let lines = light_click_lines(&self.app.editor.scene, at, keys);
            self.lines.extend(lines);
        }
        // CHL-80: the S dot opens the same menu as the name.
        hit.context_menu(|ui| {
            if let Some(action) = self.app.channels_menu(ui, keys) {
                self.chosen = Some(action);
            }
        });
    }

    fn value_cell(&mut self, ui: &mut Ui, keys: &[ChannelKey], rect: Rect) {
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(2., 0.)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        // CHL-50..57: each type shows and edits its own way.
        let lines = self.app.channel_value_cell(&mut child, keys);
        self.lines.extend(lines);
    }
}

impl TreeHooks<u32> for Hooks<'_> {
    fn has_row_menu(&self, key: u32) -> bool {
        self.keys.contains_key(&key)
    }

    fn row_menu(&mut self, ui: &mut Ui, key: u32, _rename: &mut dyn FnMut()) {
        let Some(keys) = self.keys.get(&key).cloned() else {
            return;
        };
        if let Some(action) = self.app.channels_menu(ui, &keys) {
            self.chosen = Some(action);
        }
    }

    fn cell(&mut self, ui: &mut Ui, column: usize, key: u32, rect: Rect) {
        let Some(keys) = self.keys.get(&key).cloned() else {
            return;
        };
        match column {
            LIGHT => self.light_cell(ui, key, &keys, rect),
            VALUE => self.value_cell(ui, &keys, rect),
            SOURCE => {
                let at = self.app.editor.key_time();
                let text = source(&self.app.editor.scene, at, &keys[0]);
                tree_list::value_text(
                    ui,
                    ui.id().with(("channels-source", key)),
                    rect,
                    &text,
                    crate::typography::standard_font(),
                    theme::weak_text(),
                );
            }
            _ => {}
        }
    }

    /// CHL-103: a drag from a channel row's name carries its channels to
    /// the Schematic or the Groups list.
    fn outward_drag(&mut self, key: u32, response: &Response) -> bool {
        let Some(keys) = self.keys.get(&key) else {
            return false;
        };
        let drag =
            crate::anim::channels_list_drag::payload(keys, &self.app.editor.anim.selected_channels);
        response.dnd_set_drag_payload(drag);
        true
    }
}

impl Operandi {
    /// The items the panel lists now (CHL-10, 11).
    pub(crate) fn channels_list_items(&self) -> Vec<u64> {
        let s = &self.editor.scene;
        match &self.channels_list.locked {
            Some(ids) => ids
                .iter()
                .copied()
                .filter(|&id| s.item(id).is_some())
                .collect(),
            None => s.selected_items(),
        }
    }

    /// Lock (CHL-11) and Load (CHL-12): `lock` turns it on or off; `load`
    /// adds the selected items to a locked list.
    pub(crate) fn channels_list_lock(&mut self, lock: bool, load: bool) {
        let items = self.editor.scene.selected_items();
        self.channels_list.locked = match (lock, self.channels_list.locked.take()) {
            (false, _) => None,
            (true, Some(mut ids)) => {
                if load {
                    for id in items {
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                }
                Some(ids)
            }
            (true, None) => Some(items),
        };
    }

    /// The header (CHL-17): Lock, Load, then the toggles and the Options
    /// menu; the funnel stays last (UIC-132).
    fn channels_list_header(&mut self, ui: &mut Ui, state: &mut TreeState<u32>) {
        let mut locked = self.channels_list.locked.is_some();
        let mut load = false;
        let mut o = self.channels_list.options.clone();
        tree_list::tool_row(ui, state, true, |ui, side| {
            if side != Side::Left {
                return;
            }
            if tree_list::toggle_button(ui, "Lock", locked)
                .on_hover_text("Lock: keep this list when the selection changes")
                .clicked()
            {
                locked = !locked;
            }
            if ui
                .gated(
                    crate::unavailable::unless(locked, "Only while the list is locked"),
                    egui::Button::new("Load"),
                )
                .on_hover_text("Add the selected items' channels to the locked list")
                .clicked()
            {
                load = true;
            }
            ui.add_space(6.);
            let toggles: [(&str, &mut bool, &str); 3] = [
                (
                    "Anim",
                    &mut o.animated_only,
                    "Animated Only: list only animated channels",
                ),
                (
                    "Xfrm",
                    &mut o.transforms,
                    "Transform Channels: position, rotation and scale",
                ),
                (
                    "Item",
                    &mut o.item_channels,
                    "Item Channels: every channel that isn't a transform",
                ),
            ];
            for (text, on, tip) in toggles {
                if tree_list::toggle_button(ui, text, *on)
                    .on_hover_text(tip)
                    .clicked()
                {
                    *on = !*on;
                }
            }
            let r = ui
                .button("Options ⏷")
                .on_hover_text("How the list groups and merges");
            egui::Popup::menu(&r).show(|ui| {
                ui.radio_value(&mut o.grouping, Grouping::ByItem, "Group by Item");
                ui.radio_value(&mut o.grouping, Grouping::Flat, "Flat List");
                ui.separator();
                ui.checkbox(&mut o.merged, "Show Merged")
                    .on_hover_text("One row per channel for all the listed items, edited together");
            });
        });
        self.channels_list_lock(locked, load);
        self.channels_list.options = o;
    }

    /// The panel (PanelKind::Channels).
    pub(crate) fn channels_list_panel(&mut self, ui: &mut Ui, _area: Rect) {
        crate::input_devices::key_dispatch::note_channels_list_rect(ui.ctx(), ui.clip_rect());
        let mut state = std::mem::take(&mut self.channels_list.tree);
        self.channels_list_header(ui, &mut state);
        let spec = spec();
        let items = self.channels_list_items();
        let (rows, what) = build_rows(
            &self.editor.scene,
            &items,
            &self.channels_list.options,
            &self.channels_list.closed,
            &self.editor.anim.selected_channels,
            spec.columns.len(),
        );
        let mut keys = HashMap::new();
        let mut lights = HashMap::new();
        for (i, w) in what.iter().enumerate() {
            if let RowFor::Channel(ks) = w {
                keys.insert(i as u32, ks.clone());
                lights.insert(i as u32, self.row_light(ks).and_then(|l| l.status()));
            }
        }
        self.channels_list.rows = what;
        let mut editors = std::mem::take(&mut self.text_editors);
        let mut hooks = Hooks {
            app: self,
            keys,
            lights,
            lines: Vec::new(),
            chosen: None,
        };
        let events = tree_list::show(ui, &spec, &mut state, &rows, &mut hooks, &mut editors);
        let (mut lines, chosen) = (hooks.lines, hooks.chosen);
        // Keep the text fields the value cells registered while drawing.
        self.text_editors.extend(editors);
        self.channels_list.tree = state;
        for event in events {
            lines.extend(self.channels_list_event(event));
        }
        crate::anim::channels_list_drag::ghost(ui.ctx(), &self.editor.anim.selected_channels);
        self.channels_list_run(lines);
        if let Some(action) = chosen {
            self.channels_menu_run(action);
        }
    }

    /// What a list event does, as command lines (selection is a UI
    /// command, no undo step, CHL-110).
    pub(crate) fn channels_list_event(&mut self, event: TreeEvent<u32>) -> Vec<String> {
        match event {
            TreeEvent::Disclosure { key, .. } => {
                let fold = match self.channels_list.rows.get(key as usize) {
                    Some(RowFor::Item(id)) => format!("item:{id}"),
                    Some(RowFor::Transform(id, g)) => format!("{g}:{id}"),
                    _ => return Vec::new(),
                };
                if !self.channels_list.closed.remove(&fold) {
                    self.channels_list.closed.insert(fold);
                }
                Vec::new()
            }
            TreeEvent::Click { key, how } => self.channels_list_click(key, how),
            _ => Vec::new(),
        }
    }

    fn channels_list_click(&mut self, key: u32, how: ClickHow) -> Vec<String> {
        let rows = &self.channels_list.rows;
        let add = how == ClickHow::Toggle;
        let list: Vec<String> = match rows.get(key as usize) {
            Some(RowFor::Channel(ks)) if add => {
                // UIC-32: Cmd/Ctrl adds or removes this one row.
                self.channels_list.tree.anchor = Some(key);
                return ks
                    .iter()
                    .map(|k| format!("operandi.channel.select channel:{} add:true", k.text()))
                    .collect();
            }
            Some(RowFor::Channel(ks)) if how == ClickHow::Range => self
                .channels_list_range(key)
                .unwrap_or_else(|| ks.iter().map(ChannelKey::text).collect()),
            Some(RowFor::Channel(ks)) => ks.iter().map(ChannelKey::text).collect(),
            Some(RowFor::AddUser(item)) => {
                let item = *item;
                self.channels_list.open_create(item);
                return Vec::new();
            }
            Some(_) => channels_under(rows, key as usize),
            None => Vec::new(),
        };
        if list.is_empty() {
            return Vec::new();
        }
        self.channels_list.tree.anchor = Some(key);
        vec![format!(
            "operandi.channel.select channels:{} add:{add}",
            list.join(",")
        )]
    }

    /// UIC-31: the channel rows from the anchor to `to`, either way round.
    fn channels_list_range(&self, to: u32) -> Option<Vec<String>> {
        let from = self.channels_list.tree.anchor?;
        let (a, b) = (from.min(to) as usize, from.max(to) as usize);
        let rows = self.channels_list.rows.get(a..=b)?;
        Some(
            rows.iter()
                .filter_map(|r| match r {
                    RowFor::Channel(ks) => Some(ks.iter().map(ChannelKey::text)),
                    _ => None,
                })
                .flatten()
                .collect(),
        )
    }
}
