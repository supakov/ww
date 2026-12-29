//! Budgets in logical points. Measure the parent after its margins and scroll bars.

use crate::style;
use eframe::egui;

/// The minimum side for a control intended for touch.
pub const TOUCH: f32 = 44.0;

/// Let shared views follow the window's policy without a new document or plugin field.
pub fn enabled(ui: &egui::Ui) -> bool {
    ui.data(|d| {
        d.get_temp::<bool>(egui::Id::new("ww-responsive"))
            .unwrap_or_default()
    })
}

/// Set this once per frame in a custom host. Window does this for App::RESPONSIVE.
pub fn enable(ui: &egui::Ui, enabled: bool) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new("ww-responsive"), enabled));
}

/// A label in a grid whose narrow presentation uses one column.
pub fn grid_label(ui: &mut egui::Ui, label: &str, stacked: bool) {
    ui.label(label);
    if stacked {
        ui.end_row();
    }
}

/// A square navigation button. Leave room for the current font above the touch floor.
pub fn target(ui: &egui::Ui) -> f32 {
    style::at_least(ui, 20.0).max(TOUCH)
}

/// A list and its detail, with the divider included in the budget. The caller owns the
/// previous state and saved desktop width. Never store an automatic clamp as a user resize.
pub fn split(
    available: f32,
    list: f32,
    detail: f32,
    divider: f32,
    preferred: f32,
    was_split: bool,
) -> Option<f32> {
    let max = available - detail - divider;
    if max < list + if was_split { 0.0 } else { 16.0 } {
        return None;
    }
    Some(preferred.clamp(list, max))
}

/// Give an editor all space after its neighbours, optionally stopping at a measured
/// short value. If its minimum useful size will not fit, put it on a row of its own.
pub fn field(available: f32, neighbours: f32, minimum: f32, limit: Option<f32>) -> (bool, f32) {
    let left = available - neighbours;
    let stack = left < minimum;
    let room = if stack { available } else { left };
    (stack, limit.unwrap_or(room).min(room).max(0.0))
}

/// A labelled, keyboard accessible row. The label wraps instead of widening the surface.
pub fn action(ui: &mut egui::Ui, text: &str, selected: bool, enabled: bool) -> egui::Response {
    let width = ui.available_width().max(0.0);
    ui.add_enabled(
        enabled,
        egui::Button::new(text)
            .selected(selected)
            .min_size(egui::vec2(width, TOUCH))
            .wrap(),
    )
}

/// Dialog content stays within the current viewport, including after rotation.
/// Keep a scroll route to the actions even when the whole footer cannot fit.
pub fn dialog<R>(
    ctx: &egui::Context,
    id: egui::Id,
    preferred_width: f32,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::ModalResponse<R> {
    let viewport = ctx.content_rect().size();
    egui::Modal::new(id).show(ctx, |ui| {
        let width = preferred_width.min((viewport.x - 36.0).max(1.0));
        ui.set_width(width);
        ui.spacing_mut().interact_size = egui::vec2(TOUCH, TOUCH);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height((viewport.y - 36.0).max(1.0))
            .min_scrolled_height(1.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let result = body(ui);
                if let Some(focused) = ui.memory(|m| m.focused())
                    && let Some(widget) = ui.ctx().read_response(focused)
                    && widget.gained_focus()
                    && widget.layer_id == ui.layer_id()
                {
                    widget.scroll_to_me(None);
                }
                result
            })
            .inner
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_restores_the_preference_only_after_reopening() {
        let width = |w, open| split(w, 280., 480., 2., 380., open);
        assert_eq!(width(761., true), None);
        assert_eq!(width(762., true), Some(280.));
        assert_eq!(width(777., false), None);
        assert_eq!(width(778., false), Some(296.));
        assert_eq!(width(1440., true), Some(380.));
    }

    #[test]
    fn fields_stack_before_long_labels_eat_the_value_cell() {
        assert_eq!(field(1100., 100., 160., None), (false, 1000.));
        assert_eq!(field(320., 240., 160., None), (true, 320.));
        assert_eq!(field(900., 100., 60., Some(80.)), (false, 80.));
        assert_eq!(field(45., 100., 60., Some(80.)), (true, 45.));
    }
}
