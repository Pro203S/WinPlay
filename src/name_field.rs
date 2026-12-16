use crate::ui::scaled;
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub struct NameField {
    pub text: String,
    pub focus: FocusHandle,
    anchor: usize,
    cursor: usize,
    marked: Option<Range<usize>>,
    line: Option<ShapedLine>,
    origin: Pixels,
    dragging: bool,
}

fn byte_offset(text: &str, utf16: usize) -> usize {
    let mut count = 0;
    for (index, ch) in text.char_indices() {
        count += ch.len_utf16();
        if count > utf16 {
            return index;
        }
    }
    text.len()
}

impl NameField {
    pub fn new(text: String, cx: &mut Context<Self>) -> Self {
        let end = text.len();
        Self { text, focus: cx.focus_handle(), anchor: end, cursor: end, marked: None, line: None, origin: px(0.), dragging: false }
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    fn utf16(&self, range: Range<usize>) -> Range<usize> {
        self.text[..range.start].encode_utf16().count()..self.text[..range.end].encode_utf16().count()
    }

    fn bytes(&self, range: Range<usize>) -> Range<usize> {
        byte_offset(&self.text, range.start)..byte_offset(&self.text, range.end)
    }

    fn replace(&mut self, range: Option<Range<usize>>, text: &str, cx: &mut Context<Self>) -> Range<usize> {
        let range = range.map(|r| self.bytes(r)).or(self.marked.take()).unwrap_or_else(|| self.selection());
        let text = text.replace(['\r', '\n'], "");
        let inserted = range.start..range.start + text.len();
        self.text.replace_range(range, &text);
        self.anchor = inserted.end;
        self.cursor = inserted.end;
        self.line = None;
        cx.notify();
        inserted
    }

    fn position(&self, x: Pixels) -> usize {
        self.line.as_ref().map_or(self.text.len(), |line| line.closest_index_for_x(x - self.origin))
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if self.marked.is_some() {
            return;
        }
        let selected = self.selection();
        let previous = self.text[..self.cursor].grapheme_indices(true).next_back().map_or(0, |(i, _)| i);
        let next = self.cursor + self.text[self.cursor..].graphemes(true).next().map_or(0, str::len);
        match key {
            "a" if modifiers.control => {
                self.anchor = 0;
                self.cursor = self.text.len();
            }
            "c" | "x" if modifiers.control => {
                if !selected.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.text[selected].into()));
                    if key == "x" {
                        self.replace(None, "", cx);
                    }
                }
            }
            "v" if modifiers.control => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace(None, &text, cx);
                }
            }
            "backspace" | "delete" => {
                if selected.is_empty() {
                    self.anchor = if key == "backspace" { previous } else { next };
                }
                self.replace(None, "", cx);
            }
            "home" | "end" | "left" | "right" => {
                self.cursor = match key {
                    "home" => 0,
                    "end" => self.text.len(),
                    "left" if !modifiers.shift && !selected.is_empty() => selected.start,
                    "right" if !modifiers.shift && !selected.is_empty() => selected.end,
                    "left" => previous,
                    _ => next,
                };
                if !modifiers.shift {
                    self.anchor = self.cursor;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        window.handle_input(&self.focus, ElementInputHandler::new(bounds, cx.entity()), cx);
        let style = window.text_style();
        let run = TextRun { len: self.text.len(), font: style.font(), color: style.color, background_color: None, underline: None, strikethrough: None };
        let line = window.text_system().shape_line(self.text.clone().into(), scaled(12.), &[run], None);
        let caret = line.x_for_index(self.cursor);
        self.origin = bounds.left() - (caret - bounds.size.width + scaled(1.)).max(px(0.));
        if self.focus.is_focused(window) {
            let range = self.selection();
            let left = self.origin + line.x_for_index(range.start);
            let right = self.origin + line.x_for_index(range.end);
            let color = if range.is_empty() { rgb(0xffffff) } else { rgb(0x4269a7) };
            window.paint_quad(fill(Bounds::new(point(left, bounds.top()), size((right - left).max(scaled(1.)), bounds.size.height)), color));
        }
        let _ = line.paint(point(self.origin, bounds.top()), bounds.size.height, window, cx);
        self.line = Some(line);
    }
}

impl Render for NameField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = cx.entity();
        let text = canvas(|_, _, _| (), move |bounds, _, window, cx| field.update(cx, |input, cx| input.paint(bounds, window, cx))).size_full();
        div().track_focus(&self.focus).cursor(CursorStyle::IBeam).w_full().h(scaled(27.)).px(scaled(13.)).py(scaled(6.)).bg(rgb(0x3c3c3c)).rounded(scaled(5.))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(|field, event: &MouseDownEvent, window, cx| {
                field.focus.focus(window);
                field.dragging = true;
                field.cursor = field.position(event.position.x);
                if event.click_count >= 2 {
                    field.anchor = 0;
                    field.cursor = field.text.len();
                } else if !event.modifiers.shift {
                    field.anchor = field.cursor;
                }
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|field, event: &MouseMoveEvent, _, cx| {
                if field.dragging && event.pressed_button == Some(MouseButton::Left) {
                    field.cursor = field.position(event.position.x);
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|field, _, _, _| field.dragging = false))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|field, _, _, _| field.dragging = false))
            .child(div().size_full().overflow_hidden().child(text))
    }
}

// Windows IME offsets count UTF-16 code units. Rust string selections use byte indices.
impl EntityInputHandler for NameField {
    fn text_for_range(&mut self, range: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let range = self.bytes(range);
        *actual = Some(self.utf16(range.clone()));
        Some(self.text[range].to_owned())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.utf16(self.selection()), reversed: self.cursor < self.anchor })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|range| self.utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.replace(range, text, cx);
    }

    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, selection: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let inserted = self.replace(range, text, cx);
        if let Some(selection) = selection {
            let marked = &self.text[inserted.clone()];
            self.anchor = inserted.start + byte_offset(marked, selection.start);
            self.cursor = inserted.start + byte_offset(marked, selection.end);
        }
        self.marked = (!inserted.is_empty()).then_some(inserted);
    }

    fn bounds_for_range(&mut self, range: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let line = self.line.as_ref()?;
        let range = self.bytes(range);
        Some(Bounds::from_corners(point(self.origin + line.x_for_index(range.start), bounds.top()), point(self.origin + line.x_for_index(range.end), bounds.bottom())))
    }

    fn character_index_for_point(&mut self, point: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text[..self.position(point.x)].encode_utf16().count())
    }
}
