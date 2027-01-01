//! Lessons (UIC-334), and the check that plays every one that ships.
//!
//! 1. A lesson file that doesn't read, names another app or fails its own
//!    rules is a mistake in the file: the test fails.
//! 2. A lesson a change elsewhere broke only warns, naming the step
//!    (`every_lesson_plays`), because the app then leaves it off its list.
//!    `OPERANDI_LESSONS_STRICT=1` makes that fail too.
//! 3. A person's own way through counts: real clicks, keys and drags.
//! 4. Show Me undoes itself, Skip Step goes on, and Stop Lesson gives the
//!    scene, the tool settings and the tool bar tab back.
use super::lesson::Lesson;
use super::lesson_play::Did;
use super::tests::{guide_names, in_tips};
use super::ui::RECTS;
use super::*;
use crate::tests::{box_app, draw, key, pointer};

const SIZE: Vec2 = vec2(1440., 900.);

struct Test {
    a: Operandi,
    ctx: Context,
}

impl Test {
    /// The Tips panel, or with `window` the Tips window, in an app with a
    /// box of the user's own.
    fn new(window: bool) -> Test {
        let mut t = Test {
            a: box_app(),
            ctx: Context::default(),
        };
        t.a.native_panels = true;
        t.a.tips.launch_done = true;
        if !window {
            t.a.execute("operandi.panel.show kind:{Tips}");
        }
        t.frame(vec![]);
        t
    }

    fn frame(&mut self, events: Vec<Event>) {
        draw(&mut self.a, &self.ctx, SIZE, events);
    }

    /// Lets `seconds` of the app's clock pass.
    fn wait(&mut self, seconds: f64) {
        let on = self.a.tips.lessons.on.as_mut();
        if let Some(on) = on {
            on.hurry(seconds);
        }
        self.frame(vec![]);
    }

    fn click_at(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![pointer(at, true, Modifiers::NONE)]);
        self.frame(vec![pointer(at, false, Modifiers::NONE)]);
        self.frame(vec![]);
    }

    fn rect(&self, name: &str) -> Option<Rect> {
        RECTS.with(|r| {
            let rects = r.borrow();
            rects.iter().find(|(n, _)| *n == name).map(|(_, r)| *r)
        })
    }

    fn click(&mut self, name: &str) {
        let rect = self.rect(name);
        self.click_at(rect.unwrap_or_else(|| panic!("no {name}")).center());
    }

    fn start(&mut self, about: &str) {
        self.a
            .execute(&format!("operandi.help.lessons about:{{{about}}}"));
        self.frame(vec![]);
        self.frame(vec![]);
        assert!(self.a.tips.lessons.on.is_some(), "{}", self.a.status);
    }

    fn press(&mut self, key: Key) {
        // A digit comes with where it sits, as the window reports it.
        let digit = crate::input::physical_digit(key);
        for pressed in [true, false] {
            let number = digit.map(|digit| crate::native::NumberKey {
                digit,
                keypad: false,
                pressed,
            });
            self.a.native_numbers = number.into_iter().collect();
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.frame(vec![]);
    }

    fn done(&self) -> usize {
        self.a
            .tips
            .lessons
            .on
            .as_ref()
            .expect("a lesson is on")
            .done
    }

    fn polygons(&self) -> usize {
        self.a.editor.scene.active().unwrap().mesh.faces.len()
    }
}

#[test]
fn every_lesson_file_reads() {
    assert_eq!(
        Lesson::all().len(),
        Lesson::files(),
        "a lesson doesn't read"
    );
    let names = guide_names();
    let a = box_app();
    for lesson in Lesson::all() {
        let id = &lesson.id;
        assert!(!lesson.steps.is_empty(), "{id} has no steps");
        let mut words = vec![&lesson.title, &lesson.goal, &lesson.finished];
        for step in &lesson.steps {
            words.extend([&step.text, &step.why].into_iter().chain(&step.short));
            words.extend(step.hints.iter().map(|hint| &hint.say));
            assert!(!step.show.is_empty(), "{id}: nothing shows {}", step.text);
        }
        for text in words {
            for word in text.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
                assert!(!names.iter().any(|n| n == word), "{id} names {word}");
            }
            super::tip::with_keys(text, |action| {
                assert!(a.bindings.contains_key(action), "{id}: {action}");
                None
            });
        }
        // The Short level ends where the lesson does.
        let last = lesson.steps.last().unwrap();
        assert!(
            last.short.is_some(),
            "{id}: its last step has no short line"
        );
    }
}

