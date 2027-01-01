//! The lessons in the Tips window and panel: the Tips and Lessons buttons
//! along the top, the list, and the lesson that is on.
use super::lesson::{Detail, Lesson, Line};
use super::lesson_play::{Did as Play, Playing};
use super::tip::with_keys;
use super::ui::record;
use super::{Did, View};
use crate::controls::unavailable::{Gate, unless};
use crate::*;

/// The Tips and Lessons buttons' row.
pub(super) const TOP_ROW: f32 = 34.;
const GAP: f32 = 8.;
const TITLE_SIZE: f32 = 18.;
const TEXT_SIZE: f32 = 14.;
/// The tick, or the step's number.
const MARK: f32 = 18.;
const ROUND: f32 = 4.;

impl Operandi {
    /// Whether there is anything beside the tips to choose.
    pub(super) fn has_lessons(&self) -> bool {
        self.tips.lessons.on.is_some() || self.tips.lessons.usable().next().is_some()
    }

    /// Tips and Lessons, in `row`.
    pub(super) fn tips_or_lessons(&self, ui: &mut Ui, row: Rect) -> Option<Did> {
        let mut did = None;
        let mut ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(row)
                .layout(egui::Layout::left_to_right(Align::Center)),
        );
        let lessons = if self.tips.lessons.on.is_some() {
            View::Lesson
        } else {
            View::Lessons
        };
        for (name, view) in [("Tips", View::Tip), ("Lessons", lessons)] {
            let on = (self.tips.view == View::Tip) == (view == View::Tip);
            let button = theme::lit::label(&mut ui, on, name);
            record(name, button.rect);
            if button.clicked() {
                did = Some(Did::View(view));
            }
        }
        did
    }

    /// The list, or the lesson that is on, `width` wide.
    pub(super) fn lessons_page(&mut self, ui: &mut Ui, width: f32) -> Option<Did> {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        ui.add_space(4.);
        let did = match self.tips.lessons.on.take() {
            Some(on) if self.tips.view == View::Lesson => {
                let did = self.lesson_page(ui, &on);
                self.tips.lessons.on = Some(on);
                did
            }
            on => {
                self.tips.lessons.on = on;
                self.lesson_list(ui)
            }
        };
        ui.add_space(GAP);
        did.map(Did::Lesson)
    }

    fn words(&self, text: &str) -> String {
        with_keys(text, |action| self.tip_key(action))
    }

    fn lesson_list(&self, ui: &mut Ui) -> Option<Play> {
        let mut did = None;
        for (i, lesson) in self.tips.lessons.usable() {
            card(ui, theme::control(), |ui| {
                text(ui, &self.words(&lesson.title), TEXT_SIZE, theme::text());
                text(ui, &self.words(&lesson.goal), SMALL, theme::weak_text());
                let start = ui.button("Start Lesson");
                record("start", start.rect);
                if start.clicked() {
                    did = Some(Play::Start(i));
                }
            });
        }
        let note = "A lesson opens a practice scene of its own. Yours stays as it is.";
        text(ui, note, SMALL, theme::weak_text());
        did
    }

    fn lesson_page(&mut self, ui: &mut Ui, on: &Playing) -> Option<Play> {
        let lesson = on.lesson();
        let detail = self.lesson_detail();
        text(ui, &self.words(&lesson.title), TITLE_SIZE, theme::text());
        let mut did = None;
        ui.horizontal_wrapped(|ui| {
            for level in Detail::ALL {
                let button = theme::lit::label(ui, detail == level, level.label());
                record(level.label(), button.rect);
                if button.clicked() {
                    did = Some(Play::Detail(level));
                }
            }
        });
        if detail == Detail::Goal {
            text(ui, &self.words(&lesson.goal), TEXT_SIZE, theme::text());
        }
        self.lesson_lines(ui, lesson, detail, on.step());
        let here = self.in_lesson(on);
        let hint = on.hint.filter(|_| here && !on.showing() && !on.finished());
        if let Some(hint) = hint {
            text(ui, &self.words(hint), TEXT_SIZE, theme::error());
        }
        if on.finished() {
            ui.add_space(GAP);
            text(ui, &self.words(&lesson.finished), TEXT_SIZE, theme::text());
        } else if !on.note.is_empty() {
            text(ui, on.note, TEXT_SIZE, theme::text());
        }
        let buttons = ui.horizontal_wrapped(|ui| {
            let mut add = |ui: &mut Ui, name, tip, on: bool, play| {
                let why = unless(on, "What is left is already being shown");
                let button = ui.gated(why, Button::new(name)).on_hover_text(tip);
                record(name, button.rect);
                if button.clicked() {
                    did = Some(play);
                }
            };
            if !here {
                let tip = "Opens the lesson's practice scene again";
                add(ui, "Back to Practice", tip, true, Play::Return);
            } else if on.finished() {
                let tip = "Starts this lesson from the beginning";
                add(ui, "Do It Again", tip, true, Play::Start(on.lesson));
            } else if on.showing() {
                let more = on.more_to_show();
                let tip = "Goes straight on to showing the next step";
                add(ui, "Next Step", tip, more, Play::ShowNext);
                let tip = "Shows all the steps that are left, then undoes them";
                add(ui, "Show the Rest", tip, more, Play::ShowRest);
            } else {
                let tip = "Does this step once for you to see, then undoes it";
                add(ui, "Show Me", tip, true, Play::ShowMe);
                let tip = "Does this step for you and goes on to the next";
                add(ui, "Skip Step", tip, true, Play::Skip);
            }
            let tip = "Closes the practice scene and goes back to yours";
            add(ui, "Stop Lesson", tip, true, Play::Stop);
        });
        let main = ui.ctx().viewport_id() == egui::ViewportId::ROOT;
        let own = main && on.showing();
        self.tips.lessons.controls = own.then_some(buttons.response.rect);
        let note = if here {
            "This is a practice scene. Yours is untouched."
        } else {
            "The lesson waits in its practice scene."
        };
        text(ui, note, SMALL, theme::weak_text());
        did
    }

    /// The steps, with a tick on those done and the one to do now lit.
    fn lesson_lines(&self, ui: &mut Ui, lesson: &Lesson, detail: Detail, done: usize) {
        ui.spacing_mut().item_spacing.y = 2.;
        let mut first = 0;
        for (
            n,
            Line {
                text: words,
                why,
                last,
            },
        ) in lesson.lines(detail).into_iter().enumerate()
        {
            let now = (first..=last).contains(&done);
            let fill = if now {
                theme::control()
            } else {
                Color32::TRANSPARENT
            };
            let ink = if done < first {
                theme::weak_text()
            } else {
                theme::text()
            };
            card(ui, fill, |ui| {
                ui.horizontal_top(|ui| {
                    let (mark, _) = ui.allocate_exact_size(Vec2::splat(MARK), Sense::hover());
                    if done > last {
                        tick(ui, mark);
                    } else {
                        let font = FontId::proportional(TEXT_SIZE);
                        let n = (n + 1).to_string();
                        let middle = Align2::CENTER_CENTER;
                        ui.painter().text(mark.center(), middle, n, font, ink);
                    }
                    ui.vertical(|ui| {
                        text(ui, &self.words(words), TEXT_SIZE, ink);
                        if now && !why.is_empty() {
                            text(ui, &self.words(why), SMALL, theme::weak_text());
                        }
                    });
                });
            });
            first = last + 1;
        }
        ui.spacing_mut().item_spacing.y = GAP;
    }
}

const SMALL: f32 = 13.;

fn text(ui: &mut Ui, words: &str, size: f32, ink: Color32) {
    ui.add(egui::Label::new(egui::RichText::new(words).size(size).color(ink)).wrap());
}

/// A rounded box as wide as the page.
fn card(ui: &mut Ui, fill: Color32, inside: impl FnOnce(&mut Ui)) {
    let frame = Frame::new()
        .fill(fill)
        .corner_radius(ROUND)
        .inner_margin(Margin::symmetric(8, 6));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.;
        inside(ui);
    });
}

fn tick(ui: &Ui, area: Rect) {
    let points = [vec2(-5., 0.), vec2(-1.5, 4.), vec2(5., -4.)].map(|v| area.center() + v);
    let line = Stroke::new(2_f32, theme::orange());
    ui.painter().add(Shape::line(points.into(), line));
}
