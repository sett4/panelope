use gpui::{App, Hsla, px};
use gpui_kit::component::Theme;
use serde::Deserialize;
use std::{rc::Rc, sync::LazyLock};

#[derive(Deserialize)]
pub struct Colors {
    pub background: Hsla,
    pub foreground: Hsla,
    #[serde(rename = "muted.foreground")]
    pub muted_foreground: Hsla,
    #[serde(rename = "title_bar.background")]
    pub title_bar_background: Hsla,
    #[serde(rename = "title_bar.inactive_background")]
    pub title_bar_inactive_background: Hsla,
}

#[derive(Deserialize)]
struct Themes {
    #[serde(rename = "window.radius")]
    window_radius: usize,
    light: Colors,
    dark: Colors,
}

static THEMES: LazyLock<Themes> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../themes/panelope.json"))
        .expect("invalid bundled Panelope theme")
});

pub fn init(cx: &mut App) {
    let radius = THEMES.window_radius;
    Theme::update(cx, |theme| {
        theme.window_radius = px(radius as f32);
        Rc::make_mut(&mut theme.light_theme).window_radius = Some(radius);
        Rc::make_mut(&mut theme.dark_theme).window_radius = Some(radius);
    });
}

pub fn current(cx: &App) -> &'static Colors {
    if Theme::global(cx).is_dark() {
        &THEMES.dark
    } else {
        &THEMES.light
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_themes_distinguish_window_activation() {
        for colors in [&THEMES.light, &THEMES.dark] {
            assert_ne!(
                colors.title_bar_background,
                colors.title_bar_inactive_background
            );
            assert_ne!(colors.foreground, colors.muted_foreground);
        }
        assert_ne!(THEMES.light.background, THEMES.dark.background);
    }
}
