//! The lessons themselves: every `assets/lessons/<name>.json`, in file name
//! order, built into the app (build.rs). `assets/lessons/README.md` says how
//! to write one.
//!
//! A step names commands, never a place on screen or a button's wording, so
//! a lesson survives a button that moves. What a step is done by is read from
//! the scene alone: any route there counts (key, menu, button, script).
use crate::*;
use operandi_core::command_registry::{find, find_line};
use serde::Deserialize;
use std::sync::OnceLock;

/// The files: name, text.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/lessons.rs"));

/// What `at` says for a place in the 3D view instead of a button.
pub(super) const VIEW: &str = crate::tools::help_mode::VIEW;
/// What `done` says for no open tool.
const NO_TOOL: &str = "none";

/// How much a lesson says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Detail {
    Goal,
    Short,
    #[default]
    Detailed,
}

impl Detail {
    pub(super) const ALL: [Detail; 3] = [Detail::Goal, Detail::Short, Detail::Detailed];

    pub(super) fn label(self) -> &'static str {
        match self {
            Detail::Goal => "Goal Only",
            Detail::Short => "Short",
            Detail::Detailed => "Detailed",
        }
    }
}

/// One lesson.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Lesson {
    /// The file's name.
    #[serde(skip)]
    pub id: String,
    /// `{key:Action}` in any text is that action's key, as in a tip.
    pub title: String,
    /// The command it teaches.
    pub about: String,
    /// The commands that make the practice scene, in an empty mesh.
    pub scene: Vec<String>,
    pub goal: String,
    /// What it says at the end.
    pub finished: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Step {
    pub text: String,
    #[serde(default)]
    pub why: String,
    /// The Short level's line for this step and the ones before it back to
    /// the last with a line of its own.
    #[serde(default)]
    pub short: Option<String>,
    /// What to point at: a command, or [`VIEW`].
    pub at: String,
    /// The commands that carry the step out: Show Me, Skip Step and the
    /// check all run these.
    pub show: Vec<String>,
    pub done: Done,
}

/// What is true once a step is done: everything given must hold.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Done {
    /// The selection mode, as its button says it.
    mode: Option<String>,
    /// The open tool, or [`NO_TOOL`].
    tool: Option<String>,
    /// How many points, edges or polygons are selected.
    selected: Option<usize>,
    /// Where every selected polygon faces.
    facing: Option<Facing>,
    /// The middle of the selected polygons is higher than this, in meters.
    height_over: Option<f64>,
    /// The selected polygons cover less than this, in square meters.
    area_under: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Facing {
    Up,
    Down,
}

/// What [`Done`] looks at.
#[derive(Debug)]
pub(super) struct Seen {
    mode: Mode,
    /// The open tool's command.
    tool: Option<&'static str>,
    selected: usize,
    /// The least any selected polygon's direction points up, and the most.
    upward: [f64; 2],
    height: f64,
    area: f64,
}

/// How straight up a polygon must face to count as facing up.
const UPRIGHT: f64 = 0.99;

impl Seen {
    pub(super) fn of(app: &Operandi) -> Seen {
        let scene = &app.editor.scene;
        let mut seen = Seen {
            mode: scene.selection.mode,
            tool: app.open_tool_command(),
            selected: scene.selection.component_count(),
            upward: [f64::INFINITY, f64::NEG_INFINITY],
            height: 0.,
            area: 0.,
        };
        let Some(mesh) = scene.active().map(|item| &item.mesh) else {
            return seen;
        };
        let faces = &scene.selection.faces;
        for &face in faces.iter().filter(|f| (**f as usize) < mesh.faces.len()) {
            let face = face as usize;
            let up = mesh.normal(face).y;
            seen.upward = [seen.upward[0].min(up), seen.upward[1].max(up)];
            seen.height += mesh.center(face).y / faces.len() as f64;
            seen.area += area(mesh, face);
        }
        seen
    }
}

/// A polygon's area, as a fan from its first point.
fn area(mesh: &operandi_core::Mesh, face: usize) -> f64 {
    let at = |i: u32| mesh.vertices[i as usize];
    let [first, rest @ ..] = mesh.faces[face].vertices.as_slice() else {
        return 0.;
    };
    let arm = |v: &u32| at(*v) - at(*first);
    let twice = rest.windows(2).map(|w| arm(&w[0]).cross(arm(&w[1])));
    twice.sum::<DVec3>().length() / 2.
}

