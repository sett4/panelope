#![cfg_attr(windows, windows_subsystem = "windows")]

use gpui::{App, Context, Window, div, prelude::*};
use gpui_kit::component::{TitleBar, button::Button};

struct Hello;

impl Render for Hello {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(TitleBar::new().child("Panelope GPUI Kit"))
            .child("Hello from GPUI Kit on Windows!")
            .child(
                Button::new("close")
                    .label("Close")
                    .on_click(|_, window, _| {
                        window.remove_window();
                    }),
            )
    }
}

fn main() {
    gpui_platform::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            let opening = gpui_kit::open_window(TitleBar::window_options(), cx, |window, cx| {
                window.set_window_title("Panelope GPUI Kit");
                cx.new(|_| Hello)
            });
            cx.spawn(async move |_| {
                opening.await.expect("failed to open the GPUI window");
            })
            .detach();
            cx.activate(true);
        });
}