/// What a lesson that a change elsewhere broke says: the lesson, the step
/// and what is wrong. Enough to mend it.
#[test]
fn every_lesson_plays() {
    use std::io::Write;
    let mut broken = Vec::new();
    for (i, lesson) in Lesson::all().iter().enumerate() {
        let mut a = box_app();
        let why = match lesson.unknown_command() {
            Some(line) => Some(format!("it names \"{line}\", which isn't a command")),
            None => a.try_lesson(i).err(),
        };
        if let Some(why) = why {
            broken.push(format!("assets/lessons/{}.json: {why}", lesson.id));
        }
    }
    for line in &broken {
        // Past the test harness, which keeps a passing test's words. GitHub
        // shows the line on the pull request.
        let file = "crates/operandi-app/assets/lessons/README.md";
        let _ = writeln!(
            std::io::stderr(),
            "::warning file={file},title=A lesson needs mending::{line}"
        );
    }
    let strict = std::env::var("OPERANDI_LESSONS_STRICT").is_ok_and(|v| v == "1");
    assert!(!strict || broken.is_empty(), "{broken:#?}");
}

/// The Bevel lesson ships with the player, so this one must work.
#[test]
fn the_bevel_lesson_fits_this_version() {
    let at = Lesson::all().iter().position(|l| l.id == "bevel").unwrap();
    assert_eq!(box_app().try_lesson(at), Ok(()));
}

#[test]
fn a_lesson_that_no_longer_fits_says_which_step_and_leaves_the_list() {
    let mut lesson = Lesson::all()[0].clone();
    lesson.steps[2].show = vec!["Extrude".into()];
    let why = box_app().try_this_lesson(&lesson).unwrap_err();
    assert!(why.starts_with("step 3 (Start Bevel"), "{why}");
    assert!(why.contains("not Bevel"), "{why}");
    lesson.steps[2].at = "No Such Command".into();
    assert_eq!(lesson.unknown_command(), Some("No Such Command"));
    let mut a = box_app();
    a.tips.lessons.leave_out(0);
    assert_eq!(a.lesson_about(&Lesson::all()[0].about), None);
}

/// A scene that can't be made is named too, not only a step.
#[test]
fn a_scene_line_that_fails_is_named() {
    let mut lesson = Lesson::all()[0].clone();
    lesson.scene.push("item.name".into());
    let mut a = box_app();
    let why = a.try_this_lesson(&lesson).unwrap_err();
    assert!(why.contains("the scene's \"item.name\""), "{why}");
}

#[test]
fn a_person_does_the_bevel_lesson_with_keys_and_the_mouse() {
    let mut t = Test::new(false);
    let own = t.a.editor.scene.clone();
    t.start("Bevel");
    assert_eq!((t.done(), t.polygons()), (0, 6));
    assert!(t.a.in_practice_scene() && !t.a.dirty());
    assert_eq!(t.a.scene_name(), "Practice");
    let digit = t.a.shortcut_binding("Polygons").unwrap().to_owned();
    assert_eq!(digit, "3");
    t.press(Key::Num3);
    assert_eq!(t.done(), 1, "{}", t.a.status);
    // From above, the cube's top is in the middle of the view.
    t.a.camera.view = crate::View::Top;
    t.a.camera.target = DVec3::ZERO;
    t.frame(vec![]);
    let middle = t.a.viewport_rect.center();
    t.click_at(middle);
    assert_eq!(t.done(), 2, "{}", t.a.status);
    t.press(Key::B);
    assert_eq!(t.done(), 3, "{}", t.a.status);
    let from = middle + vec2(60., 60.);
    t.frame(vec![Event::PointerMoved(from)]);
    t.frame(vec![pointer(from, true, Modifiers::NONE)]);
    for i in 1..=8 {
        t.frame(vec![Event::PointerMoved(from + vec2(10., -10.) * i as f32)]);
    }
    let to = from + vec2(80., -80.);
    t.frame(vec![pointer(to, false, Modifiers::NONE)]);
    t.frame(vec![]);
    assert_eq!((t.done(), t.polygons()), (4, 10), "{}", t.a.status);
    t.press(Key::Q);
    assert!(t.a.tips.lessons.on.as_ref().unwrap().finished());
    t.click("Do It Again");
    assert_eq!((t.done(), t.polygons()), (0, 6));
    t.click("Stop Lesson");
    assert!(t.a.tips.lessons.on.is_none());
    assert_eq!(t.a.scenes.tabs.len(), 1);
    assert!(t.a.editor.scene == own, "the user's scene is as it was");
    assert!(!t.a.in_practice_scene());
}

