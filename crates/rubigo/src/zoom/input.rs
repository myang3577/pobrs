//! The positions of input events, from the pixels of the window to the zoomed pixels of the app.

use gpui::{FileDropEvent, Pixels, PlatformInput, Point, ScrollDelta};

/// Changes the positions and the lengths of `event` to the pixels of an app with `zoom`.
pub(super) fn to_app(event: &mut PlatformInput, zoom: f32) {
    let scale = |position: &mut Point<Pixels>| *position = position.map(|length| length / zoom);
    match event {
        PlatformInput::MouseDown(event) => scale(&mut event.position),
        PlatformInput::MouseUp(event) => scale(&mut event.position),
        PlatformInput::MousePressure(event) => scale(&mut event.position),
        PlatformInput::MouseMove(event) => scale(&mut event.position),
        PlatformInput::MouseExited(event) => scale(&mut event.position),
        PlatformInput::Pinch(event) => scale(&mut event.position),
        PlatformInput::Scroll(event) => {
            scale(&mut event.position);
            if let ScrollDelta::Pixels(delta) = &mut event.delta {
                scale(delta);
            }
        }
        PlatformInput::Touch(event) => {
            scale(&mut event.position);
            if let Some(position) = &mut event.predicted_position {
                scale(position);
            }
        }
        PlatformInput::FileDrop(
            FileDropEvent::Entered { position, .. }
            | FileDropEvent::Pending { position }
            | FileDropEvent::Submit { position },
        ) => scale(position),
        // GPUI makes the long presses and the touch drags itself, from touches in app pixels.
        PlatformInput::FileDrop(FileDropEvent::Exited | FileDropEvent::Ended)
        | PlatformInput::KeyDown(_)
        | PlatformInput::KeyUp(_)
        | PlatformInput::ModifiersChanged(_)
        | PlatformInput::LongPress(_)
        | PlatformInput::TouchDrag(_)
        | PlatformInput::BackGesture(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        FileDropEvent, MouseDownEvent, PlatformInput, Point, ScrollDelta, ScrollEvent, point, px,
    };

    use super::to_app;

    const WINDOW: Point<gpui::Pixels> = point(px(150.), px(300.));
    const APP: Point<gpui::Pixels> = point(px(100.), px(200.));

    #[test]
    fn a_click_lands_on_what_the_pointer_shows() {
        let mut event = PlatformInput::MouseDown(MouseDownEvent {
            position: WINDOW,
            ..MouseDownEvent::default()
        });
        to_app(&mut event, 1.5);
        assert!(matches!(event, PlatformInput::MouseDown(event) if event.position == APP));
    }

    #[test]
    fn a_scroll_in_pixels_follows_the_fingers_and_a_line_stays_a_line() {
        let scroll = |delta| {
            let mut event = PlatformInput::Scroll(ScrollEvent {
                position: WINDOW,
                delta,
                ..ScrollEvent::default()
            });
            to_app(&mut event, 1.5);
            let PlatformInput::Scroll(event) = event else {
                unreachable!("the event stays a scroll");
            };
            assert_eq!(event.position, APP);
            event.delta
        };
        let pixels = scroll(ScrollDelta::Pixels(WINDOW));
        assert!(matches!(pixels, ScrollDelta::Pixels(delta) if delta == APP));
        let lines = scroll(ScrollDelta::Lines(point(0., 3.)));
        assert!(matches!(lines, ScrollDelta::Lines(delta) if delta == point(0., 3.)));
    }

    #[test]
    fn a_dropped_file_lands_under_the_pointer() {
        let mut event = PlatformInput::FileDrop(FileDropEvent::Submit { position: WINDOW });
        to_app(&mut event, 1.5);
        let PlatformInput::FileDrop(FileDropEvent::Submit { position }) = event else {
            unreachable!("the event stays a drop");
        };
        assert_eq!(position, APP);
    }
}
