mod callback;
mod pipeline;

use eframe::egui;
use venom::model::StageOutput;

use super::FORMAT_ID;
use callback::OutputFinishCallback;

#[derive(Clone, Copy)]
enum FinishMode {
    BlackLift,
    EdgeBlend,
}

pub(crate) fn draw_output_finish(painter: &egui::Painter, view: egui::Rect, output: &StageOutput) {
    if !(output.edge_blend.is_active() || output.black_level.is_active()) {
        return;
    }
    let visible = view.intersect(painter.clip_rect());
    if !visible.is_positive() {
        return;
    }
    let Some(format) = painter
        .ctx()
        .data(|data| data.get_temp(egui::Id::unique(FORMAT_ID)))
    else {
        return;
    };
    let mapping = [
        (visible.left() - view.left()) / view.width(),
        (visible.top() - view.top()) / view.height(),
        visible.width() / view.width(),
        visible.height() / view.height(),
    ];
    let mut callbacks = Vec::with_capacity(2);
    if output.black_level.is_active() {
        callbacks.push((FinishMode::BlackLift, output.black_level.channels()));
    }
    if output.edge_blend.is_active()
        && !output
            .projector
            .as_ref()
            .is_some_and(|p| p.enabled && p.auto_blend && output.test_pattern.is_none())
    {
        callbacks.push((FinishMode::EdgeBlend, [0.0; 3]));
    }
    for (mode, black) in callbacks {
        painter.add(eframe::egui_wgpu::Callback::new_paint_callback(
            visible,
            OutputFinishCallback::new(
                mode,
                output.edge_blend.widths(),
                output.edge_blend.gammas(),
                black,
                output.black_level.feather,
                output.black_level.overlap_reduction,
                mapping,
                format,
            ),
        ));
    }
}
