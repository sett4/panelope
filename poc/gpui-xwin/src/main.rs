#![cfg_attr(windows, windows_subsystem = "windows")]

use gpui::{App, Context, Window, WindowOptions, div, prelude::*};

struct Hello;

impl Render for Hello {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Hello from GPUI on Windows!")
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hello))
            .detach_and_log_err(cx);
        cx.activate(true);
    });
}
