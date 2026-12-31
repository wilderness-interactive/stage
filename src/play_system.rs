use std::{
    hash::{BuildHasher, Hasher, RandomState},
    sync::atomic::Ordering,
};

use gpui::{Context, Entity, Focusable, Window, px};
use gpui_ce_elements::editable_text::EditableTextState;

use crate::{
    card_system,
    model_system::{News, Order},
    shelf_system,
    stage::{Luck, Model, ModelCondition, Padlock, Panel, Stage},
    trouble::Trouble,
    trouble_log,
    turn::{
        Character, CharacterWords, DirectionWords, Memory, Message, Roll, SystemPrompt, Telling,
        Turn, Vibe, YourWords,
    },
};

const DICE: [Roll; 6] = [
    Roll::One,
    Roll::Two,
    Roll::Three,
    Roll::Four,
    Roll::Five,
    Roll::Six,
];

pub fn take_turn(stage: &mut Stage, cx: &mut Context<Stage>) {
    let Some(Model {
        condition: ModelCondition::Ready,
        ..
    }) = stage.model
    else {
        return;
    };

    if let Some(words) = written(&stage.you.0, cx) {
        stage.story.push(Message::You {
            words: YourWords(words),
            roll: match stage.luck {
                Luck::Off => None,
                Luck::On => Some(roll()),
            },
        });
        stage.you.0.update(cx, |you, cx| you.emplace("", cx));
    }
    let Some(&Message::You { roll, .. }) = stage.story.last() else {
        return;
    };

    let direction = written(&stage.direction.words.0, cx).map(DirectionWords);
    let turn = Turn {
        world: card_system::world(
            &card_system::gather(stage, cx),
            &stage.story,
            direction.as_ref(),
        ),
        telling: telling(stage, cx),
        vibe: written(&stage.vibe.0, cx).map(Vibe),
        direction: direction.clone(),
        roll,
    };

    stage.troubles.clear();
    stage.open_panel = None;
    stage.stop.store(false, Ordering::Relaxed);
    match stage.orders.try_send(Order::TakeTurn(turn)) {
        Ok(()) => {
            if let Padlock::Unlocked = stage.direction.padlock {
                stage
                    .direction
                    .words
                    .0
                    .update(cx, |words, cx| words.emplace("", cx));
            }
            set_condition(stage, ModelCondition::Replying { direction });
        }
        Err(_) => model_thread_ended(stage),
    }

    stage.story_scroll.scroll_to_bottom();
    save(stage, cx);
    cx.notify();
}

pub fn remember_story(stage: &mut Stage, cx: &mut Context<Stage>) {
    let Some(Model {
        condition: ModelCondition::Ready,
        ..
    }) = stage.model
    else {
        return;
    };

    let memory = Memory {
        telling: telling(stage, cx),
        cards: card_system::gather(stage, cx),
    };
    stage.troubles.clear();
    stage.stop.store(false, Ordering::Relaxed);
    match stage.orders.try_send(Order::Remember(memory)) {
        Ok(()) => set_condition(stage, ModelCondition::Remembering),
        Err(_) => model_thread_ended(stage),
    }
    cx.notify();
}

fn telling(stage: &Stage, cx: &Context<Stage>) -> Telling {
    Telling {
        system_prompt: SystemPrompt(include_str!("story_prompt.txt")),
        character: Character(stage.character.0.read(cx).as_str().to_owned()),
        story: stage.story.clone(),
    }
}

pub fn stop(stage: &mut Stage) {
    stage.stop.store(true, Ordering::Relaxed);
}

pub fn turn_padlock(stage: &mut Stage, cx: &mut Context<Stage>) {
    stage.direction.padlock = match stage.direction.padlock {
        Padlock::Unlocked => Padlock::Locked,
        Padlock::Locked => Padlock::Unlocked,
    };
    save(stage, cx);
    cx.notify();
}

pub fn turn_luck(stage: &mut Stage, cx: &mut Context<Stage>) {
    stage.luck = match stage.luck {
        Luck::Off => Luck::On,
        Luck::On => Luck::Off,
    };
    save(stage, cx);
    cx.notify();
}

fn roll() -> Roll {
    DICE[(RandomState::new().build_hasher().finish() % 6) as usize]
}

