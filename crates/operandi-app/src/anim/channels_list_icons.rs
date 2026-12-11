//! The Channels panel's small pictures (spec v1.1, ICONS.md): the header's
//! icon buttons (CHL-130..133), the S column's state marks (CHL-160..163)
//! and the Haul column's mouse marks (CHL-181, 182).
//!
//! PLACEHOLDERS (UIC icons rule): every picture here is drawn in code
//! until the icon studio renders the ICONS.md set on the maintainer's Mac.
//! The studio's PNGs then replace `paint_header` and the haul marks; the S
//! marks stay painted (they are status lights, UIC-112, drawn in code like
//! the other panels' lights).
use crate::form::status::ChannelStatus;
use crate::*;

/// The header's buttons, in the reference order (CHL-130).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeaderIcon {
    Lock,
    LoadSelected,
    GroupMembers,
    AnimatedOnly,
    Transform,
    ItemChannels,
    Search,
    /// The view options menu (CHL-200).
    Gear,
}

impl HeaderIcon {
    /// CHL-133: the five load toggles carry a small grey corner square.
    fn corner_square(self) -> bool {
        matches!(
            self,
            Self::Lock
                | Self::GroupMembers
                | Self::AnimatedOnly
                | Self::Transform
                | Self::ItemChannels
        )
    }
}

/// An icon button's side, points (CHL-130: about 18).
pub(crate) const BUTTON: f32 = 18.;
/// The on frame's width, points (CHL-132).
const ON_FRAME: f32 = 2.;
/// The S column's marks, points across (CHL-160: about 10).
const MARK: f32 = 10.;

/// An icon-only header button. `on` draws the orange frame of a toggle
/// that is on (CHL-132); `None` is a one-shot button. `why` greys it with
/// its reason (UIC-24).
pub(crate) fn icon_button(
    ui: &mut Ui,
    icon: HeaderIcon,
    on: Option<bool>,
    why: Option<&str>,
) -> Response {
    let sense = if why.is_none() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(BUTTON), sense);
    let enabled = why.is_none() && ui.is_enabled();
    if response.hovered() && enabled {
        ui.painter().rect_filled(rect, 2., theme::hover());
    }
    let color = if enabled {
        theme::text()
    } else {
        theme::disabled_text()
    };
    // CHL-190: the open search row fills the funnel instead of framing it.
    let lit = icon == HeaderIcon::Search && on == Some(true);
    paint_header(ui.painter(), rect.shrink(3.), icon, color, lit);
    if on == Some(true) && !lit {
        ui.painter().rect_stroke(
            rect.shrink(ON_FRAME / 2.),
            2.,
            Stroke::new(ON_FRAME, theme::orange()),
            StrokeKind::Inside,
        );
    }
    match why {
        Some(why) => response.on_hover_text(why),
        None => response,
    }
}

