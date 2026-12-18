//! The demo tour overlay: a dimmed layer with a hole around the widget the current step points
//! at, and a callout next to it with the step text and the Back / Next / Skip buttons.

use egui::{
    Align, Align2, Area, AreaState, Button, Color32, Context, CornerRadius, Frame, Id, Layout,
    Order, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use super::{Highlights, UiAction, UiModel};
use crate::i18n::{Lang, Msg, t, tour_counter};
use crate::tour::{Tour, TourEvent, TourStep};

/// How opaque the dimmed layer is: 60 %.
const DIM_COLOR: Color32 = Color32::from_black_alpha(153);
/// Free space kept between the highlighted widget and the edge of the hole.
const HOLE_PADDING: f32 = 4.0;
const HOLE_RADIUS: u8 = 6;
const HOLE_STROKE_WIDTH: f32 = 2.0;
const CALLOUT_WIDTH: f32 = 280.0;
/// What the callout is assumed to measure until it has been drawn once.
const CALLOUT_ESTIMATE: Vec2 = vec2(CALLOUT_WIDTH + 20.0, 130.0);
/// Distance kept between the callout and the screen edges.
const SCREEN_MARGIN: f32 = 12.0;
/// Distance between the hole and the callout.
const CALLOUT_GAP: f32 = 12.0;
const BUTTON_ROW_SPACING: f32 = 8.0;

/// Draws the overlay of the running tour and reports the button the user pressed.
///
/// Does nothing (and returns `None`) when no tour is running. The dimmed layer also takes the
/// pointer input, so the widgets below cannot be used while the tour is open.
pub fn show_tour(ctx: &Context, model: &UiModel) -> Option<UiAction> {
    let (tour, _) = model.tour.as_ref()?;
    let lang = model.settings.language;
    let screen = ctx.content_rect();
    let target = target_rect(tour.step(), &model.highlights);
    let hole = target.map(|rect| rect.expand(HOLE_PADDING).intersect(screen));

    let dim = Area::new(Id::unique("tour-dim"))
        .order(Order::Foreground)
        .movable(false)
        .fixed_pos(screen.min);
    let dim_layer = dim.layer();
    dim.show(ctx, |ui| {
        // Taking the whole screen makes this layer the one that receives every pointer event.
        ui.allocate_rect(screen, Sense::click_and_drag());
        let painter = ui.painter();
        for rect in dim_rects(screen, hole) {
            painter.rect_filled(rect, 0.0, DIM_COLOR);
        }
        if let Some(hole) = hole.filter(Rect::is_positive) {
            let stroke = Stroke::new(HOLE_STROKE_WIDTH, Color32::WHITE);
            painter.rect_stroke(
                hole,
                CornerRadius::same(HOLE_RADIUS),
                stroke,
                StrokeKind::Outside,
            );
        }
    });

    let callout_id = Id::unique("tour-callout");
    let size = AreaState::load(ctx, callout_id)
        .and_then(|state| state.size)
        .unwrap_or(CALLOUT_ESTIMATE);
    let placement = place_callout(screen, target, size);
    let width = CALLOUT_WIDTH.min(screen.width() - 2.0 * SCREEN_MARGIN);
    let callout = Area::new(callout_id)
        .order(Order::Foreground)
        .movable(false)
        .fixed_pos(placement.pos)
        .pivot(placement.pivot);
    let callout_layer = callout.layer();
    let event = callout
        .show(ctx, |ui| {
            Frame::popup(ui.style())
                .show(ui, |ui| {
                    ui.set_width(width);
                    show_callout(ui, lang, tour)
                })
                .inner
        })
        .inner;
    // Clicking the dimmed layer would otherwise bring it above the callout and its buttons.
    ctx.set_sublayer(dim_layer, callout_layer);
    event.map(UiAction::Tour)
}

/// The step text, the counter and the buttons of the callout.
fn show_callout(ui: &mut Ui, lang: Lang, tour: &Tour) -> Option<TourEvent> {
    let mut event = None;
    let (position, total) = tour.position();
    ui.label(t(lang, step_text(tour.step())));
    ui.add_space(BUTTON_ROW_SPACING);
    ui.horizontal(|ui| {
        if ui.button(t(lang, Msg::TourSkip)).clicked() {
            event = Some(TourEvent::Skip);
        }
        ui.label(RichText::new(tour_counter(lang, position, total)).weak());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let next = if position == total {
                Msg::TourFinish
            } else {
                Msg::TourNext
            };
            if ui.button(t(lang, next)).clicked() {
                event = Some(TourEvent::Next);
            }
            let back = Button::new(t(lang, Msg::TourBack));
            if ui.add_enabled(position > 1, back).clicked() {
                event = Some(TourEvent::Back);
            }
        });
    });
    event
}

/// The sentence that explains a step.
fn step_text(step: TourStep) -> Msg {
    match step {
        TourStep::DropZone => Msg::TourDropZone,
        TourStep::Format => Msg::TourFormat,
        TourStep::Destination => Msg::TourDestination,
        TourStep::Menu => Msg::TourMenu,
    }
}

/// Where the widget a step points at was drawn, if it was.
fn target_rect(step: TourStep, highlights: &Highlights) -> Option<Rect> {
    match step {
        TourStep::DropZone => highlights.drop_zone,
        TourStep::Format => highlights.format,
        TourStep::Destination => highlights.destination,
        TourStep::Menu => highlights.menu,
    }
}