pub fn open_or_close(
    stage: &mut Stage,
    panel: Panel,
    window: &mut Window,
    cx: &mut Context<Stage>,
) {
    stage.open_panel = (stage.open_panel != Some(panel)).then_some(panel);
    let writing = match stage.open_panel {
        Some(Panel::Character) => &stage.character.0,
        Some(Panel::Vibe) => &stage.vibe.0,
        Some(Panel::Card(id)) => stage
            .cards
            .iter()
            .find(|card| card.id == id)
            .map_or(&stage.you.0, |card| &card.words.0),
        Some(Panel::World | Panel::Pictures | Panel::Stories) | None => &stage.you.0,
    };
    window.focus(&writing.focus_handle(cx), cx);
    cx.notify();
}

pub fn hear(stage: &mut Stage, news: News, cx: &mut Context<Stage>) {
    match news {
        News::Loading(percent) => set_condition(stage, ModelCondition::Loading(percent)),
        News::ModelReady => set_condition(stage, ModelCondition::Ready),
        News::ModelFailed(error) => {
            set_condition(stage, ModelCondition::Failed);
            trouble_log::raise(stage, Trouble::Model(error));
        }
        News::Wrote(words) => {
            if let Some(Model {
                condition: ModelCondition::Replying { .. },
                ..
            }) = stage.model
            {
                write_down(stage, words);
                save(stage, cx);
            }
        }
        News::ReplyFinished => {
            give_back_unused_direction(stage, cx);
            set_condition(stage, ModelCondition::Ready);
            save(stage, cx);
        }
        News::Remembered(cards) => {
            if let Some(Model {
                condition: ModelCondition::Remembering,
                ..
            }) = stage.model
            {
                card_system::remember(stage, cards, cx);
            }
            set_condition(stage, ModelCondition::Ready);
        }
        News::TurnFailed(error) => {
            give_back_unused_direction(stage, cx);
            set_condition(stage, ModelCondition::Ready);
            trouble_log::raise(stage, Trouble::Turn(error));
            save(stage, cx);
        }
    }
    cx.notify();
}

fn set_condition(stage: &mut Stage, condition: ModelCondition) {
    if let Some(model) = &mut stage.model {
        model.condition = condition;
    }
}

fn write_down(stage: &mut Stage, words: CharacterWords) {
    let below = stage.story_scroll.max_offset().y + stage.story_scroll.offset().y;
    match stage.story.last_mut() {
        Some(Message::Character { words: reply }) => reply.0.push_str(&words.0),
        Some(Message::You { .. }) | None => stage.story.push(Message::Character { words }),
    }
    if below < px(40.0) {
        stage.story_scroll.scroll_to_bottom();
    }
}

pub fn save(stage: &mut Stage, cx: &Context<Stage>) {
    let story = shelf_system::on_stage(stage, cx);
    if stage.story_files.try_send(story).is_err()
        && !stage
            .troubles
            .iter()
            .any(|trouble| matches!(trouble, Trouble::SavingThreadEnded))
    {
        trouble_log::raise(stage, Trouble::SavingThreadEnded);
    }
}

pub fn model_thread_ended(stage: &mut Stage) {
    set_condition(stage, ModelCondition::Failed);
    if !stage
        .troubles
        .iter()
        .any(|trouble| matches!(trouble, Trouble::Model(_) | Trouble::ModelThreadEnded))
    {
        trouble_log::raise(stage, Trouble::ModelThreadEnded);
    }
}

pub fn give_back_unused_direction(stage: &Stage, cx: &mut Context<Stage>) {
    if let Some(Model {
        condition: ModelCondition::Replying {
            direction: Some(given),
        },
        ..
    }) = &stage.model
        && let Some(Message::You { .. }) = stage.story.last()
        && stage.direction.words.0.read(cx).as_str().is_empty()
    {
        stage
            .direction
            .words
            .0
            .update(cx, |words, cx| words.emplace(&given.0, cx));
    }
}

fn written(field: &Entity<EditableTextState>, cx: &Context<Stage>) -> Option<String> {
    let words = field.read(cx).as_str().trim();
    (!words.is_empty()).then(|| words.to_owned())
}
