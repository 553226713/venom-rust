use eframe::egui::{Event, PointerButton, Pos2, Response};

// A move after button-up may arrive in the same frame as the release.
pub(crate) fn drag_position(response: &Response) -> Option<Pos2> {
    if response.drag_stopped_by(PointerButton::Primary)
        && let Some(pos) = response.ctx.input(|i| {
            i.events.iter().rev().find_map(|event| match event {
                Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed: false,
                    pos,
                    ..
                } => Some(*pos),
                _ => None,
            })
        })
    {
        return Some(pos);
    }
    response.interact_pointer_pos()
}

#[test]
fn release_wins_over_later_motion() {
    use eframe::egui::{self, pos2};
    let ctx = egui::Context::default();
    let button = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Default::default(),
    };
    let start = pos2(55., 55.);
    let end = pos2(130., 130.);
    let mut final_position = None;
    for events in [
        vec![],
        vec![Event::PointerMoved(start), button(start, true)],
        vec![Event::PointerMoved(end)],
        vec![button(end, false), Event::PointerMoved(pos2(240., 240.))],
    ] {
        let mut out = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let (_, r) =
                    ui.allocate_exact_size(egui::vec2(300., 300.), egui::Sense::click_and_drag());
                if r.drag_stopped() {
                    final_position = drag_position(&r);
                }
            },
        );
        out.textures_delta.clear();
    }
    assert_eq!(final_position, Some(end));
}
