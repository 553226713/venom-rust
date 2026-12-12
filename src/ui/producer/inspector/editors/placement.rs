use eframe::egui::Ui;
use venom::{
    localization::tr,
    model::{PlacementFit, VisualPlacement},
};

use crate::inspector::field;

pub fn fields(ui: &mut Ui, placement: &mut VisualPlacement, editable: bool) -> bool {
    let mut changed = false;
    ui.add_enabled_ui(editable, |ui| {
        let (x, y) = field::pair_i32(ui, "X", &mut placement.x, "Y", &mut placement.y);
        changed |= x.changed() || y.changed();
        let (w, h) = field::pair_nonzero(
            ui,
            tr("W"),
            &mut placement.width,
            tr("H"),
            &mut placement.height,
        );
        changed |= w.changed() || h.changed();
        changed |= field::segmented(
            ui,
            &mut placement.fit,
            &[
                (PlacementFit::Contain, tr("Contain")),
                (PlacementFit::Cover, tr("Cover")),
                (PlacementFit::Stretch, tr("Stretch")),
            ],
        );
        ui.horizontal(|ui| {
            let label = ui.label(tr("Opacity"));
            changed |= ui
                .add(
                    eframe::egui::DragValue::new(&mut placement.opacity)
                        .range(0..=100)
                        .suffix("%"),
                )
                .labelled_by(label.id)
                .changed();
        });
    });
    changed
}
