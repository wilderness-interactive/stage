use gpui::{ClipboardItem, Context, Entity, Focusable, Window, prelude::*};
use gpui_ce_elements::editable_text::{EditableTextState, StringStorage, TextChanged};

use crate::{
    card_system,
    play_system::{self, StillRemembering},
    stage::{CharacterBox, Direction, DirectionBox, Padlock, Stage, StoryOnStage, VibeBox, YouBox},
    story_file::{self, ShelvedStory, Story, StoryFileName},
    trouble::Trouble,
    trouble_log,
    turn::{Character, DirectionWords, Message, Vibe, YourWords},
};

pub fn start_new_story(stage: &mut Stage, window: &mut Window, cx: &mut Context<Stage>) {
    if stage.story.messages.is_empty() {
        stage.open_panel = None;
        window.focus(&stage.story.you.0.focus_handle(cx), cx);
        cx.notify();
        return;
    }

    if let Err(StillRemembering) = play_system::leave_the_model(stage, cx) {
        trouble_log::raise(stage, Trouble::StillRemembering);
        cx.notify();
        return;
    }

    let old = take_off_stage(stage, cx).story;
    let new = ShelvedStory {
        file_name: story_file::new_file_name(),
        story: Story {
            messages: Vec::new(),
            you: YourWords(String::new()),
            direction: DirectionWords(String::new()),
            padlock: Padlock::Unlocked,
            ..old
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
    if let Err(StillRemembering) = play_system::leave_the_model(stage, cx) {
        trouble_log::raise(stage, Trouble::StillRemembering);
        cx.notify();
        return;
    }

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
    play_system::save(stage, cx);
    let left = take_off_stage(stage, cx);
    stage.shelf.insert(0, left);

    stage.story = put_on_stage(next, cx);
    trouble_log::clear_what_has_passed(stage);
    stage.open_panel = None;
    play_system::save(stage, cx);

    window.focus(&stage.story.you.0.focus_handle(cx), cx);
    stage.story_scroll.scroll_to_bottom();
    cx.notify();
}

pub fn copy_story(stage: &mut Stage, cx: &mut Context<Stage>) {
    let mut copy = String::new();
    for message in &stage.story.messages {
        match message {
            Message::You { words, .. } => copy.push_str(&format!("You: {}\n\n", words.0)),
            Message::Character { words } => copy.push_str(&format!("{}\n\n", words.0)),
        }
    }
    let not_sent = stage.story.you.0.read(cx).as_str();
    if !not_sent.is_empty() {
        copy.push_str(&format!("You: {not_sent}\n"));
    }
    cx.write_to_clipboard(ClipboardItem::new_string(copy));
    stage.open_panel = None;
    cx.notify();
}

pub fn put_on_stage(shelved: ShelvedStory, cx: &mut Context<Stage>) -> StoryOnStage {
    let story = shelved.story;
    StoryOnStage {
        file_name: shelved.file_name,
        character: CharacterBox(writing(story.character.0, cx)),
        vibe: VibeBox(writing(story.vibe.0, cx)),
        messages: story.messages,
        you: YouBox(writing(story.you.0, cx)),
        direction: Direction {
            words: DirectionBox(writing(story.direction.0, cx)),
            padlock: story.padlock,
        },
        luck: story.luck,
        cards: story
            .cards
            .into_iter()
            .map(|card| card_system::put_on_stage(card, cx))
            .collect(),
        picture: story.picture,
    }
}

pub fn take_off_stage(stage: &Stage, cx: &Context<Stage>) -> ShelvedStory {
    let story = &stage.story;
    ShelvedStory {
        file_name: story.file_name.clone(),
        story: Story {
            character: Character(story.character.0.read(cx).as_str().to_owned()),
            vibe: Vibe(story.vibe.0.read(cx).as_str().to_owned()),
            messages: story.messages.clone(),
            you: YourWords(story.you.0.read(cx).as_str().to_owned()),
            direction: play_system::direction_not_yet_followed(stage, cx),
            padlock: story.direction.padlock,
            luck: story.luck,
            cards: story
                .cards
                .iter()
                .map(|card| card_system::take_off(card, cx))
                .filter(|card| !card_system::has_nothing_on_it(card))
                .collect(),
            picture: story.picture.clone(),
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
