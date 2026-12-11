//! The Channels panel's v1.1 parity pass (spec delta CHL-130..226): the
//! greyed add-transform rows, Load Selected order, the Name heading,
//! double-click picking a channel's set, link rows, column hide/move, the
//! S column's marks, flat value text, Haul assignments and Esc.
use crate::anim::channels_list_haul::{HaulAsk, IMPLICIT};
use crate::anim::channels_list_icons::StateMark;
use crate::anim::channels_list_rows::{self as rows_of, RowFor};
use crate::anim::channels_list_ui::Col;
use crate::anim::channels_list_values::{number_text, parse_number};
use crate::form::status::ChannelStatus;
use crate::tests::box_app;
use crate::tree_list::TreeEvent;
use crate::*;
use operandi_core::animation::ChannelKey;

const SIZE: Vec2 = vec2(420., 900.);

fn frame(a: &mut Operandi, ctx: &Context) {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.max_rect();
            a.channels_list_panel(ui, rect);
        });
    });
}

fn app() -> (Operandi, Context, u64) {
    let mut a = box_app();
    a.run(Command::Mode(Mode::Item));
    let id = a.editor.scene.active().unwrap().id;
    a.execute(&format!("select.item item:{id}"));
    let ctx = Context::default();
    theme::install(&ctx);
    frame(&mut a, &ctx);
    (a, ctx, id)
}

fn index_of(a: &Operandi, want: &RowFor) -> u32 {
    a.channels_list
        .rows
        .iter()
        .position(|r| r == want)
        .unwrap_or_else(|| panic!("{want:?} in {:?}", a.channels_list.rows)) as u32
}

#[test]
fn add_transform_rows_are_greyed_and_change_nothing() {
    let (mut a, ctx, id) = app();
    let steps = a.editor.history.undo.len();
    let at = index_of(&a, &RowFor::AddTransform(id, "rot"));
    let lines = a.channels_list_event(TreeEvent::Click {
        key: at,
        how: crate::tree_list::ClickHow::Only,
    });
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(a.status, rows_of::ADD_TRANSFORM_LATER, "CHL-147");
    assert_eq!(a.editor.history.undo.len(), steps);
    // The option hides them (CHL-205).
    a.channels_list.options.add_transforms = false;
    frame(&mut a, &ctx);
    assert!(
        !a.channels_list
            .rows
            .iter()
            .any(|r| matches!(r, RowFor::AddTransform(..)))
    );
}

#[test]
fn item_channels_off_leaves_only_transforms() {
    let (mut a, ctx, _) = app();
    a.channels_list.options.item_channels = false;
    frame(&mut a, &ctx);
    let rows = &a.channels_list.rows;
    assert!(!rows.iter().any(|r| matches!(r, RowFor::TypeGroup(_))));
    assert!(rows.iter().any(|r| matches!(r, RowFor::Transform(..))));
}

#[test]
fn load_selected_puts_the_new_items_on_top() {
    let (mut a, ctx, id) = app();
    a.channels_list_lock(true, false);
    a.run(Command::NewMesh);
    let other = a.editor.scene.active().unwrap().id;
    a.execute(&format!("select.item item:{other}"));
    a.channels_list_lock(true, true);
    assert_eq!(a.channels_list.locked, Some(vec![other, id]), "CHL-12");
    frame(&mut a, &ctx);
    assert_eq!(a.channels_list.rows[0], RowFor::Item(other));
}

#[test]
fn the_name_heading_names_the_first_item() {
    let (mut a, _, id) = app();
    let scene = &a.editor.scene;
    let name = scene.item(id).unwrap().name.clone();
    assert_eq!(rows_of::name_heading(scene, &[]), "Name");
    assert_eq!(rows_of::name_heading(scene, &[id]), name);
    a.run(Command::NewMesh);
    let other = a.editor.scene.active().unwrap().id;
    assert_eq!(
        rows_of::name_heading(&a.editor.scene, &[id, other]),
        format!("{name}, etc."),
        "CHL-150"
    );
}

#[test]
fn double_click_selects_the_channels_set() {
    let (mut a, _, id) = app();
    let y = RowFor::Channel(vec![ChannelKey::new(id, "pos.Y")]);
    let at = index_of(&a, &y);
    let lines = a.channels_list_event(TreeEvent::DoubleClick(at));
    assert_eq!(lines.len(), 1, "{lines:?}");
    for c in ["pos.X", "pos.Y", "pos.Z"] {
        assert!(lines[0].contains(&format!("{id}:{c}")), "CHL-211 {lines:?}");
    }
    assert!(!lines[0].contains("rot."), "{lines:?}");
}

