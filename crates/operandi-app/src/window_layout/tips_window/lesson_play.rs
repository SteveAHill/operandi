//! Playing a lesson (UIC-334): its practice scene, where the person is in
//! it, Show Me and Skip Step.
//!
//! - A lesson runs in a scene tab of its own, with every tool setting as
//!   shipped, so nothing in it touches the user's scene or settings. Stop
//!   Lesson closes that tab and goes back.
//! - Before the first step it is rehearsed there, out of sight: every step's
//!   own commands must bring its `done` about. A lesson that no longer fits
//!   this version closes again and leaves the list.
//! - Show Me runs the step's commands one by one, waits, and puts the scene
//!   back: the step stays the person's. A press or a key ends it at once,
//!   except on its own two buttons: Next Step goes straight on to showing
//!   the next step, and Show the Rest plays the lesson to its end.
//! - Esc is the scene's: it drops the tool and doesn't end the lesson.
use super::View;
use super::lesson::{Detail, Lesson, Seen};
use crate::report_bug_dialog::Tips;
use crate::toolbox::{Category, ToolSet};
use crate::*;
use operandi_core::command_registry::find;
use std::collections::{BTreeSet, VecDeque};

/// Between two commands of Show Me, and how long its result stays (seconds).
const BETWEEN: f64 = 0.6;
const STAYS: f64 = 1.5;

const BUSY: &str = "Finish or close what is open first, then start the lesson";
const SHOWN: &str = "That was the step. It is undone again: your turn.";
const SHOWN_MORE: &str = "Everything you saw is undone again: your turn.";

/// What was done in a lesson or the list of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Did {
    /// The lesson at this place in `Lesson::all()`.
    Start(usize),
    ShowMe,
    /// While Show Me is on: the next step now, or all that are left.
    ShowNext,
    ShowRest,
    Skip,
    Detail(Detail),
    Stop,
    /// Back to the practice scene from another.
    Return,
}

/// The lesson that is on.
pub(super) struct Playing {
    pub lesson: usize,
    /// The practice scene's tab, and the one the user came from.
    scene: u64,
    back: u64,
    /// The user's own tool settings and tool bar tab.
    theirs: Box<Editor>,
    tab: (ToolSet, Category, bool),
    /// The rehearsal: the scene before the first step and after each.
    takes: Vec<Editor>,
    /// Steps done.
    pub done: usize,
    demo: Option<Demo>,
    pub note: &'static str,
    /// What is off in the step to do now.
    pub hint: Option<&'static str>,
}

/// Show Me, on its way.
struct Demo {
    before: Box<Editor>,
    /// The step it shows, and whether it goes on after it.
    step: usize,
    rest: bool,
    lines: VecDeque<&'static str>,
    next: f64,
}

impl Playing {
    pub(super) fn lesson(&self) -> &'static Lesson {
        &Lesson::all()[self.lesson]
    }

    pub(super) fn finished(&self) -> bool {
        self.done == self.lesson().steps.len()
    }

    pub(super) fn showing(&self) -> bool {
        self.demo.is_some()
    }

    /// The step to light: the one being shown, else the one to do.
    pub(super) fn step(&self) -> usize {
        self.demo.as_ref().map_or(self.done, |demo| demo.step)
    }

    /// Whether Show Me has steps left after the one it shows.
    pub(super) fn more_to_show(&self) -> bool {
        let last = self.lesson().steps.len() - 1;
        self.demo.as_ref().is_some_and(|d| d.step < last && !d.rest)
    }

    fn lines(&self, step: usize) -> VecDeque<&'static str> {
        let show = &self.lesson().steps[step].show;
        show.iter().map(String::as_str).collect()
    }
}

/// The lessons of this run of the app.
#[derive(Default)]
pub(super) struct Lessons {
    pub on: Option<Playing>,
    /// Asked for while drawing, done once everything has drawn.
    pub asked: Option<Did>,
    /// Where Show Me's own buttons are in the main window: a press there
    /// doesn't end it.
    pub controls: Option<Rect>,
    /// Lessons that failed their rehearsal.
    broken: BTreeSet<usize>,
    pub detail: Option<Detail>,
}

