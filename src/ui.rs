mod motion;
pub(crate) mod titlebar;

use crate::{Form, WinPlay, receiver::{Phase, Picture}, settings::SIZES};
use gpui::{prelude::*, *};
use motion::{Feedback, fade_in, reveal};
use std::borrow::Cow;
use std::time::Duration;
use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::ScreenToClient, UI::WindowsAndMessaging::GetCursorPos};

const SCALE: f32 = 1.25;
const SPIN_PERIOD: Duration = Duration::from_millis(1800);
const EXIT_INSET: f32 = 10.;
const EXIT_SIZE: f32 = 25.;

pub(crate) fn cursor_near_fullscreen_exit(window: &Window) -> bool {
    let mut cursor = POINT::default();
    if unsafe { GetCursorPos(&mut cursor) == 0 || ScreenToClient(titlebar::hwnd(window), &mut cursor) == 0 } {
        return false;
    }
    let scale = window.scale_factor();
    let position = point(px(cursor.x as f32 / scale), px(cursor.y as f32 / scale));
    let center = scaled(EXIT_INSET + EXIT_SIZE / 2.);
    let dx = f32::from(position.x - center);
    let dy = f32::from(position.y - center);
    Bounds::new(point(px(0.), px(0.)), window.viewport_size()).contains(&position) && dx * dx + dy * dy <= 100. * 100.
}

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

fn switch(label: &'static str, progress: f32) -> Feedback {
    let color = rgb(0x474747).blend(Rgba { a: progress, ..rgb(0x77ff00) });
    let knob = div().absolute().left(scaled(2. + progress * 12.)).top(scaled(2.)).size(scaled(12.)).rounded_full().bg(white());
    let track = div().relative().w(scaled(28.)).h(scaled(16.)).rounded_full().bg(color).child(knob);
    let row = div().id(label).flex().items_center().justify_between().w(scaled(188.)).h(scaled(18.)).child(label).child(track);
    Feedback::opacity(row, 0.82)
}

fn instructions() -> Div {
    column(8.).w(scaled(368.)).px(scaled(10.)).py(scaled(12.)).rounded(scaled(8.)).bg(rgba(0x181818f5)).text_center()
}

impl WinPlay {
    fn lobby(&self, cx: &mut Context<Self>) -> Div {
        let text = column(0.).child("Open Screen Mirroring,").child(format!("then select “{}”", self.settings.name));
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
        let startup = switch("Start with Windows", motion::switch_progress("startup", form.startup, window, cx)).on_click(cx.listener(|app, _, window, cx| {
            if let Some(form) = &mut app.form {
                form.startup = !form.startup;
            }
            app.focus.focus(window);
            cx.notify();
        }));
        let tray = switch("Keep in system tray", motion::switch_progress("tray", form.tray, window, cx)).on_click(cx.listener(|app, _, window, cx| {
            if let Some(form) = &mut app.form {
                form.tray = !form.tray;
            }
            app.focus.focus(window);
            cx.notify();
        }));
        let mut body = column(10.).relative()
            .child(row().child(label("Resolution:")).child(selector))
            .child(row().child(label("Name:")).child(form.field.clone()))
            .child(startup).child(tray)
            .child(button("OK").w(scaled(29.)).on_click(cx.listener(|app, _, window, cx| app.save(window, cx))));
        if !form.error.is_empty() {
            body = body.child(fade_in(div().absolute().top(scaled(191.)).w(scaled(346.)).text_center().text_color(rgb(0xff9595)).child(form.error), form.error));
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
            .child("Press F11 or double-click the video for full screen.").child("Press Esc to exit full screen.")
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
        let mut stage = div().relative().size_full()
            .child(img(frame.image.clone()).absolute().left(origin.x).top(origin.y).w(dimensions.width).h(dimensions.height))
            .on_any_mouse_down(cx.listener(|app, event: &MouseDownEvent, window, cx| {
                if event.button == MouseButton::Right {
                    app.menu = true;
                } else if event.button == MouseButton::Left {
                    if !app.menu && event.click_count == 2 {
                        window.toggle_fullscreen();
                    }
                    app.menu = false;
                }
                cx.notify();
            }));
        if let Some(((), opacity)) = reveal("video-menu", self.menu.then_some(()), window, cx) {
            let toggle = button(if fullscreen { "Exit full screen" } else { "Full screen" }).on_click(cx.listener(|app, _, window, cx| app.toggle_fullscreen(window, cx)));
            let cancel = button("Cancel").on_click(cx.listener(|app, _, _, cx| {
                app.menu = false;
                cx.notify();
            }));
            let details = format!("{}   ·   {} × {}   ·   {} fps", self.device, frame.width, frame.height, self.fps);
            let panel = instructions().relative().occlude().on_any_mouse_down(|_, _, cx| cx.stop_propagation()).child(details).child(div().flex().gap(scaled(6.)).child(toggle).child(cancel));
            let panel = panel.when(!self.menu, |panel| panel.child(div().absolute().inset_0().occlude()));
            stage = stage.child(column(0.).absolute().inset_0().opacity(opacity).child(panel));
        }
        let visible = !fullscreen || self.fullscreen_exit_visible;
        let opacity = if fullscreen {
            reveal("fullscreen-exit", visible.then_some(()), window, cx).map(|(_, opacity)| opacity)
        } else {
            Some(1.)
        };
        if let Some(opacity) = opacity {
            let action = if fullscreen { "back" } else { "stop" };
            let image = img(ImageSource::Resource(Resource::Embedded(action.into()))).size(scaled(EXIT_SIZE));
            let exit = div().absolute().left(scaled(EXIT_INSET)).top(scaled(EXIT_INSET)).size(scaled(EXIT_SIZE)).opacity(opacity);
            if visible {
                let image = if fullscreen { image.into_any_element() } else { fade_in(div().child(image), action).into_any_element() };
                let button = div().id("exit").size_full().occlude().child(image)
                    .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |app, _, window, cx| {
                        if fullscreen {
                            app.toggle_fullscreen(window, cx);
                        } else {
                            app.restart(window, cx);
                        }
                    }));
                stage = stage.child(exit.child(Feedback::opacity(button, 0.8)));
            } else {
                stage = stage.child(exit.child(image));
            }
        }
        stage
    }
}

impl Render for WinPlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().size_full().flex().flex_col().bg(black()).overflow_hidden().font_family("Pretendard Variable").text_size(scaled(12.)).line_height(scaled(15.)).text_color(white())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down));
        let (screen, content) = self.content(window, cx);
        let body = column(0.).w_full().flex_1().min_h_0().child(content);
        root.when(!window.is_fullscreen(), |root| root.rounded(scaled(5.)).child(fade_in(titlebar::bar(cx), "titlebar"))).child(fade_in(body, screen))
    }
}