#[test]
fn show_me_undoes_itself_and_skip_step_goes_on() {
    let mut t = Test::new(false);
    t.start("Bevel");
    for step in 0..5 {
        assert_eq!(t.done(), step);
        let before = t.a.editor.scene.clone();
        t.click("Show Me");
        let on = t.a.tips.lessons.on.as_ref().unwrap();
        assert!(on.showing());
        let lines = on.lesson().steps[step].show.len();
        for _ in 0..=lines {
            t.wait(2.);
        }
        let on = t.a.tips.lessons.on.as_ref().unwrap();
        assert!(!on.showing() && !on.note.is_empty());
        assert_eq!(t.done(), step, "the step is still the person's");
        assert!(t.a.editor.scene == before, "step {step}");
        t.click("Skip Step");
        assert_eq!(t.done(), step + 1, "{}", t.a.status);
    }
    assert_eq!(t.polygons(), 10);
}

#[test]
fn show_me_goes_on_to_the_end_when_asked() {
    let mut t = Test::new(false);
    t.start("Bevel");
    let before = t.a.editor.scene.clone();
    t.click("Show Me");
    // Straight on: the buttons don't end it, as a press elsewhere does.
    t.click("Next Step");
    let step = |t: &Test| t.a.tips.lessons.on.as_ref().unwrap().step();
    assert_eq!((step(&t), t.done()), (1, 0));
    t.click("Show the Rest");
    let mut most = 0;
    for _ in 0..40 {
        t.wait(2.);
        most = most.max(t.polygons());
    }
    assert_eq!(most, 10, "the whole bevel was shown");
    let on = t.a.tips.lessons.on.as_ref().unwrap();
    assert!(!on.showing() && !on.note.is_empty());
    assert_eq!(t.done(), 0);
    assert!(t.a.editor.scene == before);
}

#[test]
fn it_says_what_is_off_until_it_is_put_right() {
    let mut t = Test::new(false);
    t.start("Bevel");
    t.click("Skip Step");
    let hint = |t: &mut Test, line: &str| {
        t.a.execute(line);
        t.frame(vec![]);
        t.frame(vec![]);
        t.a.tips.lessons.on.as_ref().unwrap().hint
    };
    let side = hint(
        &mut t,
        "operandi.select.elements layer:1 type:polygon mode:set numbers:0",
    );
    assert!(side.is_some_and(|h| h.contains("side")), "{side:?}");
    let all = hint(&mut t, "Select All");
    assert!(all.is_some_and(|h| h.contains("only")), "{all:?}");
    let right = "operandi.select.elements layer:1 type:polygon mode:set numbers:5";
    assert_eq!(hint(&mut t, right), None);
    assert_eq!(t.done(), 2);
}

#[test]
fn a_press_ends_show_me() {
    let mut t = Test::new(false);
    t.start("Bevel");
    t.click("Show Me");
    assert_eq!(t.a.editor.scene.selection.mode, Mode::Polygon);
    t.frame(vec![key(Key::F12)]);
    let on = t.a.tips.lessons.on.as_ref().unwrap();
    assert!(!on.showing());
    assert_eq!(t.a.editor.scene.selection.mode, Mode::Item);
}

/// The open tool, Bevel's own last values, Symmetry and the tool bar tab are
/// the user's again, and a lesson never writes the tools' memory.
#[test]
fn stopping_gives_everything_back() {
    let mut t = Test::new(false);
    t.a.execute("Toggle Symmetry");
    t.a.execute("Polygons");
    t.a.execute("Bevel");
    t.a.execute("tool.attr poly.bevel segments 4");
    t.a.category = toolbox::Category::Create;
    t.frame(vec![]);
    let (before, symmetry) = (t.a.editor.scene.clone(), t.a.editor.symmetry);
    let presets = t.a.editor.presets.clone();
    t.start("Bevel");
    assert!(t.a.editor.symmetry.axis.is_none(), "a lesson starts plain");
    for _ in 0..4 {
        t.click("Skip Step");
    }
    t.click("Stop Lesson");
    assert!(t.a.editor.scene == before);
    assert_eq!(t.a.editor.symmetry, symmetry);
    assert!(t.a.editor.presets == presets);
    assert_eq!(t.a.category, toolbox::Category::Create);
    let live = t.a.editor.session.live.as_ref();
    assert_eq!(live.map(|l| l.tool), Some(Tool::Bevel), "still open");
}

#[test]
fn another_scene_waits_for_the_lesson_and_closing_it_ends_it() {
    let mut t = Test::new(false);
    t.start("Bevel");
    t.click("Skip Step");
    assert!(t.a.switch_scene(0));
    t.frame(vec![]);
    t.frame(vec![]);
    assert!(t.rect("Show Me").is_none());
    t.click("Back to Practice");
    assert!(t.a.in_practice_scene());
    assert_eq!(t.done(), 1);
    // Nothing to save, so it closes without a question.
    t.a.execute("scene.close");
    t.frame(vec![]);
    assert!(t.a.pending.is_none());
    assert!(t.a.tips.lessons.on.is_none());
    assert_eq!(t.a.tips.view, View::Lessons);
    assert_eq!(t.a.scenes.tabs.len(), 1);
}