impl Lessons {
    /// The lessons that fit this version, as far as is known.
    pub(super) fn usable(&self) -> impl Iterator<Item = (usize, &'static Lesson)> + '_ {
        let all = Lesson::all().iter().enumerate();
        all.filter(|(i, l)| !self.broken.contains(i) && l.unknown_command().is_none())
    }
}

#[cfg(test)]
impl Playing {
    /// Show Me's clock, `seconds` on.
    pub(super) fn hurry(&mut self, seconds: f64) {
        if let Some(demo) = &mut self.demo {
            demo.next -= seconds;
        }
    }
}

#[cfg(test)]
impl Lessons {
    pub(super) fn leave_out(&mut self, lesson: usize) {
        self.broken.insert(lesson);
    }
}

#[cfg(test)]
impl Operandi {
    pub(super) fn try_lesson(&mut self, lesson: usize) -> std::result::Result<(), String> {
        self.try_this_lesson(&Lesson::all()[lesson])
    }

    pub(super) fn try_this_lesson(&mut self, lesson: &Lesson) -> std::result::Result<(), String> {
        self.open_practice_scene();
        self.rehearse(lesson).1
    }

    pub(super) fn start_this_lesson(&mut self, lesson: usize) {
        self.start_lesson(lesson);
    }
}

impl Operandi {
    /// Each frame, after everything has drawn.
    pub(super) fn lesson_frame(&mut self, ctx: &Context) {
        if let Some(did) = self.tips.lessons.asked.take() {
            self.do_lesson(ctx, did);
            ctx.request_repaint();
        }
        let Some(mut on) = self.tips.lessons.on.take() else {
            return;
        };
        if self.scene_place(on.scene).is_none() {
            // Its scene was closed from the Items list or the File menu.
            self.lesson_over(&on);
            return;
        }
        if self.in_lesson(&on) {
            self.show_me_frame(ctx, &mut on);
            if on.demo.is_none() && !on.finished() {
                let seen = Seen::of(self);
                let done = on.lesson().steps_done(&seen);
                let hint = on.lesson().steps.get(done).and_then(|s| s.hint(&seen));
                if hint != on.hint {
                    on.hint = hint;
                    ctx.request_repaint();
                }
                if done != on.done {
                    on.done = done;
                    on.note = "";
                    ctx.request_repaint();
                }
            }
        }
        self.tips.lessons.on = Some(on);
    }

    /// The lesson on the command `name`, if one fits this version.
    pub(super) fn lesson_about(&self, name: &str) -> Option<usize> {
        let named = |n: &str| find(n).map(|entry| entry.name);
        let wanted = named(name)?;
        let mut lessons = self.tips.lessons.usable();
        let found = lessons.find(|(_, lesson)| named(&lesson.about) == Some(wanted));
        found.map(|(i, _)| i)
    }

    /// The practice scene is the one being edited.
    pub(super) fn in_lesson(&self, on: &Playing) -> bool {
        self.scenes.active_tab().id == on.scene
    }

    fn do_lesson(&mut self, ctx: &Context, did: Did) {
        match did {
            Did::Start(lesson) => self.start_lesson(lesson),
            Did::Stop => self.stop_lesson(),
            Did::Detail(detail) => {
                self.tips.lessons.detail = Some(detail);
                self.change_tips(|seen| seen.lesson_detail = detail);
            }
            Did::Return => {
                let scene = self.tips.lessons.on.as_ref().map(|on| on.scene);
                if let Some(at) = scene.and_then(|id| self.scene_place(id)) {
                    self.switch_scene(at);
                }
            }
            Did::ShowNext => {
                if let Some(mut on) = self.tips.lessons.on.take() {
                    if self.in_lesson(&on) {
                        self.show_next(ctx, &mut on);
                    }
                    self.tips.lessons.on = Some(on);
                }
            }
            Did::ShowRest => {
                let on = self.tips.lessons.on.as_mut();
                if let Some(demo) = on.and_then(|on| on.demo.as_mut()) {
                    demo.rest = true;
                    demo.next = demo.next.min(ctx.input(|i| i.time) + BETWEEN);
                }
            }
            Did::ShowMe | Did::Skip => {
                let Some(mut on) = self.tips.lessons.on.take() else {
                    return;
                };
                if self.in_lesson(&on) && !on.finished() && on.demo.is_none() {
                    on.note = "";
                    if did == Did::Skip {
                        self.skip_step(&mut on);
                    } else {
                        on.demo = Some(Demo {
                            before: Box::new(self.editor.clone()),
                            step: on.done,
                            rest: false,
                            lines: on.lines(on.done),
                            next: ctx.input(|i| i.time),
                        });
                    }
                }
                self.tips.lessons.on = Some(on);
            }
        }
    }

