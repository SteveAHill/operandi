//! Commands that edit an item's transform stack (#1074, ITS-30..33): add an
//! entry, delete it, move a row, reset it, rename it and set its value.
//! Each is one undo step and goes through `Editor::edit_transform_stack`;
//! the scripts are `operandi.transform.addEntry` and friends.
//!
//! Entries are named by their stable `id` (never reused), so a script
//! keeps working when rows move. Rows are counted from the top, 0 first.
//! Provisional: the primary Position / Rotation / Scale rows can be moved
//! but never deleted or renamed (ITS-32).
use crate::command_exec::{opt_str, opt_u64, req_str, req_u32, vec3};
use crate::scene_items::transform_stack::{StackKind, StackSlot, TransformStack};
use crate::{Command, Editor, Result, Scene};
use glam::DVec3;
use serde_json::{Map, Value};

/// One edit of an item's transform stack.
#[derive(Clone, Debug, PartialEq)]
pub enum StackEdit {
    /// A new entry at `row` (0 = top). `name` of `None` is `<Kind> (<item>)`.
    Add {
        kind: StackKind,
        row: usize,
        name: Option<String>,
    },
    Delete {
        entry: u32,
    },
    /// Row `from` goes to row `to`; nothing compensates (ITS-33).
    Move {
        from: usize,
        to: usize,
    },
    Reset {
        entry: u32,
    },
    Rename {
        entry: u32,
        name: String,
    },
    /// Rotation values are radians, like `Transform::rotation`.
    SetValue {
        entry: u32,
        value: DVec3,
    },
}

fn parse_kind(word: &str) -> Result<StackKind> {
    StackKind::ALL
        .into_iter()
        .find(|k| k.label().eq_ignore_ascii_case(word))
        .ok_or_else(|| format!("kind is position, rotation or scale, not {word}"))
}

fn row_arg(a: &Map<String, Value>, key: &str) -> Result<usize> {
    Ok(req_u32(a, key)? as usize)
}

/// The script entry point for every `operandi.transform.*Entry` command.
pub(crate) fn script_command(
    e: &mut Editor,
    name: &str,
    a: &Map<String, Value>,
) -> Result<Option<Command>> {
    let item = match opt_u64(a, "item")? {
        Some(id) => id,
        None => e.scene.selection.item.ok_or("No active item")?,
    };
    let entry = || req_u32(a, "entry");
    let edit = match name.rsplit('.').next().unwrap_or(name) {
        "addEntry" => StackEdit::Add {
            kind: parse_kind(req_str(a, "kind")?)?,
            row: match a.get("row") {
                None | Some(Value::Null) => 0,
                Some(_) => row_arg(a, "row")?,
            },
            name: opt_str(a, "name")?.map(str::to_owned),
        },
        "deleteEntry" => StackEdit::Delete { entry: entry()? },
        "moveEntry" => StackEdit::Move {
            from: row_arg(a, "from")?,
            to: row_arg(a, "to")?,
        },
        "resetEntry" => StackEdit::Reset { entry: entry()? },
        "renameEntry" => StackEdit::Rename {
            entry: entry()?,
            name: req_str(a, "name")?.to_owned(),
        },
        "setEntry" => StackEdit::SetValue {
            entry: entry()?,
            value: vec3(a.get("value").ok_or("value is required")?)?,
        },
        other => return Err(format!("{other} isn't a transform stack command")),
    };
    Ok(Some(Command::TransformStackEdit { item, edit }))
}

impl StackEdit {
    fn label(&self) -> &'static str {
        match self {
            StackEdit::Add { .. } => "Add Transform Entry",
            StackEdit::Delete { .. } => "Delete Transform Entry",
            StackEdit::Move { .. } => "Move Transform Entry",
            StackEdit::Reset { .. } => "Reset Transform Entry",
            StackEdit::Rename { .. } => "Rename Transform Entry",
            StackEdit::SetValue { .. } => "Set Transform Entry",
        }
    }
}

/// The row an added entry sits at.
fn row_of(stack: &TransformStack, entry: u32) -> Result<usize> {
    stack
        .slots
        .iter()
        .position(|s| matches!(s, StackSlot::Extra(x) if x.id == entry))
        .ok_or_else(|| format!("This item has no transform entry {entry}"))
}

impl Scene {
    /// Applies `edit` to item `id`'s stack. A stack that ends up plain
    /// Position / Rotation / Scale is dropped, so the item stores nothing.
    pub(crate) fn apply_stack_edit(&mut self, id: u64, edit: &StackEdit) -> Result<()> {
        let item = self.item_mut(id).ok_or("Missing item")?;
        if item.is_locked() {
            return Err("The item is locked (Assembly > Lock)".into());
        }
        let mut stack = item.transform_stack.take().map(|b| *b).unwrap_or_default();
        let outcome = match edit {
            StackEdit::Add { kind, row, name } => {
                let name = name
                    .clone()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| format!("{} ({})", kind.label(), item.name));
                stack.insert(*row, *kind, name)
            }
            StackEdit::Delete { entry } => {
                row_of(&stack, *entry).and_then(|r| stack.remove(r).map(|_| ()))
            }
            StackEdit::Move { from, to } => stack.move_row(*from, *to),
            StackEdit::Reset { entry } => row_of(&stack, *entry).and_then(|r| stack.reset(r)),
            StackEdit::Rename { entry, name } => match name.trim() {
                "" => Err("Enter a name for the entry".into()),
                trimmed => row_of(&stack, *entry).map(|r| {
                    if let Some(x) = stack.extra_mut(r) {
                        x.name = trimmed.to_owned();
                    }
                }),
            },
            StackEdit::SetValue { entry, value } => row_of(&stack, *entry).map(|r| {
                if let Some(x) = stack.extra_mut(r) {
                    x.value = *value;
                }
            }),
        };
        let item = self.item_mut(id).ok_or("Missing item")?;
        outcome?;
        item.transform_stack = (!stack.is_default()).then(|| Box::new(stack));
        Ok(())
    }
}

impl Editor {
    /// One transform stack edit as one undo step. A refusal changes nothing
    /// and an edit that changes nothing records nothing.
    pub(crate) fn edit_transform_stack(&mut self, id: u64, edit: StackEdit) -> Result<()> {
        self.require_idle()?;
        let mut candidate = self.scene.clone();
        candidate.apply_stack_edit(id, &edit)?;
        if candidate == self.scene {
            return Ok(());
        }
        let before = std::mem::replace(&mut self.scene, candidate);
        self.record(edit.label().to_owned(), before);
        Ok(())
    }
}
