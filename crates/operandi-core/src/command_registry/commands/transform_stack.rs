//! Transform stack commands (#1074, ITS-30..33), one section of `COMMANDS`.
use super::*;

use crate::scene_items::transform_stack_commands::script_command;

const ENTRY_ARG: JsonArg = jreq(
    "entry",
    "integer",
    "The entry's id, as `operandi.transform.addEntry` made it. Rows can move; the id stays.",
);

pub(super) const COMMANDS: &[Entry] = &[
    script("operandi.transform.addEntry", Items, "Adds a Position, Rotation or Scale entry to an item's transform stack, at a row (0 = top).")
        .operandi()
        .undo()
        .on_editor(
            "Add a transform entry of kind position, rotation or scale at row (0 = top, default), starting at no move, no turn or 100%. One undo step.",
            &[
                jreq("kind", "string", "position, rotation or scale."),
                jopt("row", "integer", "Where it goes, counted from the top; default 0."),
                jopt("name", "string", "The entry's name; default `<Kind> (<item>)`."),
                JSON_ITEM,
            ],
            script_command,
        )
        .example("operandi.transform.addEntry kind:position row:0"),
    script("operandi.transform.deleteEntry", Items, "Deletes an added entry from an item's transform stack.")
        .operandi()
        .undo()
        .on_editor(
            "Delete an added transform entry. The item's own Position, Rotation and Scale can't be deleted. One undo step.",
            &[ENTRY_ARG, JSON_ITEM],
            script_command,
        )
        .example("operandi.transform.deleteEntry entry:0"),
    script("operandi.transform.moveEntry", Items, "Moves one row of an item's transform stack to another row; the item moves with it.")
        .operandi()
        .undo()
        .on_editor(
            "Move the row at from to row to (0 = top). Nothing compensates: the item's placement changes with the order. One undo step.",
            &[
                jreq("from", "integer", "The row to move, counted from the top."),
                jreq("to", "integer", "Where it goes."),
                JSON_ITEM,
            ],
            script_command,
        )
        .example("operandi.transform.moveEntry from:0 to:1"),
    script("operandi.transform.resetEntry", Items, "Puts an added transform entry back to no move, no turn or 100%.")
        .operandi()
        .undo()
        .on_editor(
            "Reset an added transform entry to its default value. The item's own entries reset with transform.reset. One undo step.",
            &[ENTRY_ARG, JSON_ITEM],
            script_command,
        )
        .example("operandi.transform.resetEntry entry:0"),
    script("operandi.transform.renameEntry", Items, "Renames an added transform entry.")
        .operandi()
        .undo()
        .on_editor(
            "Rename an added transform entry. One undo step.",
            &[ENTRY_ARG, jreq("name", "string", "The new name."), JSON_ITEM],
            script_command,
        )
        .example("operandi.transform.renameEntry entry:0 name:Offset"),
    script("operandi.transform.setEntry", Items, "Sets an added transform entry's X, Y and Z value.")
        .operandi()
        .undo()
        .on_editor(
            "Set an added entry's value as [x, y, z]: metres for position, radians for rotation, factors for scale. One undo step.",
            &[ENTRY_ARG, jreq("value", "array", "[x, y, z]."), JSON_ITEM],
            script_command,
        )
        .example("operandi.transform.setEntry entry:0 value:[1,0,0]"),
];