    /// Starts a lesson, or the one that is on from its beginning.
    fn start_lesson(&mut self, lesson: usize) {
        self.end_show_me();
        if let Some(on) = &mut self.tips.lessons.on
            && on.lesson == lesson
            && self.scenes.active_tab().id == on.scene
        {
            on.done = 0;
            on.note = "";
            let start = on.takes[0].clone();
            self.put_scene(start);
            return;
        }
        let held = self.navigation.is_some() || self.editor.selection_start.is_some();
        if self.has_modal() || held {
            self.status = BUSY.into();
            return;
        }
        self.stop_lesson();
        let back = self.scenes.active_tab().id;
        let tab = (self.layouts.tool_set, self.category, self.layouts.uv_tab);
        let theirs = Box::new(self.open_practice_scene());
        let mut on = Playing {
            lesson,
            scene: self.scenes.active_tab().id,
            back,
            theirs,
            tab,
            takes: Vec::new(),
            done: 0,
            demo: None,
            note: "",
            hint: None,
        };
        let (takes, rehearsed) = self.rehearse(on.lesson());
        on.takes = takes;
        self.give_tab_back(&on);
        self.tips.view = View::Lesson;
        self.status = format!("Lesson: {}", on.lesson().title);
        self.tips.lessons.on = Some(on);
        if let Err(why) = rehearsed {
            let id = &Lesson::all()[lesson].id;
            log_ring::log_line!("The lesson {id} doesn't fit this version: {why}");
            self.tips.lessons.broken.insert(lesson);
            self.stop_lesson();
            if !self.has_lessons() {
                self.tips.view = View::Tip;
            }
            self.status = "That lesson doesn't fit this version of Operandi any more, so it is \
                           off the list. The User Guide still covers it."
                .into();
        }
    }

    /// Makes the lesson's scene in the open practice scene, plays every step
    /// with its own commands and goes back to the start. Returns the scene
    /// before the first step and after each, and which step fails, and why.
    fn rehearse(&mut self, lesson: &Lesson) -> (Vec<Editor>, std::result::Result<(), String>) {
        let scene = lesson.scene.iter().try_for_each(|line| {
            self.try_line(line)
                .map_err(|why| format!("the scene's \"{line}\": {why}"))
        });
        let history = &mut self.editor.history;
        history.undo.clear();
        history.redo.clear();
        let mut takes = vec![self.editor.clone()];
        let result = scene.and_then(|()| self.rehearse_steps(lesson, &mut takes));
        self.put_scene(takes[0].clone());
        (takes, result)
    }

    fn rehearse_steps(
        &mut self,
        lesson: &Lesson,
        takes: &mut Vec<Editor>,
    ) -> std::result::Result<(), String> {
        let early = lesson.steps_done(&Seen::of(self));
        if early > 0 {
            return Err(format!("step {early} is done before the lesson starts"));
        }
        for (i, step) in lesson.steps.iter().enumerate() {
            let n = i + 1;
            if let Some(say) = step.hint(&Seen::of(self)) {
                return Err(format!("step {n} says \"{say}\" before anything is off"));
            }
            for line in &step.show {
                // A line that fails may still leave the step done.
                let ran = self.try_line(line);
                if let (Err(why), true) = (ran, self.has_modal()) {
                    return Err(format!("step {n} ({}): \"{line}\" {why}", step.text));
                }
            }
            let seen = Seen::of(self);
            if let Some(missing) = step.done.missing(&seen) {
                let (text, said) = (&step.text, &self.status);
                return Err(format!(
                    "step {n} ({text}): after its commands {missing}. Operandi said: {said}"
                ));
            }
            let done = lesson.steps_done(&seen);
            if done != n {
                return Err(format!("doing step {n} does step {done} as well"));
            }
            takes.push(self.editor.clone());
        }
        Ok(())
    }

    /// Runs a line; fails with what it said, or the dialog it opened.
    fn try_line(&mut self, line: &str) -> std::result::Result<(), String> {
        self.last_failure = None;
        self.execute_line(line);
        if let Some(dialog) = self.open_dialog() {
            return Err(format!("opens the {dialog}: give it its values"));
        }
        self.last_failure.take().map_or(Ok(()), Err)
    }

