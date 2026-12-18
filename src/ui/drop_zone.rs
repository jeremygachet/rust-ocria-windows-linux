//! The drop zone: a dashed rounded rectangle that accepts dropped PDFs and opens the file picker.

use std::f32::consts::FRAC_PI_2;

use egui::{Label, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder, vec2};

use crate::i18n::{Lang, Msg, t, up_to_files};

const HEIGHT: f32 = 120.0;
const CORNER_RADIUS: f32 = 12.0;
/// Straight pieces per quarter circle when approximating the rounded corners.
const CORNER_SEGMENTS: usize = 6;
const DASH_LENGTH: f32 = 8.0;
const GAP_LENGTH: f32 = 5.0;
/// How much of the selection colour fills the zone while files hover over it.
const HOVER_FILL_STRENGTH: f32 = 0.4;

/// What the user did with the zone during this frame.
pub struct DropZone {
    /// Where the zone was drawn (the tour highlights it).
    pub rect: Rect,
    /// The zone was clicked.
    pub clicked: bool,
}

/// Draws the zone. `hovering` highlights it while files are dragged over the window;
/// a zone that is not `interactive` ignores clicks (the demo tour is open).
pub fn show(
    ui: &mut Ui,
    lang: Lang,
    max_files: usize,
    hovering: bool,
    interactive: bool,
) -> DropZone {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.scope_id().with("drop-zone"), sense);

    let active = hovering || (interactive && response.hovered());
    let accent = if active {
        ui.visuals().selection.stroke.color
    } else {
        ui.visuals().widgets.noninteractive.fg_stroke.color
    };
    if active {
        ui.painter().rect_filled(
            rect,
            CORNER_RADIUS,
            ui.visuals()
                .selection
                .bg_fill
                .gamma_multiply(HOVER_FILL_STRENGTH),
        );
    }
    let outline = rounded_rect_path(rect, CORNER_RADIUS);
    ui.painter().extend(Shape::dashed_line(
        &outline,
        Stroke::new(1.5, accent),
        DASH_LENGTH,
        GAP_LENGTH,
    ));

    let mut content = ui.new_child(UiBuilder::new().max_rect(rect.shrink(8.0)));
    content.vertical_centered(|ui| {
        ui.add_space(14.0);
        // Like the texts below: a selectable label would take the click and the hover.
        ui.add(Label::new(RichText::new("⬆").size(26.0).color(accent)).selectable(false));
        ui.add(Label::new(RichText::new(t(lang, Msg::DropTitle)).size(16.0)).selectable(false));
        ui.add(
            Label::new(RichText::new(up_to_files(lang, max_files)).weak().small())
                .selectable(false),
        );
    });

    DropZone {
        rect,
        clicked: response.clicked(),
    }
}

/// The outline of `rect` with corners of the given `radius`, as a closed polyline.
fn rounded_rect_path(rect: Rect, radius: f32) -> Vec<Pos2> {
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    // Corner centres, clockwise on screen from the top left, with the angle where each arc starts.
    let corners = [
        (Pos2::new(rect.min.x + radius, rect.min.y + radius), 2.0),
        (Pos2::new(rect.max.x - radius, rect.min.y + radius), 3.0),
        (Pos2::new(rect.max.x - radius, rect.max.y - radius), 0.0),
        (Pos2::new(rect.min.x + radius, rect.max.y - radius), 1.0),
    ];
    let mut path = Vec::with_capacity(4 * (CORNER_SEGMENTS + 1) + 1);
    for (center, quarter) in corners {
        for step in 0..=CORNER_SEGMENTS {
            let angle = (quarter + step as f32 / CORNER_SEGMENTS as f32) * FRAC_PI_2;
            path.push(center + radius * vec2(angle.cos(), angle.sin()));
        }
    }
    path.push(path[0]);
    path
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use egui::Color32;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;

    /// Draws the zone for a few frames, with the pointer on the arrow when `pointer_on_arrow`,
    /// and tells whether the hover fill was painted in the last frame.
    fn hover_fill_painted(hovering: bool, pointer_on_arrow: bool) -> bool {
        let fill = Cell::new(Color32::TRANSPARENT);
        let mut harness = Harness::builder()
            .with_size(vec2(400.0, 200.0))
            .build_ui(|ui| {
                fill.set(
                    ui.visuals()
                        .selection
                        .bg_fill
                        .gamma_multiply(HOVER_FILL_STRENGTH),
                );
                show(ui, Lang::En, 10, hovering, true);
            });
        harness.run();
        if pointer_on_arrow {
            harness.get_by_label("⬆").hover();
        }
        harness.run_steps(3);
        harness
            .output()
            .shapes
            .iter()
            .any(|clipped| matches!(&clipped.shape, Shape::Rect(rect) if rect.fill == fill.get()))
    }

    #[test]
    fn files_hovering_over_the_window_highlight_the_zone() {
        assert!(hover_fill_painted(true, false));
    }

    #[test]
    fn the_zone_is_plain_when_nothing_hovers_it() {
        assert!(!hover_fill_painted(false, false));
    }

    #[test]
    fn the_pointer_on_the_arrow_highlights_the_zone_like_anywhere_else() {
        assert!(hover_fill_painted(false, true));
    }

    #[test]
    fn outline_is_closed_and_stays_inside_the_rect() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), vec2(200.0, 100.0));
        let path = rounded_rect_path(rect, 12.0);
        assert_eq!(path.first(), path.last());
        let tolerance = rect.expand(0.01);
        assert!(path.iter().all(|p| tolerance.contains(*p)), "{path:?}");
    }

    #[test]
    fn outline_touches_the_four_sides() {
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), vec2(200.0, 100.0));
        let path = rounded_rect_path(rect, 12.0);
        let min_x = path.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        let max_x = path.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        let min_y = path.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let max_y = path.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((min_x - 0.0).abs() < 0.01 && (max_x - 200.0).abs() < 0.01);
        assert!((min_y - 0.0).abs() < 0.01 && (max_y - 100.0).abs() < 0.01);
    }

    #[test]
    fn oversized_radius_is_limited_to_half_the_smaller_side() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(40.0, 20.0));
        let path = rounded_rect_path(rect, 100.0);
        assert!(path.iter().all(|p| rect.expand(0.01).contains(*p)));
    }
}
