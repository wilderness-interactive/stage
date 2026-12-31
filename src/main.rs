#![windows_subsystem = "windows"]

mod card;
mod card_system;
mod file_picker;
mod files;
mod first_story;
mod llama_log;
mod model_error;
mod model_picker;
mod model_system;
mod muse_prompt;
mod picture_system;
mod play_system;
mod shelf_system;
mod stage;
mod stop_signal;
mod story_file;
mod tokens;
mod trouble;
mod trouble_log;
mod turn;
mod window;

use std::{fs::File, thread};

use gpui::{
    App, Bounds, Context, Entity, Focusable, KeyBinding, QuitMode, ScrollHandle, TitlebarOptions,
    WindowBounds, WindowOptions, prelude::*, px, size,
};
use gpui_ce_elements::editable_text::actions::{DEFAULT_INPUT_CONTEXT, default_bindings};

use crate::{
    files::Lock,
    picture_system::{PictureFileName, PictureShelf},
    stage::Stage,
    stop_signal::StopSignal,
    story_file::ShelvedStory,
    trouble::{PictureNotAdded, Trouble, WindowSaid},
    window::{AlreadyOpenWindow, Say, StageWindow},
};

fn main() {
    trouble_log::write_down_crashes();

    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            cx.bind_keys(default_bindings().as_keybindings(Some(DEFAULT_INPUT_CONTEXT)));
            cx.bind_keys([KeyBinding::new("enter", Say, Some("Stage"))]);

            let lock =
                files::stage_folder().and_then(|folder| files::lock(&folder.join("stage.lock")));
            match lock {
                Ok(Lock::Held(lock)) => open_stage(Some(lock), Vec::new(), cx),
                Ok(Lock::HeldByAnotherStage) => open_already_open_window(cx),
                Err(error) => open_stage(None, vec![Trouble::NotLocked(error)], cx),
            }
            cx.activate(true);
        });
}

fn open_stage(mut lock: Option<File>, troubles: Vec<Trouble>, cx: &mut App) {
    let stop = StopSignal::lowered();
    let (orders, orders_to_the_model) = async_channel::unbounded();
    let (news_from_the_model, model_news) = async_channel::unbounded();
    let model_stop = stop.clone();
    thread::spawn(move || {
        model_system::run(orders_to_the_model, news_from_the_model, model_stop).ok() // the window has closed
    });

    let (story_files, stories_to_save) = async_channel::unbounded();
    let (news_from_saving, saving_news) = async_channel::unbounded();
    let mut saving = Some(thread::spawn(move || {
        story_file::run(stories_to_save, news_from_saving);
    }));

    let stage = cx.new(|cx| {
        cx.spawn(async move |stage, cx| {
            while let Ok(news) = model_news.recv().await {
                let heard = stage.update(cx, |stage, cx| {
                    play_system::hear_the_model(stage, news, cx);
                });
                if heard.is_err() {
                    return;
                }
            }
            stage
                .update(cx, |stage, cx| {
                    play_system::model_thread_ended(stage, cx);
                    cx.notify();
                })
                .ok(); // the window has closed
        })
        .detach();

        cx.spawn(async move |stage, cx| {
            while let Ok(news) = saving_news.recv().await {
                let heard = stage.update(cx, |stage, cx| {
                    play_system::hear_the_saving(stage, news, cx);
                });
                if heard.is_err() {
                    return;
                }
            }
            stage
                .update(cx, |stage: &mut Stage, cx| {
                    play_system::saving_thread_ended(stage);
                    cx.notify();
                })
                .ok(); // the window has closed
        })
        .detach();

        let mut troubles = troubles;
        let mut picture_shelf = match picture_system::open_shelf() {
            Ok(picture_shelf) => Some(picture_shelf),
            Err(error) => {
                troubles.push(Trouble::PicturesNotOpened(error));
                None
            }
        };
        let mut shelf = match story_file::open_all() {
            Ok((shelf, not_opened)) => {
                troubles.extend(not_opened.into_iter().map(Trouble::StoryNotOpened));
                shelf
            }
            Err(error) => {
                troubles.push(Trouble::ShelfNotOpened(error));
                Vec::new()
            }
        };
        let first = if shelf.is_empty() {
            open_first_story(&mut picture_shelf, &mut troubles)
        } else {
            shelf.remove(0)
        };

        let mut stage = Stage {
            model: None,
            story: shelf_system::put_on_stage(first, cx),
            shelf,
            picture_shelf,
            troubles: Vec::new(),
            open_panel: None,
            story_scroll: ScrollHandle::new(),
            orders,
            story_files,
            stop,
        };
        stage.story_scroll.scroll_to_bottom();

        match model_picker::remembered() {
            Ok(Some(model)) => model_picker::load(&mut stage, model, cx),
            Ok(None) => {}
            Err(error) => troubles.push(Trouble::RememberedModelNotRead(error)),
        }
        for trouble in troubles {
            trouble_log::raise(&mut stage, trouble);
        }
        stage
    });

    let stage_at_quit = stage.clone();
    cx.on_app_quit(move |cx| {
        stage_at_quit.update(cx, |stage, cx| {
            play_system::save(stage, cx);
            stage.story_files.close();
        });
        if let Some(saving) = saving.take() {
            saving.join().ok(); // a crash in it is already in stage.log
        }
        lock.take();
        async {}
    })
    .detach();

    open_window(stage, cx);
}

fn open_first_story(
    picture_shelf: &mut Option<PictureShelf>,
    troubles: &mut Vec<Trouble>,
) -> ShelvedStory {
    let hung = match picture_shelf {
        Some(shelf) => {
            let picture = PictureFileName("lighthouse.jpg".to_owned());
            picture_system::put_on_shelf(shelf, picture, first_story::PICTURE)
                .map_err(PictureNotAdded::NotCopied)
        }
        None => Err(PictureNotAdded::NoPictureShelf),
    };
    match hung {
        Ok(picture) => first_story::write_first_story(Some(picture)),
        Err(error) => {
            troubles.push(Trouble::PictureNotAdded(error));
            first_story::write_first_story(None)
        }
    }
}

fn open_window(stage: Entity<Stage>, cx: &mut App) {
    let opened = cx.open_window(window_options(1200.0, 900.0, cx), |window, cx| {
        window.focus(&stage.read(cx).story.you.0.focus_handle(cx), cx);
        cx.new(|cx: &mut Context<StageWindow>| {
            cx.observe(&stage, |_, _, cx| cx.notify()).detach();
            StageWindow { stage }
        })
    });
    if let Err(error) = opened {
        window_not_opened(WindowSaid(error.to_string()), cx);
    }
}

fn open_already_open_window(cx: &mut App) {
    let opened = cx.open_window(window_options(420.0, 160.0, cx), |_, cx| {
        cx.new(|_| AlreadyOpenWindow)
    });
    if let Err(error) = opened {
        window_not_opened(WindowSaid(error.to_string()), cx);
    }
}

fn window_not_opened(said: WindowSaid, cx: &mut App) {
    let trouble = Trouble::WindowNotOpened(said);
    if let Err(error) = trouble_log::write(&trouble) {
        eprintln!("{trouble}\nThis is not in stage.log. {error}");
    }
    cx.quit();
}

fn window_options(width: f32, height: f32, cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
    WindowOptions::new()
        .window_bounds(Some(WindowBounds::Windowed(bounds)))
        .titlebar(Some(TitlebarOptions {
            title: Some("Stage".into()),
            ..TitlebarOptions::default()
        }))
}
