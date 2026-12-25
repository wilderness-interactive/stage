#![windows_subsystem = "windows"]

mod llama_log;
mod model_error;
mod model_picker;
mod model_system;
mod muse_prompt;
mod play_system;
mod stage;
mod story_file;
mod turn;
mod window;

use std::{
    sync::{Arc, atomic::AtomicBool},
    thread,
};

use gpui::{
    App, Bounds, Focusable, KeyBinding, QuitMode, ScrollHandle, TitlebarOptions, WindowBounds,
    WindowOptions, prelude::*, px, size,
};
use gpui_ce_elements::editable_text::{
    EditableTextState, StringStorage, TextChanged,
    actions::{DEFAULT_INPUT_CONTEXT, default_bindings},
};

use crate::{
    stage::{Direction, Padlock, Stage, Trouble},
    story_file::StoryFile,
    window::{Say, StageWindow},
};

fn main() {
    let (orders, orders_to_the_model) = async_channel::unbounded();
    let (news_from_the_model, news) = async_channel::unbounded();
    let stop = Arc::new(AtomicBool::new(false));

    let model_stop = stop.clone();
    thread::spawn(move || {
        model_system::run(orders_to_the_model, news_from_the_model, model_stop).ok()
    });

    let (story_files, stories_to_save) = async_channel::unbounded();
    let (troubles_saving, saving_troubles) = async_channel::unbounded();
    thread::spawn(move || story_file::run(stories_to_save, troubles_saving));

    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            cx.bind_keys(default_bindings().as_keybindings(Some(DEFAULT_INPUT_CONTEXT)));
            cx.bind_keys([KeyBinding::new("enter", Say, Some("Stage"))]);

            let stage = cx.new(|cx| {
                cx.spawn(async move |stage, cx| {
                    while let Ok(news) = news.recv().await {
                        let heard =
                            stage.update(cx, |stage, cx| play_system::hear(stage, news, cx));
                        if heard.is_err() {
                            break;
                        }
                    }
                })
                .detach();

                cx.spawn(async move |stage, cx| {
                    while let Ok(error) = saving_troubles.recv().await {
                        let shown = stage.update(cx, |stage: &mut Stage, cx| {
                            stage.trouble = Some(Trouble::StoryNotSaved(error));
                            cx.notify();
                        });
                        if shown.is_err() {
                            break;
                        }
                    }
                })
                .detach();

                let (saved, trouble) = match story_file::open() {
                    Ok(saved) => (saved, None),
                    Err(error) => (None, Some(Trouble::StoryNotOpened(error))),
                };
                let saved = saved.unwrap_or(StoryFile {
                    character: String::new(),
                    vibe: String::new(),
                    story: Vec::new(),
                    you: String::new(),
                    direction: String::new(),
                    padlock: Padlock::Unlocked,
                });
                let mut writing = |words: String| {
                    let writing = cx.new(|cx| {
                        let end = words.len();
                        let mut writing = EditableTextState::new(StringStorage::from(words), cx);
                        writing.move_to(end, cx);
                        writing
                    });
                    cx.subscribe(&writing, |stage: &mut Stage, _, _: &TextChanged, cx| {
                        play_system::save(stage, cx);
                        cx.notify();
                    })
                    .detach();
                    writing
                };

                let mut stage = Stage {
                    model: None,
                    character: writing(saved.character),
                    vibe: writing(saved.vibe),
                    story: saved.story,
                    you: writing(saved.you),
                    direction: Direction {
                        words: writing(saved.direction),
                        padlock: saved.padlock,
                    },
                    trouble,
                    open_panel: None,
                    story_scroll: ScrollHandle::new(),
                    orders,
                    story_files,
                    stop,
                };
                stage.story_scroll.scroll_to_bottom();
                if let Ok(model) = model_picker::remembered() {
                    model_picker::load(&mut stage, model);
                }
                stage
            });

            let bounds = Bounds::centered(None, size(px(1200.0), px(900.0)), cx);
            let options = WindowOptions::new()
                .window_bounds(Some(WindowBounds::Windowed(bounds)))
                .titlebar(Some(TitlebarOptions {
                    title: Some("Stage".into()),
                    ..TitlebarOptions::default()
                }));
            let opened = cx.open_window(options, |window, cx| {
                window.focus(&stage.read(cx).you.focus_handle(cx), cx);
                cx.new(|cx| {
                    cx.observe(&stage, |_, _, cx| cx.notify()).detach();
                    StageWindow { stage }
                })
            });
            if let Err(error) = opened {
                eprintln!("The window did not open: {error}");
                cx.quit();
            }
            cx.activate(true);
        });
}