#[test]
fn a_linked_channel_lists_its_links_when_opened() {
    let (mut a, ctx, id) = app();
    a.run(Command::NewMesh);
    let other = a.editor.scene.active().unwrap().id;
    a.execute(&format!(
        "operandi.rig.linkAdd driven:{id}:scl.Z driver:{other}:pos.X"
    ));
    a.execute(&format!("select.item item:{id}"));
    let k = ChannelKey::new(id, "scl.Z");
    let texts = rows_of::link_texts(&a.editor.scene, &k);
    assert_eq!(texts.len(), 1, "{texts:?} {}", a.status);
    assert!(texts[0].starts_with("From "), "{texts:?}");
    frame(&mut a, &ctx);
    let at = index_of(&a, &RowFor::Channel(vec![k.clone()]));
    let _ = a.channels_list_event(TreeEvent::Attributes(at));
    frame(&mut a, &ctx);
    assert!(
        a.channels_list
            .rows
            .iter()
            .any(|r| matches!(r, RowFor::Link(t) if t.starts_with("From "))),
        "CHL-149 {:?}",
        a.channels_list.rows
    );
}

#[test]
fn columns_hide_and_move() {
    let (mut a, ctx, _) = app();
    a.channels_list.options.columns = vec![Col::Value, Col::State];
    frame(&mut a, &ctx);
    assert_eq!(
        crate::anim::channels_list_ui::spec_for(&a.channels_list.options.columns)
            .columns
            .len(),
        3,
        "Name plus two (CHL-172)"
    );
    a.channels_list.tree.moved_column = Some((2, 1));
    frame(&mut a, &ctx);
    assert_eq!(
        a.channels_list.options.columns,
        vec![Col::State, Col::Value],
        "CHL-173"
    );
}

#[test]
fn state_marks_follow_the_channel_status() {
    assert_eq!(StateMark::of(None), StateMark::Nothing);
    assert_eq!(StateMark::of(Some(ChannelStatus::None)), StateMark::Nothing);
    assert_eq!(
        StateMark::of(Some(ChannelStatus::Driven)),
        StateMark::Driven
    );
    assert_eq!(
        StateMark::of(Some(ChannelStatus::Driver)),
        StateMark::Driver
    );
    let key = StateMark::of(Some(ChannelStatus::Key));
    assert_eq!(key, StateMark::Dot(ChannelStatus::Key));
    assert_eq!(key.words(), "Key at the current time");
}

#[test]
fn flat_numbers_read_back_as_typed() {
    let (mut a, _, id) = app();
    let rot = ChannelKey::new(id, "rot.Y");
    let line =
        crate::anim::channel_row::set_line(&a.editor.scene, &rot, 0.5_f64.to_radians() * 90.);
    a.execute(&line);
    let shown = number_text(&a.editor.scene, &rot).unwrap();
    assert_eq!(shown, "45°", "CHL-220");
    let back = parse_number(&a.editor.scene, &rot, &shown).unwrap();
    assert!((back - 45_f64.to_radians()).abs() < 1e-9, "{back}");
    let pos = ChannelKey::new(id, "pos.X");
    let back = parse_number(&a.editor.scene, &pos, "2 m").unwrap();
    assert!((back - 2.).abs() < 1e-9, "{back}");
    assert_eq!(parse_number(&a.editor.scene, &pos, "nonsense"), None);
}

#[test]
fn haul_assignments_set_and_clear() {
    let (mut a, _, id) = app();
    let k = ChannelKey::new(id, "pos.X");
    let lines = a.channels_list_haul(std::slice::from_ref(&k), HaulAsk::Assign(IMPLICIT));
    assert_eq!(lines.len(), 1, "assigning selects the channel (CHL-183)");
    assert_eq!(a.channels_list.hauls.get(&k), Some(&IMPLICIT));
    let _ = a.channels_list_haul(std::slice::from_ref(&k), HaulAsk::ClearThis);
    assert!(a.channels_list.hauls.is_empty());
    let _ = a.channels_list_haul(std::slice::from_ref(&k), HaulAsk::Assign(IMPLICIT));
    let _ = a.channels_list_haul(&[], HaulAsk::ClearAll);
    assert!(a.channels_list.hauls.is_empty(), "CHL-184");
}

#[test]
fn escape_line_clears_the_item_selection() {
    let (mut a, _, _) = app();
    assert!(!a.editor.scene.selected_items().is_empty());
    a.execute(crate::anim::channels_list_ui::CLEAR_ITEMS);
    assert!(
        a.editor.scene.selected_items().is_empty(),
        "CHL-213 {}",
        a.status
    );
}
