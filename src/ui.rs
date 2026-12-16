mod motion;
pub(crate) mod titlebar;

use crate::{Form, WinPlay, control::Mode, receiver::{Phase, Picture}, settings::{Mapping, SIZES}};
use gpui::{prelude::*, *};
use motion::{Feedback, fade_in, reveal};
use std::borrow::Cow;
use std::time::Duration;

const SCALE: f32 = 1.25;
const SPIN_PERIOD: Duration = Duration::from_millis(1800);

pub(crate) fn scaled(value: f32) -> Pixels {
    px(value * SCALE)
}

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "spinner" => include_bytes!("../assets/fontawesome/spinner.svg"),
            "screens" => include_bytes!("../assets/fontawesome/screens.svg"),
            "settings" => include_bytes!("../assets/fontawesome/settings.svg"),
            "lock" => include_bytes!("../assets/fontawesome/lock.svg"),
            "down" => include_bytes!("../assets/fontawesome/down.svg"),
            "stop" => include_bytes!("../assets/fontawesome/stop.svg"),
            "back" => include_bytes!("../assets/fontawesome/back.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

fn icon(name: &'static str, width: f32, height: f32) -> Svg {
    svg().path(name).w(scaled(width)).h(scaled(height)).flex_none().text_color(white())
}

fn column(gap: f32) -> Div {
    div().flex().flex_col().items_center().justify_center().gap(scaled(gap))
}

fn button(label: &'static str) -> Feedback {
    let base = div().id(label).flex().items_center().justify_center().h(scaled(21.)).px(scaled(6.)).rounded(scaled(5.)).child(label);
    Feedback::gray(base, 0x47, 0x60, 0x36)
}

fn label(value: &'static str) -> Div {
    div().text_size(scaled(10.)).line_height(scaled(12.)).h(scaled(12.)).child(value)
}

fn instructions() -> Div {
    column(8.).w(scaled(368.)).px(scaled(10.)).py(scaled(12.)).rounded(scaled(8.)).bg(rgba(0x181818f5)).text_center()
}

impl WinPlay {
    fn lobby(&self, cx: &mut Context<Self>) -> Div {
        let text = column(0.).child("Open Screen Mirroring then,").child(format!("select “{}”", self.settings.name));
        let settings = Feedback::opacity(div().id("settings").size(scaled(20.)).child(icon("settings", 20., 20.)), 0.7).on_click(cx.listener(|app, _, window, cx| app.edit(window, cx)));
        column(10.).child(icon("screens", 28., 28.)).child(text).child(settings)
    }

    fn password(&self, code: &str, cx: &mut Context<Self>) -> Div {
        let lock = icon("lock", 24., 34.).with_transformation(Transformation::scale(size(-1., 1.)));
        let digits = div().flex().gap(scaled(10.)).font_weight(FontWeight::BOLD).children(code.chars().map(|digit| div().w(scaled(6.)).text_center().child(digit.to_string())));
        column(7.).child(lock).child("AirPlay code:").child(digits).child(button("Cancel").w(scaled(52.)).on_click(cx.listener(|app, _, window, cx| app.restart(window, cx))))
    }

    fn settings_view(&self, form: &Form, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let arrow = icon("down", 12., 7.).with_transformation(Transformation::scale(size(-1., 1.)));
        let expanded = form.expanded;
        let value = fade_in(div().child(form.size.clone()), SharedString::from(form.size.clone()));
        let selector = div().id("resolution").flex().items_center().justify_between().w_full().h(scaled(27.)).px(scaled(13.)).rounded(scaled(5.)).child(value).child(arrow);
        let selector = Feedback::gray(selector, 0x3c, 0x48, 0x36).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, window, cx| {
            if let Some(form) = &mut app.form {
                form.expanded = !expanded;
            }
            app.focus.focus(window);
            cx.notify();
        }));
        let row = || div().flex().flex_col().gap(scaled(3.)).w(scaled(188.));
        let mut body = column(12.).relative()
            .child(row().child(label("Resolution:")).child(selector))
            .child(row().child(label("Name:")).child(form.field.clone()))
            .child(button("OK").w(scaled(29.)).on_click(cx.listener(|app, _, window, cx| app.save(window, cx))));
        if !form.error.is_empty() {
            body = body.child(fade_in(div().absolute().top(scaled(140.)).w(scaled(346.)).text_center().text_color(rgb(0xff9595)).child(form.error), form.error));
        }
        if let Some(((), opacity)) = reveal("resolution-menu", expanded.then_some(()), window, cx) {
            let choices = SIZES.iter().enumerate().map(|(index, &resolution)| {
                let row = div().flex().items_center().h(scaled(26.)).px(scaled(13.)).w_full().child(resolution);
                if !expanded {
                    return row.into_any_element();
                }
                let row = row.when(index == 0, |row| row.rounded_t(scaled(5.))).when(index + 1 == SIZES.len(), |row| row.rounded_b(scaled(5.)));
                Feedback::gray(row.id(resolution), 0x30, 0x53, 0x3c).on_click(cx.listener(move |app, _, _, cx| {
                    if let Some(form) = &mut app.form {
                        form.size = resolution.into();
                        form.expanded = false;
                    }
                    cx.notify();
                })).into_any_element()
            });
            let shadow = |y, blur, spread| BoxShadow { color: hsla(0., 0., 0., 0.1), offset: point(px(0.), scaled(y)), blur_radius: scaled(blur), spread_radius: scaled(spread) };
            let menu = div().absolute().top(scaled(45.)).w_full().bg(rgb(0x303030)).rounded(scaled(5.)).overflow_hidden().shadow(vec![shadow(4., 6., -1.), shadow(2., 4., -2.)]).opacity(opacity).children(choices);
            let menu = menu.when(expanded, |menu| menu.occlude().on_mouse_down_out(cx.listener(|app, _, _, cx| {
                if let Some(form) = &mut app.form {
                    form.expanded = false;
                }
                cx.notify();
            })));
            body = body.child(menu);
        }
        body
    }

    fn help_view(&self, addresses: &str, cx: &mut Context<Self>) -> Div {
        let buttons = div().flex().gap(scaled(8.)).child(button("Restart").on_click(cx.listener(|app, _, window, cx| app.restart(window, cx)))).child(button("OK").on_click(cx.listener(|app, _, _, cx| {
            app.help = None;
            cx.notify();
        })));
        instructions().child("Connect both devices to the same network.").child(format!("In Control Center → Screen Mirroring, select “{}”.", self.settings.name))
            .child("Right-click the video for Bluetooth controls.").child("F11 toggles full screen. Esc releases input.")
            .child(format!("{addresses}   ·   AirPlay TCP {}", self.port)).child(buttons)
    }

    fn content(&self, window: &mut Window, cx: &mut Context<Self>) -> (&'static str, AnyElement) {
        if let Some(addresses) = &self.help {
            return ("help", self.help_view(addresses, cx).into_any_element());
        }
        if let Some(form) = &self.form {
            return ("preferences", self.settings_view(form, window, cx).into_any_element());
        }
        match &self.phase {
            Phase::Waiting => ("lobby", self.lobby(cx).into_any_element()),
            Phase::Pairing(code) => ("pairing", self.password(code, cx).into_any_element()),
            Phase::Live => ("live", self.mirroring(self.picture.as_ref().unwrap(), window, cx).into_any_element()),
            Phase::Starting | Phase::Connecting => {
                let spinner = icon("spinner", 40., 39.).text_color(rgb(0x929292));
                let loading = spinner.with_animation("loading", Animation::new(SPIN_PERIOD).repeat(), |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))));
                ("connecting", loading.into_any_element())
            }
            Phase::Paused => ("paused", column(10.).child("Mirroring paused").child(button("Stop").on_click(cx.listener(|app, _, window, cx| app.restart(window, cx)))).into_any_element()),
            Phase::Error(message) => ("error", column(10.).child(*message).child(button("Retry").on_click(cx.listener(|app, _, window, cx| app.restart(window, cx)))).into_any_element()),
        }
    }

    fn mirroring(&self, frame: &Picture, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let fullscreen = window.is_fullscreen();
        let viewport = window.viewport_size();
        let top = if fullscreen { px(0.) } else { scaled(titlebar::HEIGHT) };
        let available = size(viewport.width, viewport.height - top);
        let scale = (available.width / frame.width as f32).min(available.height / frame.height as f32);
        let dimensions = size(scale * frame.width as f32, scale * frame.height as f32);
        let origin = point((available.width - dimensions.width) / 2., (available.height - dimensions.height) / 2.);
        let bounds = Bounds::new(point(origin.x, origin.y + top), dimensions);
        let mut stage = div().relative().size_full()
            .child(img(frame.image.clone()).absolute().left(origin.x).top(origin.y).w(dimensions.width).h(dimensions.height))
            .on_any_mouse_down(cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                if app.control.mode == Mode::Off {
                    if event.button == MouseButton::Right {
                        app.control.mode = Mode::Menu;
                        cx.notify();
                    } else if event.button == MouseButton::Left && event.click_count == 2 {
                        window.toggle_fullscreen();
                    }
                } else if window.is_window_active() && let Some(position) = normalized(bounds, event.position, false) {
                    if app.control.mode == Mode::Calibrating {
                        app.control.adjust(position);
                        cx.notify();
                    } else {
                        app.control.button(position, event.button, true);
                    }
                }
            }))
            .capture_any_mouse_up(cx.listener(move |app, event: &MouseUpEvent, _, _| {
                if let Some(position) = normalized(bounds, event.position, true) {
                    app.control.button(position, event.button, false);
                }
            }))
            .on_mouse_move(cx.listener(move |app, event: &MouseMoveEvent, window, _| {
                if window.is_window_active() && let Some(position) = normalized(bounds, event.position, app.control.dragging()) {
                    app.control.move_to(position);
                }
            }))
            .on_scroll_wheel(cx.listener(move |app, event: &ScrollWheelEvent, _, _| {
                if let Some(position) = normalized(bounds, event.position, false) {
                    app.control.wheel(position, event.delta);
                }
            }));
        let action = if fullscreen { "back" } else { "stop" };
        let image = img(ImageSource::Resource(Resource::Embedded(action.into()))).size(scaled(25.));
        let exit = div().id("exit").absolute().occlude().left(scaled(10.)).top(scaled(10.)).size(scaled(25.)).child(fade_in(div().child(image), action))
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |app, _, window, cx| {
                if fullscreen {
                    window.toggle_fullscreen();
                } else {
                    app.restart(window, cx);
                }
            }));
        let calibration = (self.control.mode == Mode::Calibrating).then_some(self.control.first.is_some());
        if let Some((second, opacity)) = reveal("target", calibration, window, cx) {
            let target = if second { 0.88 } else { 0.12 };
            let marker = div().absolute().left(origin.x + dimensions.width * target - scaled(7.)).top(origin.y + dimensions.height * target - scaled(7.)).size(scaled(14.)).rounded_full().border(scaled(2.)).border_color(white()).bg(rgb(0x0080ff));
            stage = stage.child(marker.opacity(opacity));
        }
        let mode = self.control.mode;
        let visible = !matches!(mode, Mode::Off | Mode::Direct);
        if let Some((shown, opacity)) = reveal("controls", visible.then_some(mode), window, cx) {
            let panel = self.control_view(shown, frame, cx).relative().occlude().on_any_mouse_down(|_, _, cx| cx.stop_propagation());
            let panel = panel.when(!visible, |panel| panel.child(div().absolute().inset_0().occlude()));
            let overlay = column(0.).absolute().inset_0().opacity(opacity).child(panel);
            stage = stage.child(overlay);
        }
        stage.child(Feedback::opacity(exit, 0.8))
    }

    fn control_view(&self, mode: Mode, frame: &Picture, cx: &mut Context<Self>) -> Div {
        let cancel = button("Cancel").on_click(cx.listener(|app, _, _, cx| {
            app.control.stop();
            cx.notify();
        }));
        let mut panel = instructions();
        match mode {
            Mode::Menu => {
                let pair = button("Bluetooth input").on_click(cx.listener(|app, _, _, cx| {
                    app.control.pair();
                    cx.notify();
                }));
                let fullscreen = button("Toggle full screen").on_click(cx.listener(|app, _, window, cx| {
                    app.control.stop();
                    window.toggle_fullscreen();
                    cx.notify();
                }));
                panel = panel.child(format!("{}   ·   {} × {}   ·   {} fps", self.device, frame.width, frame.height, self.fps)).child(div().flex().gap(scaled(6.)).child(pair).child(fullscreen).child(cancel));
            }
            Mode::Pairing => {
                if self.control.pc.is_empty() {
                    panel = panel.child("Starting Bluetooth…");
                } else {
                    panel = panel.child(fade_in(div().child(format!("On your Mac, pair with “{}” in Bluetooth settings.", self.control.pc)), "bluetooth-pairing"));
                    if self.control.hosts.is_empty() {
                        panel = panel.child(fade_in(div().child("Waiting for your Mac…"), "waiting-for-mac"));
                    } else {
                        let hosts = self.control.hosts.iter().cloned().enumerate().map(|(index, host)| {
                            let row = div().id(("host", index)).w_full().h(scaled(25.)).rounded(scaled(5.)).py(scaled(5.)).child(host.name.clone());
                            Feedback::gray(row, 0x3c, 0x60, 0x36).on_click(cx.listener(move |app, _, _, cx| {
                                app.control.select(host.clone());
                                cx.notify();
                            }))
                        });
                        let list = div().id("hosts").w(scaled(188.)).max_h(scaled(100.)).overflow_y_scroll().children(hosts);
                        panel = panel.child(fade_in(div().child(list), "bluetooth-hosts"));
                    }
                }
                panel = panel.child(cancel);
            }
            Mode::Error => panel = panel.child("Check Bluetooth and LE peripheral support on this PC.").child(cancel),
            Mode::Preview => {
                let calibrate = button("Calibrate").on_click(cx.listener(|app, _, _, cx| {
                    app.control.calibrate();
                    cx.notify();
                }));
                let reset = button("Reset").on_click(cx.listener(|app, _, _, cx| {
                    app.save_mapping(Mapping::default());
                    cx.notify();
                }));
                let start = button("Enable input").on_click(cx.listener(|app, _, _, cx| {
                    app.control.mode = Mode::Direct;
                    cx.notify();
                }));
                panel = panel.child("Check pointer alignment. Press Esc to release control.").child(div().flex().gap(scaled(6.)).child(calibrate).child(reset).child(start).child(cancel));
            }
            Mode::Calibrating => {
                let next = button(if self.control.first.is_none() { "Next" } else { "Save" }).on_click(cx.listener(|app, _, _, cx| {
                    app.calibrate_next();
                    cx.notify();
                }));
                panel = panel.child("Align the Mac pointer with the dot using the arrow keys.").child("Hold Shift for larger steps. Press Enter to confirm.").child(div().flex().gap(scaled(6.)).child(next).child(cancel));
            }
            _ => {}
        }
        if !self.control.message.is_empty() {
            panel = panel.child(fade_in(div().child(self.control.message), self.control.message));
        }
        panel
    }
}

fn normalized(bounds: Bounds<Pixels>, p: Point<Pixels>, capture: bool) -> Option<[f32; 2]> {
    if bounds.size.width <= px(0.) || bounds.size.height <= px(0.) || (!capture && !bounds.contains(&p)) {
        return None;
    }
    Some([((p.x - bounds.left()) / bounds.size.width).clamp(0., 1.), ((p.y - bounds.top()) / bounds.size.height).clamp(0., 1.)])
}

impl Render for WinPlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().size_full().flex().flex_col().bg(black()).overflow_hidden().font_family("Pretendard Variable").text_size(scaled(12.)).line_height(scaled(15.)).text_color(white())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(|app, event: &KeyUpEvent, _, _| app.control.key(&event.keystroke.key, event.keystroke.modifiers, false)))
            .on_modifiers_changed(cx.listener(|app, event: &ModifiersChangedEvent, _, _| app.control.key("", event.modifiers, false)));
        let (screen, content) = self.content(window, cx);
        let body = column(0.).w_full().flex_1().min_h_0().child(content);
        root.when(!window.is_fullscreen(), |root| root.rounded(scaled(5.)).child(fade_in(titlebar::bar(), "titlebar"))).child(fade_in(body, screen))
    }
}
