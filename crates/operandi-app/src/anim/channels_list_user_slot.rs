//! The slot for the user channel entries of the Channels panel's row menu
//! (CHL-93, CHL-94): Edit User Channel, Change User Channel Type, Delete
//! Channel. The user channels lane fills `entries`; until then the
//! entries show greyed, as CHL-95 asks for built-in channels.
use crate::anim::channels_list_menu::Action;
use crate::unavailable::Gate;
use crate::*;
use operandi_core::animation::ChannelKey;

/// Draws the entries after a divider; returns the action chosen, if any.
pub(crate) fn entries(app: &Operandi, ui: &mut Ui, targets: &[ChannelKey]) -> Option<Action> {
    ui.separator();
    let user = targets.iter().any(|k| {
        app.editor
            .scene
            .animation
            .rig
            .user_channel(k.item, &k.channel)
            .is_some()
    });
    let why = (!user).then_some("Only user channels can be edited or deleted");
    for label in [
        "Edit User Channel…",
        "Change User Channel Type…",
        "Delete Channel",
    ] {
        // Placeholder until the user channel lane lands: never acts.
        let _ = ui.gated(
            why.or(Some("Coming with the user channel dialogs")),
            egui::Button::new(label),
        );
    }
    None
}