/// Draws a header picture in `r`. `lit` fills the funnel orange while
/// the search row is open (CHL-190).
pub(crate) fn paint_header(p: &Painter, r: Rect, icon: HeaderIcon, color: Color32, lit: bool) {
    let s = Stroke::new(1.2_f32, color);
    let c = r.center();
    match icon {
        HeaderIcon::Lock => {
            let body = Rect::from_min_max(pos2(r.left() + 1., c.y - 1.), r.right_bottom());
            p.rect_filled(body, 1., color);
            let shackle = Rect::from_center_size(pos2(c.x, c.y - 3.), vec2(6., 7.));
            p.rect_stroke(shackle, 3., s, StrokeKind::Middle);
        }
        HeaderIcon::LoadSelected => {
            // A list with an arrow coming in from the left.
            for i in 0..3 {
                let y = r.top() + 2. + i as f32 * 4.;
                p.hline(c.x..=r.right(), y, s);
            }
            p.arrow(pos2(r.left(), c.y + 3.), vec2(6., 0.), s);
        }
        HeaderIcon::GroupMembers => {
            for (dx, dy) in [(-3., -2.), (3., -2.), (0., 3.)] {
                p.circle_stroke(c + vec2(dx, dy), 2.5, s);
            }
        }
        HeaderIcon::AnimatedOnly => {
            // A curve with a key diamond.
            let pts = [
                pos2(r.left(), r.bottom() - 1.),
                pos2(c.x - 2., r.top() + 3.),
                pos2(c.x + 2., r.bottom() - 3.),
                pos2(r.right(), r.top() + 1.),
            ];
            p.line(pts.to_vec(), s);
            let k = c;
            p.add(egui::Shape::convex_polygon(
                vec![
                    k + vec2(0., -2.5),
                    k + vec2(2.5, 0.),
                    k + vec2(0., 2.5),
                    k + vec2(-2.5, 0.),
                ],
                color,
                Stroke::NONE,
            ));
        }
        HeaderIcon::Transform => {
            // The move cross.
            p.arrow(c, vec2(r.width() / 2., 0.), s);
            p.arrow(c, vec2(-r.width() / 2., 0.), s);
            p.arrow(c, vec2(0., r.height() / 2.), s);
            p.arrow(c, vec2(0., -r.height() / 2.), s);
        }
        HeaderIcon::ItemChannels => {
            // A cube outline.
            let front = Rect::from_min_size(pos2(r.left(), r.top() + 3.), vec2(8., 8.));
            p.rect_stroke(front, 0., s, StrokeKind::Middle);
            let back = front.translate(vec2(3., -3.));
            p.rect_stroke(back, 0., s, StrokeKind::Middle);
        }
        HeaderIcon::Search => {
            let funnel = vec![
                pos2(r.left(), r.top() + 1.),
                pos2(r.right(), r.top() + 1.),
                pos2(c.x + 1.5, c.y + 1.),
                pos2(c.x + 1.5, r.bottom()),
                pos2(c.x - 1.5, r.bottom() - 1.5),
                pos2(c.x - 1.5, c.y + 1.),
            ];
            let fill = if lit {
                theme::orange()
            } else {
                Color32::TRANSPARENT
            };
            p.add(egui::Shape::convex_polygon(funnel, fill, s));
        }
        HeaderIcon::Gear => paint_gear(p, c, r.width() / 2., color),
    }
    if icon.corner_square() {
        let sq = Rect::from_min_size(r.right_bottom() + vec2(-1., -1.), vec2(3., 3.));
        p.rect_filled(sq, 0., theme::weak_text());
    }
}

/// A cog with a hole (CHL-161), radius `r`.
pub(crate) fn paint_gear(p: &Painter, c: Pos2, r: f32, color: Color32) {
    const TEETH: usize = 6;
    for i in 0..TEETH {
        let a = i as f32 / TEETH as f32 * std::f32::consts::TAU;
        let dir = vec2(a.cos(), a.sin());
        p.line_segment(
            [c + dir * r * 0.55, c + dir * r],
            Stroke::new(r * 0.45, color),
        );
    }
    p.circle_stroke(c, r * 0.55, Stroke::new(r * 0.35, color));
}

/// Colours of the S marks (CHL-160).
mod mark {
    use super::Color32;
    pub(super) const CONSTANT: Color32 = Color32::from_rgb(150, 150, 150);
    pub(super) const ANIMATED: Color32 = Color32::from_rgb(140, 220, 120);
    pub(super) const KEY: Color32 = Color32::from_rgb(225, 60, 50);
    pub(super) const MIXED: Color32 = Color32::from_rgb(130, 190, 240);
    pub(super) const DRIVEN: Color32 = Color32::from_rgb(170, 160, 235);
    pub(super) const UNDEFINED: Color32 = Color32::from_rgb(240, 230, 150);
    pub(super) const RING: Color32 = Color32::from_rgb(200, 200, 200);
}

/// What the S column draws for a row (CHL-160..163).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StateMark {
    /// At its default: nothing (CHL-165).
    Nothing,
    /// A filled dot (constant, animated, key, mixed, undefined).
    Dot(ChannelStatus),
    /// A computed value (matrix rows, CHL-161): a lavender gear.
    Computed,
    /// Driven by a link: the gear with an arrow running into it (CHL-162).
    Driven,
    /// Drives a link: a ring with an arrow coming out (CHL-163).
    Driver,
}

impl StateMark {
    pub(crate) fn of(status: Option<ChannelStatus>) -> Self {
        match status.unwrap_or_default() {
            ChannelStatus::None => Self::Nothing,
            ChannelStatus::Driven => Self::Driven,
            ChannelStatus::Driver => Self::Driver,
            s => Self::Dot(s),
        }
    }

    /// The tooltip words (CHL-164).
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::Nothing => "Default value",
            Self::Dot(ChannelStatus::Key) => "Key at the current time",
            Self::Dot(ChannelStatus::Animated) => "Animated: no key at the current time",
            Self::Dot(ChannelStatus::Edited) => "Edited, not keyed yet",
            Self::Dot(ChannelStatus::Mixed) => "Mixed: the listed items differ",
            Self::Dot(ChannelStatus::Undefined) => "Undefined",
            Self::Dot(_) => "Constant value",
            Self::Computed => "Computed by Operandi",
            Self::Driven => "Driven by a channel link",
            Self::Driver => "Drives a channel link",
        }
    }
}

