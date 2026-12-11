//! The Channels panel's Haul column (spec v1.1 CHL-180..185): which mouse
//! button and drag direction haul each selected channel in the 3D view.
//!
//! - A selected channel with no assignment of its own shows the implicit
//!   one: left button, sideways (CHL-181).
//! - Hovering an empty cell shows the faint "unassigned" mouse (CHL-182).
//! - Pressing a button on a cell and dragging sideways or up and down
//!   assigns that button and direction and selects the channel (CHL-183).
//! - A click without a drag opens Clear This / Clear All (CHL-184).
//!
//! Provisional (docs/SPECIFICATION_QUESTIONS.md, "Channels list panel
//! v1.1"): Operandi has no Channel Haul tool yet (CHL-185), so the column
//! only records the assignments; they live with the panel for the session,
//! not in the scene file.
use crate::anim::channels_list_icons::paint_haul;
use crate::unavailable::Gate;
use crate::*;
use operandi_core::animation::ChannelKey;
use std::collections::BTreeMap;

/// How far a press must move before it picks a direction, points.
const DRAG_PICK: f32 = 4.;

/// One channel's haul: a mouse button (0 left, 1 middle, 2 right) and a
/// drag direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Haul {
    pub button: usize,
    pub vertical: bool,
}

/// CHL-181: what a plain selection gets.
pub(crate) const IMPLICIT: Haul = Haul {
    button: 0,
    vertical: false,
};

/// The explicit assignments (CHL-183).
pub(crate) type Hauls = BTreeMap<ChannelKey, Haul>;

/// The button `b` as a haul button index.
fn button_index(b: PointerButton) -> Option<usize> {
    match b {
        PointerButton::Primary => Some(0),
        PointerButton::Middle => Some(1),
        PointerButton::Secondary => Some(2),
        _ => None,
    }
}

/// What the cell asks for this frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum HaulAsk {
    None,
    /// Assign this haul to the row's channels and select them.
    Assign(Haul),
    /// Clear the row's own assignment (Clear This Hauling Assignment).
    ClearThis,
    /// Clear every assignment (Clear All Hauling Assignments).
    ClearAll,
}

/// Draws a Haul cell for a row whose channels are `keys`.
pub(crate) fn cell(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    hauls: &Hauls,
    keys: &[ChannelKey],
    selected: bool,
) -> HaulAsk {
    let own = keys.iter().find_map(|k| hauls.get(k)).copied();
    let shown = own.or(selected.then_some(IMPLICIT));
    let hit = ui.interact(rect, id, Sense::click_and_drag());
    match shown {
        Some(h) => paint_haul(
            ui.painter(),
            rect,
            Some(h.button),
            Some(h.vertical),
            theme::text(),
        ),
        None if hit.hovered() => paint_haul(
            ui.painter(),
            rect,
            None,
            None,
            theme::weak_text().gamma_multiply(0.6),
        ),
        None => {}
    }
    let hit = hit.on_hover_text(
        "Drag here with a mouse button, sideways or up and down, to haul this channel with \
         that button and direction; click for the clear menu",
    );
    let mut ask = HaulAsk::None;
    if hit.dragged() && !ui.data(|d| d.get_temp::<bool>(id.with("picked")).unwrap_or(false)) {
        let total = hit
            .interact_pointer_pos()
            .zip(ui.input(|i| i.pointer.press_origin()))
            .map(|(p, o)| p - o)
            .unwrap_or_default();
        let button = [
            PointerButton::Primary,
            PointerButton::Middle,
            PointerButton::Secondary,
        ]
        .into_iter()
        .find(|b| hit.dragged_by(*b))
        .and_then(button_index);
        if let Some(button) = button
            && total.length() >= DRAG_PICK
        {
            ui.data_mut(|d| d.insert_temp(id.with("picked"), true));
            ask = HaulAsk::Assign(Haul {
                button,
                vertical: total.y.abs() > total.x.abs(),
            });
        }
    }
    if hit.drag_stopped() {
        ui.data_mut(|d| d.remove::<bool>(id.with("picked")));
    }
    egui::Popup::menu(&hit).show(|ui| {
        if ui
            .gated(
                crate::unavailable::unless(
                    own.is_some(),
                    "This channel has no assignment of its own",
                ),
                egui::Button::new("Clear This Hauling Assignment"),
            )
            .clicked()
        {
            ask = HaulAsk::ClearThis;
            ui.close();
        }
        if ui
            .gated(
                crate::unavailable::unless(!hauls.is_empty(), "No channel has an assignment"),
                egui::Button::new("Clear All Hauling Assignments"),
            )
            .clicked()
        {
            ask = HaulAsk::ClearAll;
            ui.close();
        }
    });
    ask
}

impl Operandi {
    /// Does what a Haul cell asked (CHL-183, 184); answers the selection
    /// line an assignment runs.
    pub(crate) fn channels_list_haul(&mut self, keys: &[ChannelKey], ask: HaulAsk) -> Vec<String> {
        let hauls = &mut self.channels_list.hauls;
        match ask {
            HaulAsk::None => Vec::new(),
            HaulAsk::Assign(h) => {
                for k in keys {
                    hauls.insert(k.clone(), h);
                }
                self.status =
                    "Channel Haul assignment set; the Channel Haul tool comes later".into();
                let all: Vec<String> = keys.iter().map(ChannelKey::text).collect();
                vec![format!(
                    "operandi.channel.select channels:{}",
                    all.join(",")
                )]
            }
            HaulAsk::ClearThis => {
                for k in keys {
                    hauls.remove(k);
                }
                Vec::new()
            }
            HaulAsk::ClearAll => {
                hauls.clear();
                Vec::new()
            }
        }
    }
}