/// The four rectangles that dim `screen` around `hole`; the whole screen when there is no hole.
fn dim_rects(screen: Rect, hole: Option<Rect>) -> Vec<Rect> {
    let Some(hole) = hole
        .map(|hole| hole.intersect(screen))
        .filter(Rect::is_positive)
    else {
        return vec![screen];
    };
    [
        Rect::from_min_max(screen.min, pos2(screen.right(), hole.top())),
        Rect::from_min_max(pos2(screen.left(), hole.bottom()), screen.max),
        Rect::from_min_max(
            pos2(screen.left(), hole.top()),
            pos2(hole.left(), hole.bottom()),
        ),
        Rect::from_min_max(
            pos2(hole.right(), hole.top()),
            pos2(screen.right(), hole.bottom()),
        ),
    ]
    .into_iter()
    .filter(Rect::is_positive)
    .collect()
}

/// Where the callout goes and which of its corners sits on that position.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    pos: Pos2,
    pivot: Align2,
}

/// Places a callout of `size` next to `target`: below it when it fits, else above, else in the
/// middle of the screen. Always kept inside `screen` horizontally.
fn place_callout(screen: Rect, target: Option<Rect>, size: Vec2) -> Placement {
    let centred = Placement {
        pos: screen.center(),
        pivot: Align2::CENTER_CENTER,
    };
    let Some(target) = target else {
        return centred;
    };
    let min_x = screen.left() + SCREEN_MARGIN;
    let max_x = (screen.right() - SCREEN_MARGIN - size.x).max(min_x);
    let x = target.left().min(max_x).max(min_x);

    let below = target.bottom() + CALLOUT_GAP;
    if below + size.y <= screen.bottom() - SCREEN_MARGIN {
        return Placement {
            pos: pos2(x, below),
            pivot: Align2::LEFT_TOP,
        };
    }
    let above = target.top() - CALLOUT_GAP;
    if above - size.y >= screen.top() + SCREEN_MARGIN {
        return Placement {
            pos: pos2(x, above),
            pivot: Align2::LEFT_BOTTOM,
        };
    }
    centred
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(560.0, 640.0))
    }

    fn area(rect: Rect) -> f32 {
        rect.width() * rect.height()
    }

    #[test]
    fn the_dim_layer_covers_everything_but_the_hole() {
        let hole = Rect::from_min_max(pos2(100.0, 200.0), pos2(300.0, 260.0));
        let rects = dim_rects(screen(), Some(hole));
        assert_eq!(rects.len(), 4);
        let dimmed: f32 = rects.iter().copied().map(area).sum();
        assert_eq!(dimmed, area(screen()) - area(hole));
        for rect in &rects {
            assert!(
                !rect.intersects(hole.shrink(0.5)),
                "{rect:?} covers the hole"
            );
            assert!(screen().contains_rect(*rect), "{rect:?} leaves the screen");
        }
    }

    #[test]
    fn a_hole_against_the_screen_edge_leaves_no_negative_rectangle() {
        let hole = Rect::from_min_max(pos2(400.0, 0.0), pos2(560.0, 40.0));
        for rect in dim_rects(screen(), Some(hole)) {
            assert!(rect.width() >= 0.0 && rect.height() >= 0.0, "{rect:?}");
        }
    }

    #[test]
    fn without_a_hole_the_whole_screen_is_dimmed() {
        assert_eq!(dim_rects(screen(), None), vec![screen()]);
    }

    #[test]
    fn the_callout_goes_below_the_target_when_it_fits() {
        let target = Rect::from_min_max(pos2(20.0, 100.0), pos2(200.0, 140.0));
        let placed = place_callout(screen(), Some(target), vec2(280.0, 120.0));
        assert_eq!(placed.pivot, Align2::LEFT_TOP);
        assert_eq!(placed.pos.x, 20.0);
        assert!(placed.pos.y > target.bottom());
    }

    #[test]
    fn the_callout_goes_above_the_target_when_below_does_not_fit() {
        let target = Rect::from_min_max(pos2(20.0, 560.0), pos2(200.0, 600.0));
        let placed = place_callout(screen(), Some(target), vec2(280.0, 120.0));
        assert_eq!(placed.pivot, Align2::LEFT_BOTTOM);
        assert!(placed.pos.y < target.top());
    }

    #[test]
    fn the_callout_stays_inside_the_screen_horizontally() {
        let size = vec2(280.0, 120.0);
        let at_right = Rect::from_min_max(pos2(500.0, 10.0), pos2(540.0, 40.0));
        let placed = place_callout(screen(), Some(at_right), size);
        assert!(placed.pos.x + size.x <= screen().right());
        let at_left = Rect::from_min_max(pos2(-30.0, 10.0), pos2(10.0, 40.0));
        let placed = place_callout(screen(), Some(at_left), size);
        assert!(placed.pos.x >= screen().left());
    }

    #[test]
    fn the_callout_is_centred_without_a_target() {
        let placed = place_callout(screen(), None, vec2(280.0, 120.0));
        assert_eq!(placed.pivot, Align2::CENTER_CENTER);
        assert_eq!(placed.pos, screen().center());
    }

    #[test]
    fn the_callout_is_centred_when_it_fits_neither_above_nor_below() {
        let target = Rect::from_min_max(pos2(20.0, 20.0), pos2(540.0, 620.0));
        let placed = place_callout(screen(), Some(target), vec2(280.0, 120.0));
        assert_eq!(placed.pivot, Align2::CENTER_CENTER);
    }
}