impl Done {
    /// The first thing that isn't so yet, in words.
    pub(super) fn missing(&self, seen: &Seen) -> Option<String> {
        let faces_it = |want| {
            let [least, most] = seen.upward;
            least <= most
                && match want {
                    Facing::Up => least >= UPRIGHT,
                    Facing::Down => most <= -UPRIGHT,
                }
        };
        let tool = seen.tool.unwrap_or(NO_TOOL);
        let wrong = |so: bool, what: String| (!so).then_some(what);
        let checks = [
            self.mode.as_ref().and_then(|want| {
                let mode = crate::report_bug_dialog::mode_name(seen.mode);
                wrong(mode == want, format!("the mode is {mode}, not {want}"))
            }),
            self.tool.as_ref().and_then(|want| {
                let named = find(want).map_or(want.as_str(), |entry| entry.name);
                wrong(
                    tool == named,
                    format!("the open tool is {tool}, not {want}"),
                )
            }),
            self.selected.and_then(|want| {
                let n = seen.selected;
                wrong(n == want, format!("{n} selected, not {want}"))
            }),
            self.facing
                .and_then(|want| wrong(faces_it(want), format!("nothing selected faces {want:?}"))),
            self.height_over.and_then(|least| {
                let h = seen.height;
                wrong(
                    h > least,
                    format!("the selection is {h:.3} m high, not over {least}"),
                )
            }),
            self.area_under.and_then(|most| {
                let a = seen.area;
                wrong(
                    a < most,
                    format!("the selection covers {a:.3} m², not under {most}"),
                )
            }),
        ];
        checks.into_iter().flatten().next()
    }
}

/// A line of the Short level: what it says and its last step.
pub(super) struct Line<'a> {
    pub text: &'a str,
    pub why: &'a str,
    pub last: usize,
}

impl Lesson {
    pub(super) fn all() -> &'static [Lesson] {
        static LESSONS: OnceLock<Vec<Lesson>> = OnceLock::new();
        LESSONS.get_or_init(|| {
            let read = FILES.iter().filter_map(|(id, text)| {
                // Every shipped file reads: `every_lesson_file_reads`.
                let mut lesson: Lesson = serde_json::from_str(text).ok()?;
                lesson.id = (*id).to_owned();
                Some(lesson)
            });
            read.collect()
        })
    }

    /// How many files there are, readable or not.
    #[cfg(test)]
    pub(super) fn files() -> usize {
        FILES.len()
    }

    /// How many steps are done: one more than the last that holds, so doing
    /// them another way round, or undoing, never leaves the lesson behind.
    pub(super) fn steps_done(&self, seen: &Seen) -> usize {
        let held = |step: &Step| step.done.missing(seen).is_none();
        self.steps.iter().rposition(held).map_or(0, |i| i + 1)
    }

    /// The steps as `detail` words them.
    pub(super) fn lines(&self, detail: Detail) -> Vec<Line<'_>> {
        let steps = self.steps.iter().enumerate();
        match detail {
            Detail::Goal => Vec::new(),
            Detail::Detailed => steps
                .map(|(last, step)| Line {
                    text: &step.text,
                    why: &step.why,
                    last,
                })
                .collect(),
            Detail::Short => steps
                .filter_map(|(last, step)| {
                    let text = step.short.as_deref()?;
                    Some(Line {
                        text,
                        why: "",
                        last,
                    })
                })
                .collect(),
        }
    }

    /// The first command it names that this version doesn't have.
    pub(super) fn unknown_command(&self) -> Option<&str> {
        let steps = self.steps.iter();
        let mut named = [&self.about]
            .into_iter()
            .chain(&self.scene)
            .chain(steps.flat_map(|s| s.show.iter().chain((s.at != VIEW).then_some(&s.at))));
        named
            .find(|line| find_line(line).is_none())
            .map(String::as_str)
    }
}

impl Operandi {
    /// The command of the tool that is open.
    fn open_tool_command(&self) -> Option<&'static str> {
        self.editor.session.active_task()?;
        find(self.tool_properties_title()).map(|entry| entry.name)
    }
}
