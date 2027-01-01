//! Shared spatial distribution rules for the menu and Mesh Stack.
use crate::meshop_tidy_selops::grid;
use glam::DVec3;
use operandi_core::mesh_stack_editor::{OpRef, SelOpEdit};
use operandi_core::meshop_selection::{
    SelOp, SelectionSpace, resolve,
    spacing::{Options, Target},
};
use operandi_core::meshop_types::SelElement;
use operandi_core::select_tools::SelectRequest;
use operandi_core::{Command, Editor, Mesh, Mode, persistence};

fn editor(mesh: Mesh) -> (Editor, u64) {
    let mut e = Editor::default();
    e.scene.new_mesh().unwrap();
    let id = e.scene.items[0].id;
    e.scene.item_mut(id).unwrap().mesh = mesh.into();
    e.scene.select_item(Some(id));
    (e, id)
}

fn options(distance: f64) -> Options {
    Options {
        percent: 100.,
        min_distance: distance,
        ..Default::default()
    }
}

fn choose(m: &Mesh, target: Target, opts: Options) -> Vec<u32> {
    let element = if target == Target::Vertices {
        SelElement::Point
    } else {
        SelElement::Polygon
    };
    resolve(&[SelOp::new(target.kind(opts))], m, element)
        .unwrap()
        .unwrap()
}

fn islands() -> Mesh {
    let mut m = grid(2, 1);
    let mut other = m.clone();
    for v in other.vertices.iter_mut() {
        v.x += 4.;
    }
    for f in other.faces.iter_mut() {
        for v in &mut f.vertices {
            *v += 6;
        }
    }
    m.vertices.extend(other.vertices.iter().copied());
    m.faces.extend(other.faces.iter().cloned());
    m.validate().unwrap();
    m
}

#[test]
fn spacing_is_inclusive_and_counts_whole_islands() {
    let m = islands();
    for (target, limit, total) in [
        (Target::Vertices, 1., 12),
        (Target::Polygons, 1., 4),
        (Target::PolygonIslands, 4., 4),
    ] {
        assert_eq!(choose(&m, target, options(limit)).len(), total);
        assert!(choose(&m, target, options(limit + 0.01)).len() < total);
    }
    let row = SelOp::new(Target::PolygonIslands.kind(options(5.)));
    for (element, n) in [
        (SelElement::Polygon, 2),
        (SelElement::Point, 6),
        (SelElement::Edge, 7),
    ] {
        assert_eq!(
            resolve(std::slice::from_ref(&row), &m, element)
                .unwrap()
                .unwrap()
                .len(),
            n
        );
    }
    let faces = choose(&m, Target::PolygonIslands, options(5.));
    assert!(faces == [0, 1] || faces == [2, 3]);
}

#[test]
fn seeded_spacing_matches_a_brute_force_distance_check() {
    let mut m = grid(12, 9);
    for p in m.vertices.iter_mut() {
        *p -= DVec3::new(5.5, 4.5, 0.);
    }
    for target in [Target::Vertices, Target::Polygons] {
        let mut previous = Vec::new();
        for seed in 0..4 {
            let opts = Options {
                seed,
                ..options(2.25)
            };
            let all = choose(&m, target, opts);
            assert_ne!(all, previous);
            let points: Vec<_> = if target == Target::Vertices {
                m.vertices.to_vec()
            } else {
                (0..m.faces.len()).map(|i| m.center(i)).collect()
            };
            for (i, p) in points.iter().enumerate() {
                let close = all.iter().any(|&j| {
                    j as usize != i && p.distance(points[j as usize]) < opts.min_distance
                });
                assert_ne!(close, all.contains(&(i as u32)));
            }
            let few = choose(
                &m,
                target,
                Options {
                    number: 5,
                    percent: 0.,
                    ..opts
                },
            );
            assert_eq!(few.len(), 5);
            assert!(few.iter().all(|i| all.contains(i)));
            previous = all;
        }
    }
}

#[test]
fn spacing_zero_distance_percentage_invalid_and_empty_inputs() {
    let m = grid(4, 5);
    assert_eq!(choose(&m, Target::Polygons, Options::default()).len(), 2);
    assert_eq!(choose(&m, Target::Vertices, Options::default()).len(), 3);
    assert!(choose(&Mesh::default(), Target::PolygonIslands, options(0.)).is_empty());
    for bad in [-1., f64::NAN, f64::INFINITY] {
        let row = SelOp::new(Target::Vertices.kind(options(bad)));
        assert!(resolve(&[row], &m, SelElement::Point).is_err());
    }
}

#[test]
fn spacing_model_world_deselect_and_undo() {
    for (target, mode, distance, n) in [
        (Target::Vertices, Mode::Vertex, 1.5, 12),
        (Target::Polygons, Mode::Polygon, 1.5, 4),
        (Target::PolygonIslands, Mode::Edge, 5., 14),
    ] {
        let (mut e, id) = editor(islands());
        e.scene.item_mut(id).unwrap().transform.scale = DVec3::splat(2.);
        e.scene.selection.mode = mode;
        let run = |e: &mut Editor, space, deselect| {
            e.dispatch(Command::SelectTool(SelectRequest::Spacing {
                target,
                options: options(distance),
                space,
                deselect,
            }))
            .unwrap();
        };
        let count = |e: &Editor| match mode {
            Mode::Vertex => e.scene.selection.vertices.len(),
            Mode::Edge => e.scene.selection.edges.len(),
            _ => e.scene.selection.faces.len(),
        };
        run(&mut e, SelectionSpace::Model, false);
        let model = count(&e);
        assert!(model > 0 && model < n);
        run(&mut e, SelectionSpace::World, false);
        assert_eq!(count(&e), n);
        run(&mut e, SelectionSpace::Model, true);
        assert_eq!(count(&e), n - model);
        e.dispatch(Command::Undo).unwrap();
        assert_eq!(count(&e), n);
        e.dispatch(Command::Redo).unwrap();
        assert_eq!(count(&e), n - model);
    }
}

#[test]
fn spacing_steps_keep_settings_and_space_when_reopened() {
    let (mut e, id) = editor(islands());
    e.dispatch(Command::MeshOpCreate("poly.bevel.item".into()))
        .unwrap();
    let stack = e.scene.item(id).unwrap().mesh_stack.as_ref().unwrap();
    let op = OpRef {
        item: id,
        op: stack.ops.last().unwrap().id,
    };
    for target in [Target::Vertices, Target::Polygons, Target::PolygonIslands] {
        let mut row = SelOp::new(target.kind(Options {
            seed: 11,
            number: 1,
            ..options(1.5)
        }));
        assert_eq!(row.space, Some(SelectionSpace::Model));
        row.space = Some(SelectionSpace::World);
        e.dispatch(Command::MeshOpSelOp {
            op,
            edit: SelOpEdit::Add(row),
        })
        .unwrap();
    }
    let bytes = persistence::encode(&e.scene).unwrap();
    assert_eq!(persistence::decode(&bytes).unwrap(), e.scene);
}