    /// Runs the step's commands on the scene as the person has it; where
    /// that doesn't do, the rehearsal's scene takes its place.
    fn skip_step(&mut self, on: &mut Playing) {
        let next = on.done + 1;
        for line in &on.lesson().steps[on.done].show {
            self.execute_line(line);
        }
        if on.lesson().steps_done(&Seen::of(self)) != next {
            self.put_scene(on.takes[next].clone());
        }
        on.done = next;
    }

    fn show_me_frame(&mut self, ctx: &Context, on: &mut Playing) {
        let controls = self.tips.lessons.controls;
        let Some(demo) = &mut on.demo else {
            return;
        };
        let (now, stopped) = ctx.input(|i| {
            let key = |e: &Event| matches!(e, Event::Key { pressed: true, .. });
            let at = i.pointer.interact_pos();
            let own = at.is_some_and(|at| controls.is_some_and(|r| r.contains(at)));
            let press = i.pointer.any_pressed() && !own;
            (i.time, press || i.events.iter().any(key))
        });
        if !stopped && now < demo.next {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(demo.next - now));
            return;
        }
        if let Some(line) = demo.lines.pop_front()
            && !stopped
        {
            let wait = if demo.lines.is_empty() && !demo.rest {
                STAYS
            } else {
                BETWEEN
            };
            demo.next = now + wait;
            self.execute_line(line);
            ctx.request_repaint();
            return;
        }
        if demo.rest && !stopped && demo.step + 1 < on.lesson().steps.len() {
            self.show_next(ctx, on);
            return;
        }
        if let Some(demo) = on.demo.take() {
            on.note = if demo.step == on.done {
                SHOWN
            } else {
                SHOWN_MORE
            };
            self.put_scene(*demo.before);
        }
        ctx.request_repaint();
    }

    /// Show Me goes on to the next step, from where this one ends.
    fn show_next(&mut self, ctx: &Context, on: &mut Playing) {
        let Some(mut demo) = on.demo.take() else {
            return;
        };
        for line in demo.lines.drain(..) {
            self.execute_line(line);
        }
        let next = demo.step + 1;
        if on.lesson().steps_done(&Seen::of(self)) != next {
            self.put_scene(on.takes[next].clone());
        }
        if next < on.lesson().steps.len() {
            demo.step = next;
            demo.lines = on.lines(next);
        }
        demo.next = ctx.input(|i| i.time) + BETWEEN;
        on.demo = Some(demo);
        ctx.request_repaint();
    }

    /// Ends Show Me now, with the scene as it was before.
    fn end_show_me(&mut self) {
        let here = self.scenes.active_tab().id;
        let on = self.tips.lessons.on.as_mut();
        let demo = on
            .filter(|on| on.scene == here)
            .and_then(|on| on.demo.take());
        if let Some(demo) = demo {
            self.put_scene(*demo.before);
        }
    }

    /// Puts an earlier state of the practice scene back. The views have
    /// drawn up to the revision now, so it goes on from there.
    fn put_scene(&mut self, mut state: Editor) {
        state.revision = self.editor.revision.wrapping_add(1);
        self.editor = state;
        self.clear_fields();
    }

    /// Stop Lesson: the practice scene closes, and the user's comes back.
    pub(super) fn stop_lesson(&mut self) {
        let Some(on) = self.tips.lessons.on.take() else {
            return;
        };
        self.lesson_over(&on);
        if self
            .scene_place(on.scene)
            .is_some_and(|at| self.is_practice(at))
        {
            self.close_practice_scene(on.scene, *on.theirs, on.back);
        } else {
            // Saved as a file meanwhile: it is the user's and stays open.
            self.keep_tool_memory();
        }
        self.status = format!("Lesson stopped; back in {}", self.scene_label());
    }

    fn lesson_over(&mut self, on: &Playing) {
        self.give_tab_back(on);
        if self.tips.view == View::Lesson {
            self.tips.view = View::Lessons;
        }
    }

    /// The tool bar tab from before the lesson, whose tools changed it.
    fn give_tab_back(&mut self, on: &Playing) {
        (self.layouts.tool_set, self.category, self.layouts.uv_tab) = on.tab;
    }

    /// The level the person reads lessons at.
    pub(super) fn lesson_detail(&mut self) -> Detail {
        let path = self.environment.paths().tips();
        let lessons = &mut self.tips.lessons;
        *lessons.detail.get_or_insert_with(|| {
            use crate::prefs_file::PrefsFile;
            Tips::load(&path).lesson_detail
        })
    }
}