/// Draws `mark` centred at `c`; `enabled` greys it with its row.
pub(crate) fn paint_mark(p: &Painter, c: Pos2, mark: StateMark, enabled: bool) {
    let r = MARK / 2.;
    let grey = |col: Color32| {
        if enabled { col } else { theme::disabled_text() }
    };
    match mark {
        StateMark::Nothing => {}
        StateMark::Dot(status) => {
            let col = match status {
                ChannelStatus::Key => mark::KEY,
                ChannelStatus::Animated => mark::ANIMATED,
                ChannelStatus::Mixed => mark::MIXED,
                ChannelStatus::Undefined => mark::UNDEFINED,
                _ => mark::CONSTANT,
            };
            p.circle_filled(c, r - 1., grey(col));
            if status == ChannelStatus::Edited {
                // TK-41 (Operandi's own): an edit not keyed yet keeps its
                // red rim so it reads as about to be lost.
                p.circle_stroke(c, r - 1., Stroke::new(1.2_f32, grey(mark::KEY)));
            }
        }
        StateMark::Computed => paint_gear(p, c, r, grey(mark::DRIVEN)),
        StateMark::Driven => {
            paint_gear(p, c + vec2(1.5, 0.), r - 0.5, grey(mark::DRIVEN));
            paint_link_arrow(p, c + vec2(-2.5, 0.), grey(Color32::WHITE));
        }
        StateMark::Driver => {
            p.circle_stroke(
                c + vec2(-1.5, 0.),
                r - 1.5,
                Stroke::new(1.2_f32, grey(mark::RING)),
            );
            paint_link_arrow(p, c + vec2(2.5, 0.), grey(Color32::WHITE));
        }
    }
}

/// The white, dark-outlined right-pointing arrow (CHL-162, 163).
fn paint_link_arrow(p: &Painter, c: Pos2, fill: Color32) {
    let pts = vec![
        c + vec2(-3.5, -1.2),
        c + vec2(0., -1.2),
        c + vec2(0., -3.),
        c + vec2(3.5, 0.),
        c + vec2(0., 3.),
        c + vec2(0., 1.2),
        c + vec2(-3.5, 1.2),
    ];
    p.add(egui::Shape::closed_line(
        pts.clone(),
        Stroke::new(1.6_f32, Color32::from_gray(30)),
    ));
    // Two convex halves fill the arrow (shaft and head).
    p.add(egui::Shape::convex_polygon(
        pts[0..2].iter().chain(&pts[5..7]).copied().collect(),
        fill,
        Stroke::NONE,
    ));
    p.add(egui::Shape::convex_polygon(
        pts[2..5].to_vec(),
        fill,
        Stroke::NONE,
    ));
}

/// The Haul column's mouse mark (CHL-181..183): a mouse with `button` lit
/// (0 left, 1 middle, 2 right; `None` = all outlined, the "unassigned"
/// look) and the drag direction beside it.
pub(crate) fn paint_haul(
    p: &Painter,
    r: Rect,
    button: Option<usize>,
    vertical: Option<bool>,
    color: Color32,
) {
    let s = Stroke::new(1_f32, color);
    let mouse = Rect::from_min_size(r.left_center() + vec2(2., -6.), vec2(8., 12.));
    p.rect_stroke(mouse, 3., s, StrokeKind::Middle);
    let top = mouse.top() + 4.5;
    p.hline(mouse.x_range(), top, s);
    let w = mouse.width() / 3.;
    for b in 0..3 {
        let cell = Rect::from_min_max(
            pos2(mouse.left() + w * b as f32, mouse.top()),
            pos2(mouse.left() + w * (b + 1) as f32, top),
        );
        if button == Some(b) {
            p.rect_filled(cell.shrink(0.5), 1., theme::orange());
        } else if b > 0 {
            p.vline(cell.left(), cell.y_range(), s);
        }
    }
    let a = pos2(mouse.right() + 8., r.center().y);
    match vertical {
        Some(false) => {
            p.arrow(a, vec2(5., 0.), s);
            p.arrow(a, vec2(-5., 0.), s);
        }
        Some(true) => {
            p.arrow(a, vec2(0., 5.), s);
            p.arrow(a, vec2(0., -5.), s);
        }
        None => {
            for d in [vec2(4., 0.), vec2(-4., 0.), vec2(0., 4.), vec2(0., -4.)] {
                p.arrow(a, d, s);
            }
        }
    }
}
