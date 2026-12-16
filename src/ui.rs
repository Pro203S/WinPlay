use crate::{Form, WinPlay, control::Mode, receiver::{Phase, Picture}, settings::{Mapping, SIZES}};
use gpui::{prelude::*, *};
use std::borrow::Cow;
use std::time::Duration;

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
    svg().path(name).w(px(width)).h(px(height)).flex_none().text_color(white())
}

fn column(gap: f32) -> Div {
    div().flex().flex_col().items_center().justify_center().gap(px(gap))
}

fn button(label: &'static str) -> Stateful<Div> {
    div().id(label).flex().items_center().justify_center().h(px(21.)).px(px(6.)).rounded(px(5.)).bg(rgb(0x474747)).cursor_pointer().hover(|s| s.bg(rgb(0x606060))).active(|s| s.bg(rgb(0x363636))).child(label)
}

fn titlebar() -> Div {
    let dot = |id, color| div().id(id).size(px(12.)).rounded_full().bg(rgb(color)).cursor_pointer().hover(|s| s.opacity(0.78));
    div().flex().items_center().w_full().h(px(32.)).flex_none().pl(px(10.)).gap(px(7.))
        .child(dot("close", 0xff3535).on_click(|_, window, _| window.remove_window()))
        .child(dot("minimize", 0xffcc00).on_click(|_, window, _| window.minimize_window()))
        .child(dot("maximize", 0x77ff00).on_click(|_, window, _| window.zoom_window()))
        .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
}

fn label(value: &'static str) -> Div {
    div().text_size(px(10.)).line_height(px(12.)).h(px(12.)).child(value)
}

fn instructions() -> Div {
    column(8.).w(px(368.)).px(px(10.)).py(px(12.)).rounded(px(8.)).bg(rgba(0x181818f5)).text_center()
}

impl WinPlay {
    fn lobby(&self, cx: &mut Context<Self>) -> Div {
        let text = column(0.).child("Open Screen Mirroring then,").child(format!("select “{}”", self.settings.name));
        let settings = div().id("settings").size(px(20.)).cursor_pointer().hover(|s| s.opacity(0.7)).child(icon("settings", 20., 20.)).on_click(cx.listener(|app, _, window, cx| app.edit(window, cx)));
        column(10.).child(icon("screens", 28., 28.)).child(text).child(settings)
    }

    fn password(&self, code: &str, cx: &mut Context<Self>) -> Div {
        let lock = icon("lock", 24., 34.).with_transformation(Transformation::scale(size(-1., 1.)));
        let digits = div().flex().gap(px(10.)).font_weight(FontWeight::BOLD).children(code.chars().map(|digit| div().w(px(6.)).text_center().child(digit.to_string())));
        column(7.).child(lock).child("AirPlay code:").child(digits).child(button("Cancel").w(px(52.)).on_click(cx.listener(|app, _, window, cx| app.restart(window, cx))))
    }

