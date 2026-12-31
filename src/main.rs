#![windows_subsystem = "windows"]

mod card;
mod card_system;
mod file_picker;
mod llama_log;
mod model_error;
mod model_picker;
mod model_system;
mod muse_prompt;
mod picture_system;
mod play_system;
mod shelf_system;
mod stage;
mod story_file;
mod tokens;
mod trouble;
mod trouble_log;
mod turn;
mod window;

use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    thread,
};

use gpui::{
    App, Bounds, Focusable, KeyBinding, QuitMode, ScrollHandle, TitlebarOptions, WindowBounds,
    WindowOptions, prelude::*, px, size,
};
use gpui_ce_elements::editable_text::actions::{DEFAULT_INPUT_CONTEXT, default_bindings};

use crate::{
    picture_system::PictureShelf,
    stage::{CharacterBox, Direction, DirectionBox, Luck, Padlock, Stage, VibeBox, YouBox},
    story_file::{ShelvedStory, StoryFile},
    trouble::{Trouble, WindowSaid},
    turn::{Character, DirectionWords, Vibe, YourWords},
    window::{Say, StageWindow},
};

fn main() {
    trouble_log::write_down_crashes();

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
                            return;
                        }
                    }
                    stage
                        .update(cx, |stage: &mut Stage, cx| {
                            play_system::model_thread_ended(stage);
                            cx.notify();
                        })
                        .ok(); // the window has closed
                })
                .detach();

                cx.spawn(async move |stage, cx| {
                    while let Ok(error) = saving_troubles.recv().await {
                        let shown = stage.update(cx, |stage: &mut Stage, cx| {
                            trouble_log::raise(stage, Trouble::StoryNotSaved(error));
                            cx.notify();
                        });
                        if shown.is_err() {
                            return;
                        }
                    }
                    stage
                        .update(cx, |stage: &mut Stage, cx| {
                            trouble_log::raise(stage, Trouble::SavingThreadEnded);
                            cx.notify();
                        })
                        .ok(); // the window has closed
                })
                .detach();

                let mut troubles = Vec::new();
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
                let picture_shelf = match picture_system::open_shelf() {
                    Ok(picture_shelf) => picture_shelf,
                    Err(error) => {
                        troubles.push(Trouble::PicturesNotOpened(error));
                        PictureShelf {
                            folder: PathBuf::new(),
                            pictures: Vec::new(),
                        }
                    }
                };
                let ShelvedStory { file_name, story } = if shelf.is_empty() {
                    ShelvedStory {
                        file_name: story_file::new_file_name(),
                        story: StoryFile {
                            character: Character(String::new()),
                            vibe: Vibe(String::new()),
                            story: Vec::new(),
                            you: YourWords(String::new()),
                            direction: DirectionWords(String::new()),
                            padlock: Padlock::Unlocked,
                            luck: Luck::Off,
                            cards: Vec::new(),
                            picture: None,
                        },
                    }
                } else {
                    shelf.remove(0)
                };

                let mut stage = Stage {
                    model: None,
                    shelf,
                    file_name,
                    character: CharacterBox(shelf_system::writing(story.character.0, cx)),
                    vibe: VibeBox(shelf_system::writing(story.vibe.0, cx)),
                    story: story.story,
                    you: YouBox(shelf_system::writing(story.you.0, cx)),
                    direction: Direction {
                        words: DirectionBox(shelf_system::writing(story.direction.0, cx)),
                        padlock: story.padlock,
                    },
                    luck: story.luck,
                    cards: card_system::set_out(story.cards, cx),
                    picture: story.picture,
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
                    Ok(Some(model)) => model_picker::load(&mut stage, model),
                    Ok(None) => {}
                    Err(error) => {
                        trouble_log::raise(&mut stage, Trouble::RememberedModelNotRead(error));
                    }
                }
                for trouble in troubles {
                    trouble_log::raise(&mut stage, trouble);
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
                window.focus(&stage.read(cx).you.0.focus_handle(cx), cx);
                cx.new(|cx| {
                    cx.observe(&stage, |_, _, cx| cx.notify()).detach();
                    StageWindow { stage }
                })
            });
            if let Err(error) = opened {
                let trouble = Trouble::WindowNotOpened(WindowSaid(error.to_string()));
                if let Err(error) = trouble_log::write(&trouble) {
                    eprintln!("{trouble}\nThis could not be written to stage.log: {error}");
                }
                cx.quit();
            }
            cx.activate(true);
        });
}
