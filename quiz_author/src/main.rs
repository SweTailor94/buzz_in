mod document;
mod editor;
mod fields;

use editor::Editor;
use gpui::{
    AppContext, Application, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};
use gpui_component::Root;

fn main() {
    Application::new()
        .with_assets(gpui_component_assets::Assets)
        .run(|cx| {
            gpui_component::init(cx);
            let modifier = if cfg!(target_os = "macos") {
                "cmd"
            } else {
                "ctrl"
            };
            cx.bind_keys([
                KeyBinding::new(&format!("{modifier}-n"), editor::NewQuiz, None),
                KeyBinding::new(&format!("{modifier}-o"), editor::OpenQuiz, None),
                KeyBinding::new(&format!("{modifier}-s"), editor::SaveQuiz, None),
                KeyBinding::new(&format!("{modifier}-shift-s"), editor::SaveQuizAs, None),
            ]);
            cx.on_window_closed(|cx| cx.quit()).detach();
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Buzz In Quiz Author".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1024.), px(760.)),
                    cx,
                ))),
                window_min_size: Some(size(px(680.), px(480.))),
                ..Default::default()
            };
            if let Err(error) = cx.open_window(options, |window, cx| {
                let editor = cx.new(|cx| Editor::new(window, cx));
                let weak = editor.downgrade();
                window.on_window_should_close(cx, move |window, cx| {
                    weak.update(cx, |editor, cx| editor.should_close(window, cx))
                        .unwrap_or(true)
                });
                cx.new(|cx| Root::new(editor, window, cx))
            }) {
                eprintln!("Could not open Quiz Author: {error:#}");
                cx.quit();
            } else {
                cx.activate(true);
            }
        });
}
