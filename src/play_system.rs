use std::hash::{BuildHasher, Hasher, RandomState};

use gpui::{Context, Entity, Focusable, Window, px};
use gpui_ce_elements::editable_text::EditableTextState;

use crate::{
    card_system,
    model_system::{News, Order},
    shelf_system,
    stage::{Luck, Model, ModelCondition, Padlock, Panel, Stage},
    story_file::SavingNews,
    trouble::Trouble,
    trouble_log,
    turn::{
        CharacterWords, DirectionWords, Memory, Message, Roll, SystemPrompt, Telling, Turn, Vibe,
        YourWords,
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

    if let Some(words) = written(&stage.story.you.0, cx) {
        stage.story.messages.push(Message::You {
            words: YourWords(words),
            roll: match stage.story.luck {
                Luck::Off => None,
                Luck::On => Some(roll()),
            },
        });
        stage.story.you.0.update(cx, |you, cx| you.emplace("", cx));
    }
    let Some(&Message::You { roll, .. }) = stage.story.messages.last() else {
        return;
    };

    let direction = written(&stage.story.direction.words.0, cx).map(DirectionWords);
    let story = shelf_system::take_off_stage(stage, cx).story;
    let turn = Turn {
        world: card_system::world(
            story.cards,
            &story.character,
            &story.messages,
            direction.as_ref(),
        ),
        telling: Telling {
            system_prompt: SystemPrompt(include_str!("story_prompt.txt")),
            character: story.character,
            messages: story.messages,
        },
        vibe: written(&stage.story.vibe.0, cx).map(Vibe),
        direction: direction.clone(),
        roll,
    };

    stage.troubles.clear();
    stage.open_panel = None;
    stage.stop.lower();
    match stage.orders.try_send(Order::TakeTurn(turn)) {
        Ok(()) => {
            let direction_taken = match stage.story.direction.padlock {
                Padlock::Locked => None,
                Padlock::Unlocked => {
                    stage
                        .story
                        .direction
                        .words
                        .0
                        .update(cx, |words, cx| words.emplace("", cx));
                    direction
                }
            };
            set_condition(stage, ModelCondition::Replying { direction_taken });
        }
        Err(_) => model_thread_ended(stage, cx),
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

    let story = shelf_system::take_off_stage(stage, cx).story;
    let memory = Memory {
        telling: Telling {
            system_prompt: SystemPrompt(include_str!("story_prompt.txt")),
            character: story.character,
            messages: story.messages,
        },
        cards: story.cards,
    };
    stage.troubles.clear();
    stage.stop.lower();
    match stage.orders.try_send(Order::Remember(memory)) {
        Ok(()) => set_condition(stage, ModelCondition::Remembering),
        Err(_) => model_thread_ended(stage, cx),
    }
    cx.notify();
}

pub fn leave_the_model(stage: &mut Stage, cx: &mut Context<Stage>) {
    let Some(model) = &stage.model else {
        return;
    };
    match model.condition {
        ModelCondition::Replying { .. } => {
            give_back_direction(stage, cx);
            stage.stop.raise();
            set_condition(stage, ModelCondition::LeavingStory);
        }
        ModelCondition::Remembering => {
            stage.stop.raise();
            set_condition(stage, ModelCondition::LeavingStory);
        }
        ModelCondition::Loading(_)
        | ModelCondition::Ready
        | ModelCondition::LeavingStory
        | ModelCondition::Failed => {}
    }
}

pub fn turn_padlock(stage: &mut Stage, cx: &mut Context<Stage>) {
    stage.story.direction.padlock = match stage.story.direction.padlock {
        Padlock::Unlocked => Padlock::Locked,
        Padlock::Locked => Padlock::Unlocked,
    };
    save(stage, cx);
    cx.notify();
}

pub fn turn_luck(stage: &mut Stage, cx: &mut Context<Stage>) {
    stage.story.luck = match stage.story.luck {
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
    let story = &stage.story;
    let writing = match stage.open_panel {
        Some(Panel::Character) => &story.character.0,
        Some(Panel::Vibe) => &story.vibe.0,
        Some(Panel::Card(id)) => story
            .cards
            .iter()
            .find(|card| card.id == id)
            .map_or(&story.you.0, |card| &card.words.0),
        Some(Panel::World | Panel::Pictures | Panel::Stories) | None => &story.you.0,
    };
    window.focus(&writing.focus_handle(cx), cx);
    cx.notify();
}

pub fn hear_the_model(stage: &mut Stage, news: News, cx: &mut Context<Stage>) {
    match news {
        News::LlamaLogNotStarted(error) => {
            trouble_log::raise(stage, Trouble::LlamaLogNotStarted(error));
        }
        News::Loading(percent) => set_condition(stage, ModelCondition::Loading(percent)),
        News::ModelReady => set_condition(stage, ModelCondition::Ready),
        News::ModelFailed(error) => {
            set_condition(stage, ModelCondition::Failed);
            trouble_log::raise(stage, Trouble::Model(error));
        }
        News::Wrote(words) => match &stage.model {
            Some(Model {
                condition: ModelCondition::Replying { .. },
                ..
            }) => {
                write_down(stage, words);
                save(stage, cx);
            }
            Some(Model {
                condition:
                    ModelCondition::Loading(_)
                    | ModelCondition::Ready
                    | ModelCondition::Remembering
                    | ModelCondition::LeavingStory
                    | ModelCondition::Failed,
                ..
            })
            | None => {}
        },
        News::ReplyFinished => {
            give_back_direction(stage, cx);
            finish(stage);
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
            finish(stage);
        }
        News::StoppedRemembering => finish(stage),
        News::TurnFailed(error) => {
            give_back_direction(stage, cx);
            finish(stage);
            trouble_log::raise(stage, Trouble::Turn(error));
            save(stage, cx);
        }
    }
    cx.notify();
}

pub fn hear_the_saving(stage: &mut Stage, news: SavingNews, cx: &mut Context<Stage>) {
    match news {
        SavingNews::Saved => stage
            .troubles
            .retain(|trouble| !matches!(trouble, Trouble::StoryNotSaved(_))),
        SavingNews::NotSaved(error) => trouble_log::raise(stage, Trouble::StoryNotSaved(error)),
    }
    cx.notify();
}

fn finish(stage: &mut Stage) {
    let Some(model) = &mut stage.model else {
        return;
    };
    match model.condition {
        ModelCondition::Replying { .. }
        | ModelCondition::Remembering
        | ModelCondition::LeavingStory => model.condition = ModelCondition::Ready,
        ModelCondition::Loading(_) | ModelCondition::Ready | ModelCondition::Failed => {}
    }
}

fn set_condition(stage: &mut Stage, condition: ModelCondition) {
    if let Some(model) = &mut stage.model {
        model.condition = condition;
    }
}

fn write_down(stage: &mut Stage, words: CharacterWords) {
    let below = stage.story_scroll.max_offset().y + stage.story_scroll.offset().y;
    match stage.story.messages.last_mut() {
        Some(Message::Character { words: reply }) => reply.0.push_str(&words.0),
        Some(Message::You { .. }) | None => {
            stage.story.messages.push(Message::Character { words });
        }
    }
    if below < px(40.0) {
        stage.story_scroll.scroll_to_bottom();
    }
}

pub fn save(stage: &mut Stage, cx: &Context<Stage>) {
    let story = shelf_system::take_off_stage(stage, cx);
    if stage.story_files.try_send(story).is_err() {
        saving_thread_ended(stage);
    }
}

pub fn saving_thread_ended(stage: &mut Stage) {
    if !stage
        .troubles
        .iter()
        .any(|trouble| matches!(trouble, Trouble::SavingThreadEnded))
    {
        trouble_log::raise(stage, Trouble::SavingThreadEnded);
    }
}

pub fn model_thread_ended(stage: &mut Stage, cx: &mut Context<Stage>) {
    give_back_direction(stage, cx);
    set_condition(stage, ModelCondition::Failed);
    if !stage
        .troubles
        .iter()
        .any(|trouble| matches!(trouble, Trouble::Model(_) | Trouble::ModelThreadEnded))
    {
        trouble_log::raise(stage, Trouble::ModelThreadEnded);
    }
}

pub fn direction_not_yet_followed(stage: &Stage, cx: &Context<Stage>) -> DirectionWords {
    let in_the_box = stage.story.direction.words.0.read(cx).as_str();
    match (direction_taken(stage), stage.story.messages.last()) {
        (Some(taken), Some(Message::You { .. })) if in_the_box.trim().is_empty() => taken.clone(),
        (Some(taken), Some(Message::You { .. })) => {
            DirectionWords(format!("{} {in_the_box}", taken.0))
        }
        (Some(_), Some(Message::Character { .. }) | None) | (None, _) => {
            DirectionWords(in_the_box.to_owned())
        }
    }
}

fn direction_taken(stage: &Stage) -> Option<&DirectionWords> {
    match &stage.model.as_ref()?.condition {
        ModelCondition::Replying { direction_taken } => direction_taken.as_ref(),
        ModelCondition::Loading(_)
        | ModelCondition::Ready
        | ModelCondition::Remembering
        | ModelCondition::LeavingStory
        | ModelCondition::Failed => None,
    }
}

fn give_back_direction(stage: &Stage, cx: &mut Context<Stage>) {
    let direction = direction_not_yet_followed(stage, cx);
    let words = &stage.story.direction.words.0;
    if words.read(cx).as_str() != direction.0 {
        words.update(cx, |words, cx| words.emplace(&direction.0, cx));
    }
}

fn written(field: &Entity<EditableTextState>, cx: &Context<Stage>) -> Option<String> {
    let words = field.read(cx).as_str().trim();
    (!words.is_empty()).then(|| words.to_owned())
}