    fn settings_view(&self, form: &Form, cx: &mut Context<Self>) -> Div {
        let arrow = icon("down", 12., 7.).with_transformation(Transformation::scale(size(-1., 1.)));
        let expanded = form.expanded;
        let selector = div().id("resolution").flex().items_center().justify_between().w_full().h(px(27.)).px(px(13.)).rounded(px(5.)).bg(rgb(0x3c3c3c)).cursor_pointer()
            .child(form.size.clone()).child(arrow).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, window, cx| {
                if let Some(form) = &mut app.form {
                    form.expanded = !expanded;
                }
                app.focus.focus(window);
                cx.notify();
            }));
        let row = || div().flex().flex_col().gap(px(3.)).w(px(188.));
        let mut body = column(12.).relative()
            .child(row().child(label("Resolution:")).child(selector))
            .child(row().child(label("Name:")).child(form.field.clone()))
            .child(button("OK").w(px(29.)).on_click(cx.listener(|app, _, window, cx| app.save(window, cx))));
        if !form.error.is_empty() {
            body = body.child(div().absolute().top(px(140.)).w(px(346.)).text_center().text_color(rgb(0xff9595)).child(form.error));
        }
        if form.expanded {
            let choices = SIZES.iter().map(|&resolution| {
                div().id(resolution).flex().items_center().h(px(26.)).px(px(13.)).w_full().cursor_pointer().hover(|s| s.bg(rgb(0x535353))).child(resolution)
                    .on_click(cx.listener(move |app, _, _, cx| {
                        if let Some(form) = &mut app.form {
                            form.size = resolution.into();
                            form.expanded = false;
                        }
                        cx.notify();
                    }))
            });
            let menu = div().absolute().occlude().top(px(45.)).w_full().bg(rgb(0x303030)).rounded(px(5.)).overflow_hidden().shadow_md().children(choices)
                .on_mouse_down_out(cx.listener(|app, _, _, cx| {
                    if let Some(form) = &mut app.form {
                        form.expanded = false;
                    }
                    cx.notify();
                }));
            body = body.child(menu);
        }
        body
    }

    fn help_view(&self, addresses: &str, cx: &mut Context<Self>) -> Div {
        let buttons = div().flex().gap(px(8.)).child(button("Restart").on_click(cx.listener(|app, _, window, cx| app.restart(window, cx)))).child(button("OK").on_click(cx.listener(|app, _, _, cx| {
            app.help = None;
            cx.notify();
        })));
        instructions().child("Connect both devices to the same network.").child(format!("In Control Center → Screen Mirroring, select “{}”.", self.settings.name))
            .child("Right-click the video for Bluetooth controls.").child("F11 toggles full screen. Esc releases input.")
            .child(format!("{addresses}   ·   AirPlay TCP {}", self.port)).child(buttons)
    }

    fn content(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(addresses) = &self.help {
            return self.help_view(addresses, cx).into_any_element();
        }
        if let Some(form) = &self.form {
            return self.settings_view(form, cx).into_any_element();
        }
        match &self.phase {
            Phase::Waiting => self.lobby(cx).into_any_element(),
            Phase::Pairing(code) => self.password(code, cx).into_any_element(),
            Phase::Live => self.mirroring(self.picture.as_ref().unwrap(), window, cx).into_any_element(),
            Phase::Starting | Phase::Connecting => {
                let spinner = icon("spinner", 40., 39.).text_color(rgb(0x929292));
                spinner.with_animation("loading", Animation::new(Duration::from_millis(900)).repeat(), |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta)))).into_any_element()
            }
            Phase::Paused => column(10.).child("Mirroring paused").child(button("Stop").on_click(cx.listener(|app, _, window, cx| app.restart(window, cx)))).into_any_element(),
            Phase::Error(message) => column(10.).child(*message).child(button("Retry").on_click(cx.listener(|app, _, window, cx| app.restart(window, cx)))).into_any_element(),
        }
    }

    fn mirroring(&self, frame: &Picture, window: &Window, cx: &mut Context<Self>) -> Div {
        let fullscreen = window.is_fullscreen();
        let viewport = window.viewport_size();
        let top = if fullscreen { px(0.) } else { px(32.) };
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
        let exit = div().id("exit").absolute().occlude().left(px(10.)).top(px(10.)).size(px(25.)).cursor_pointer().hover(|s| s.opacity(0.8))
            .child(img(ImageSource::Resource(Resource::Embedded(action.into()))).size(px(25.)))
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |app, _, window, cx| {
                if fullscreen {
                    window.toggle_fullscreen();
                } else {
                    app.restart(window, cx);
                }
            }));
        if self.control.mode == Mode::Calibrating {
            let target = if self.control.first.is_some() { 0.88 } else { 0.12 };
            let marker = div().absolute().left(origin.x + dimensions.width * target - px(7.)).top(origin.y + dimensions.height * target - px(7.)).size(px(14.)).rounded_full().border_2().border_color(white()).bg(rgb(0x0080ff));
            stage = stage.child(marker);
        }
        if !matches!(self.control.mode, Mode::Off | Mode::Direct) {
            let panel = self.control_view(frame, cx).occlude().on_any_mouse_down(|_, _, cx| cx.stop_propagation());
            let overlay = column(0.).absolute().inset_0().child(panel);
            stage = stage.child(overlay);
        }
        stage.child(exit)
    }

    fn control_view(&self, frame: &Picture, cx: &mut Context<Self>) -> Div {
        let cancel = button("Cancel").on_click(cx.listener(|app, _, _, cx| {
            app.control.stop();
            cx.notify();
        }));
        let mut panel = instructions();
        match self.control.mode {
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
                panel = panel.child(format!("{}   ·   {} × {}   ·   {} fps", self.device, frame.width, frame.height, self.fps)).child(div().flex().gap(px(6.)).child(pair).child(fullscreen).child(cancel));
            }
            Mode::Pairing => {
                if self.control.pc.is_empty() {
                    panel = panel.child("Starting Bluetooth…");
                } else {
                    panel = panel.child(format!("On your Mac, pair with “{}” in Bluetooth settings.", self.control.pc));
                    if self.control.hosts.is_empty() {
                        panel = panel.child("Waiting for your Mac…");
                    } else {
                        let hosts = self.control.hosts.iter().cloned().enumerate().map(|(index, host)| {
                            div().id(("host", index)).w_full().h(px(25.)).rounded(px(5.)).bg(rgb(0x3c3c3c)).hover(|s| s.bg(rgb(0x606060))).cursor_pointer().py(px(5.)).child(host.name.clone())
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.control.select(host.clone());
                                    cx.notify();
                                }))
                        });
                        panel = panel.child(div().id("hosts").w(px(188.)).max_h(px(100.)).overflow_y_scroll().children(hosts));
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
                panel = panel.child("Check pointer alignment. Press Esc to release control.").child(div().flex().gap(px(6.)).child(calibrate).child(reset).child(start).child(cancel));
            }
            Mode::Calibrating => {
                let next = button(if self.control.first.is_none() { "Next" } else { "Save" }).on_click(cx.listener(|app, _, _, cx| {
                    app.calibrate_next();
                    cx.notify();
                }));
                panel = panel.child("Align the Mac pointer with the dot using the arrow keys.").child("Hold Shift for larger steps. Press Enter to confirm.").child(div().flex().gap(px(6.)).child(next).child(cancel));
            }
            _ => {}
        }
        if !self.control.message.is_empty() {
            panel = panel.child(self.control.message);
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
        let root = div().size_full().flex().flex_col().bg(black()).overflow_hidden().font_family("Pretendard Variable").text_size(px(12.)).line_height(px(15.)).text_color(white())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(|app, event: &KeyUpEvent, _, _| app.control.key(&event.keystroke.key, event.keystroke.modifiers, false)))
            .on_modifiers_changed(cx.listener(|app, event: &ModifiersChangedEvent, _, _| app.control.key("", event.modifiers, false)));
        root.when(!window.is_fullscreen(), |root| root.rounded(px(5.)).child(titlebar())).child(column(0.).w_full().flex_1().min_h_0().child(self.content(window, cx)))
    }
}