#[test]
fn the_window_plays_lessons_too() {
    let mut t = Test::new(true);
    t.a.execute("operandi.help.tips");
    t.frame(vec![]);
    t.click("Lessons");
    t.click("start");
    assert!(t.a.in_practice_scene());
    // Not clicks: a test draws the window over the 3D view, which would see
    // them too.
    for _ in 0..3 {
        t.a.tips.lessons.asked = Some(Did::Skip);
        t.frame(vec![]);
        t.frame(vec![]);
    }
    assert_eq!(t.done(), 3, "{}", t.a.status);
    assert!(t.a.editor.session.live.is_some());
    // Esc is the scene's: it drops the tool, and the lesson goes on.
    t.frame(vec![key(Key::Escape)]);
    t.frame(vec![]);
    assert!(t.a.editor.session.live.is_none());
    assert!(in_tips(&t.a) && t.a.tips.lessons.on.is_some());
    assert_eq!(t.done(), 2, "back at starting Bevel");
    t.a.tips.lessons.asked = Some(Did::Stop);
    t.frame(vec![]);
    assert_eq!(t.a.scenes.tabs.len(), 1);
}

#[test]
fn the_level_is_remembered() {
    let mut t = Test::new(false);
    t.start("Bevel");
    assert_eq!(t.a.lesson_detail(), Detail::Detailed);
    for level in [Detail::Short, Detail::Goal] {
        t.click(level.label());
        t.a.tips.lessons.detail = None;
        assert_eq!(t.a.lesson_detail(), level);
    }
    let lines = |d| Lesson::all()[0].lines(d).len();
    let count = (
        lines(Detail::Goal),
        lines(Detail::Short),
        lines(Detail::Detailed),
    );
    assert_eq!(count, (0, 3, 5));
}

/// A practice scene saved as a file is the user's from then on.
#[test]
fn a_saved_practice_scene_stays() {
    let mut t = Test::new(false);
    t.start("Bevel");
    t.a.path = Some("mine.opscene".into());
    assert!(!t.a.in_practice_scene());
    t.click("Stop Lesson");
    assert_eq!(t.a.scenes.tabs.len(), 2, "the saved one is still open");
}

/// Nothing runs out of the panel, at any width.
#[test]
fn a_lesson_fits_any_width() {
    let mut a = box_app();
    a.start_this_lesson(0);
    let ctx = Context::default();
    theme::install(&ctx);
    for width in [200., 240., 320., 520.] {
        for level in Detail::ALL {
            a.tips.lessons.detail = Some(level);
            let area = Rect::from_min_size(Pos2::ZERO, vec2(width, 900.));
            for _ in 0..2 {
                let input = RawInput {
                    screen_rect: Some(area),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    let panel = CentralPanel::default().frame(Frame::NONE);
                    panel.show(ctx, |ui| a.tips_panel(ui, area));
                });
            }
            for (name, rect) in RECTS.with(|r| r.borrow().clone()) {
                assert!(area.contains_rect(rect), "{name}, {width} wide: {rect:?}");
            }
        }
    }
}

/// The checks the Falloffs and Mesh Stack lessons need.
#[test]
fn a_falloff_and_a_mesh_stack_step_count() {
    use super::lesson::{Done, Seen};
    let done = |text: &str| serde_json::from_str::<Done>(text).unwrap();
    let (falloff, off) = (
        done(r#"{"falloff": "Linear"}"#),
        done(r#"{"falloff": "none"}"#),
    );
    let stack = done(r#"{"meshStack": ["Polygon Bevel"]}"#);
    let mut a = box_app();
    let seen = Seen::of(&a);
    assert!(falloff.missing(&seen).is_some() && stack.missing(&seen).is_some());
    assert_eq!(off.missing(&seen), None);
    a.execute("Falloff Linear");
    a.execute("meshop.create type:poly.bevel.item");
    let seen = Seen::of(&a);
    assert_eq!(falloff.missing(&seen), None, "{}", a.status);
    assert_eq!(stack.missing(&seen), None, "{}", a.status);
    assert!(off.missing(&seen).is_some());
}

/// Leonard's own lesson, in this format: two bevels in one go. It shows
/// that a second drag with Shift can be written, checked and hinted at.
#[test]
fn a_rim_and_a_recess_can_be_written() {
    let text = include_str!("rim_and_recess.json");
    let lesson: Lesson = serde_json::from_str(text).unwrap();
    assert_eq!(box_app().try_this_lesson(&lesson), Ok(()));
}
