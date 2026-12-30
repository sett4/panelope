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
        let opening = cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hello));
        cx.spawn(async move |_| {
            opening.await.expect("failed to open the GPUI window");
        })
        .detach();
        cx.activate(true);
    });
}
