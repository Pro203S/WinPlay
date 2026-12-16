use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(300);

pub(super) fn fade_in(element: Div, key: impl Into<ElementId>) -> impl IntoElement {
    element.with_animation(key, Animation::new(DURATION).with_easing(ease_in_out), |view, progress| view.opacity(progress))
}

struct Transition {
    start: f32,
    target: f32,
    since: Instant,
}

impl Transition {
    fn new(value: f32) -> Self {
        Self { start: value, target: value, since: Instant::now() }
    }

    fn value(&self, now: Instant) -> f32 {
        let elapsed = now.duration_since(self.since);
        if elapsed >= DURATION {
            return self.target;
        }
        self.start + (self.target - self.start) * ease_in_out(elapsed.div_duration_f32(DURATION))
    }

    fn set(&mut self, target: f32, now: Instant) {
        if target != self.target {
            self.start = self.value(now);
            self.target = target;
            self.since = now;
        }
    }

    fn draw(&self, window: &mut Window) -> f32 {
        let now = Instant::now();
        if self.start != self.target && now.duration_since(self.since) < DURATION {
            window.request_animation_frame();
        }
        self.value(now)
    }
}

pub(super) fn switch_progress(key: &'static str, enabled: bool, window: &mut Window, cx: &mut App) -> f32 {
    let target = if enabled { 1. } else { 0. };
    let state = window.use_keyed_state(key, cx, |_, _| Transition::new(target));
    state.update(cx, |transition, _| {
        transition.set(target, Instant::now());
        transition.draw(window)
    })
}

// Keep a closing popup visible until its opacity reaches zero.
pub(super) fn reveal<T: Copy + PartialEq + 'static>(key: &'static str, visible: Option<T>, window: &mut Window, cx: &mut App) -> Option<(T, f32)> {
    let state = window.use_keyed_state(key, cx, |_, _| (None, Transition::new(0.)));
    state.update(cx, |(last, opacity), _| {
        if visible.is_some() && *last != visible {
            *opacity = Transition::new(0.);
        }
        opacity.set(if visible.is_some() { 1. } else { 0. }, Instant::now());
        let value = opacity.draw(window);
        if visible.is_some() || value == 0. {
            *last = visible;
        }
        last.map(|item| (item, value))
    })
}

#[derive(IntoElement)]
pub(super) struct Feedback {
    element: Stateful<Div>,
    idle: f32,
    hover: f32,
    pressed: f32,
    background: bool,
}

impl Feedback {
    pub(super) fn opacity(element: Stateful<Div>, hover: f32) -> Self {
        Self { element, idle: 1., hover, pressed: hover, background: false }
    }

    pub(super) fn gray(element: Stateful<Div>, idle: u8, hover: u8, pressed: u8) -> Self {
        Self { element, idle: idle as f32 / 255., hover: hover as f32 / 255., pressed: pressed as f32 / 255., background: true }
    }
}

impl Styled for Feedback {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl InteractiveElement for Feedback {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.element.interactivity()
    }
}

impl StatefulInteractiveElement for Feedback {}

impl RenderOnce for Feedback {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { element, idle, hover, pressed, background } = self;
        let id = Element::id(&element).expect("Feedback requires an element ID");
        let state = window.with_id("feedback", |window| window.use_keyed_state(id, cx, |_, _| Transition::new(idle)));
        let value = state.read(cx).draw(window);
        let set = move |target, cx: &mut App| state.update(cx, |state, cx| {
            state.set(target, Instant::now());
            cx.notify();
        });
        let enter = set.clone();
        let press = set.clone();
        let element = element.cursor_pointer()
            .on_hover(move |inside, _, cx| enter(if *inside { hover } else { idle }, cx))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| press(pressed, cx))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| set(hover, cx));
        if background {
            element.bg(Rgba { r: value, g: value, b: value, a: 1. })
        } else {
            element.opacity(value)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, Instant, Transition};

    #[test]
    fn easing_reverses_without_jumping_and_finishes_in_300ms() {
        let mut transition = Transition::new(0.);
        let start = Instant::now();
        transition.set(1., start);
        assert!((transition.value(start + Duration::from_millis(75)) - 0.125).abs() < f32::EPSILON);
        assert!((transition.value(start + Duration::from_millis(225)) - 0.875).abs() < f32::EPSILON);
        assert_eq!(transition.value(start + Duration::from_millis(300)), 1.);
        let reverse = start + Duration::from_millis(150);
        transition.set(0., reverse);
        assert_eq!(transition.value(reverse), 0.5);
        assert_eq!(transition.value(reverse + Duration::from_millis(300)), 0.);
    }
}
