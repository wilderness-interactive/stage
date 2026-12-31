use std::sync::atomic::Ordering;

use gpui::{Context, Entity, Focusable, Window, prelude::*};
use gpui_ce_elements::editable_text::{EditableTextState, StringStorage, TextChanged};

use crate::{
    card_system, play_system,
    stage::{
        CharacterBox, Direction, DirectionBox, Model, ModelCondition, Padlock, Stage, VibeBox,
        YouBox,
    },
    story_file::{self, ShelvedStory, StoryFile, StoryFileName},
    turn::{Character, DirectionWords, Vibe, YourWords},
};

pub fn start_new_story(stage: &mut Stage, window: &mut Window, cx: &mut Context<Stage>) {
    if stage.story.is_empty() {
        stage.open_panel = None;
        window.focus(&stage.you.0.focus_handle(cx), cx);
        cx.notify();
        return;
    }

    let new = ShelvedStory {
        file_name: story_file::new_file_name(),
        story: StoryFile {
            character: Character(stage.character.0.read(cx).as_str().to_owned()),
            vibe: Vibe(stage.vibe.0.read(cx).as_str().to_owned()),
            story: Vec::new(),
            you: YourWords(String::new()),
            direction: DirectionWords(String::new()),
            padlock: Padlock::Unlocked,
            luck: stage.luck,
            cards: card_system::gather(stage, cx),
            picture: stage.picture.clone(),
        },
    };
    change_story(stage, new, window, cx);
}

pub fn open_story(
    stage: &mut Stage,
    file_name: &StoryFileName,
    window: &mut Window,
    cx: &mut Context<Stage>,
) {
    if let Some(place) = stage
        .shelf
        .iter()
        .position(|shelved| &shelved.file_name == file_name)
    {
        let chosen = stage.shelf.remove(place);
        change_story(stage, chosen, window, cx);
    }
}

fn change_story(
    stage: &mut Stage,
    next: ShelvedStory,
    window: &mut Window,
    cx: &mut Context<Stage>,
) {
    play_system::give_back_unused_direction(stage, cx);
    if let Some(Model {
        condition: condition @ (ModelCondition::Replying { .. } | ModelCondition::Remembering),
        ..
    }) = &mut stage.model
    {
        stage.stop.store(true, Ordering::Relaxed);
        *condition = ModelCondition::LeavingStory;
    }

    play_system::save(stage, cx);
    let left = on_stage(stage, cx);
    stage.shelf.insert(0, left);

    stage.file_name = next.file_name;
    stage.character = CharacterBox(writing(next.story.character.0, cx));
    stage.vibe = VibeBox(writing(next.story.vibe.0, cx));
    stage.story = next.story.story;
    stage.you = YouBox(writing(next.story.you.0, cx));
    stage.direction = Direction {
        words: DirectionBox(writing(next.story.direction.0, cx)),
        padlock: next.story.padlock,
    };
    stage.luck = next.story.luck;
    stage.cards = card_system::set_out(next.story.cards, cx);
    stage.picture = next.story.picture;
    stage.troubles.clear();
    stage.open_panel = None;
    play_system::save(stage, cx);

    window.focus(&stage.you.0.focus_handle(cx), cx);
    stage.story_scroll.scroll_to_bottom();
    cx.notify();
}

pub fn on_stage(stage: &Stage, cx: &Context<Stage>) -> ShelvedStory {
    ShelvedStory {
        file_name: stage.file_name.clone(),
        story: StoryFile {
            character: Character(stage.character.0.read(cx).as_str().to_owned()),
            vibe: Vibe(stage.vibe.0.read(cx).as_str().to_owned()),
            story: stage.story.clone(),
            you: YourWords(stage.you.0.read(cx).as_str().to_owned()),
            direction: DirectionWords(stage.direction.words.0.read(cx).as_str().to_owned()),
            padlock: stage.direction.padlock,
            luck: stage.luck,
            cards: card_system::gather(stage, cx),
            picture: stage.picture.clone(),
        },
    }
}

pub fn writing(words: String, cx: &mut Context<Stage>) -> Entity<EditableTextState> {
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
}
