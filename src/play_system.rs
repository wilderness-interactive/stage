use std::{
    hash::{BuildHasher, Hasher, RandomState},
    sync::mpsc::{self, RecvTimeoutError},
    time::Duration,
};

use gpui::{Context, Entity, Focusable, Window, px};
use gpui_ce_elements::editable_text::EditableTextState;

use crate::{
    card_system,
    model_error::TurnError,
    model_system::{News, Order},
    shelf_system,
    stage::{LoadId, Luck, Model, ModelCondition, Padlock, Panel, Stage},
    story_file::{SavingNews, SavingOrder},
    trouble::{NotSaved, Trouble},
    trouble_log,
    turn::{CharacterWords, DirectionWords, Memory, Message, Roll, Telling, Turn, Vibe, YourWords},
};

const LONGEST_WAIT_FOR_A_SAVE: Duration = Duration::from_secs(10);

const DICE: [Roll; 6] = [
    Roll::One,
    Roll::Two,
    Roll::Three,
    Roll::Four,
    Roll::Five,
    Roll::Six,
];

pub struct StillRemembering;

pub enum Closing {
    Now,
    NotYet,
}

pub fn take_turn(stage: &mut Stage, cx: &mut Context<Stage>) {
    match &stage.model {
        Some(Model {
            condition: ModelCondition::Ready,
            ..
        }) => {}
        Some(Model {
            condition: ModelCondition::Failed,
            ..
        })
        | None => {
            trouble_log::clear_what_has_passed(stage);
            let already_said_why = stage.troubles.iter().any(|trouble| {
                matches!(
                    trouble,
                    Trouble::Model(_)
                        | Trouble::ModelThreadEnded
                        | Trouble::RememberedModelNotRead(_)
                )
            });
            if !already_said_why {
                trouble_log::raise(stage, Trouble::Turn(TurnError::NoModelLoaded));
            }
            cx.notify();
            return;
        }
        Some(Model {
            condition:
                ModelCondition::Loading(_)
                | ModelCondition::Replying { .. }
                | ModelCondition::Remembering
                | ModelCondition::LeavingStory,
            ..
        }) => return,
    }

    trouble_log::clear_what_has_passed(stage);
    let direction = written(&stage.story.direction.words.0, cx).map(DirectionWords);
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
    let Some(Message::You { .. }) = stage.story.messages.last() else {
        if direction.is_some() {
            trouble_log::raise(stage, Trouble::NothingSaidYet);
        }
        cx.notify();
        return;
    };

    let story = shelf_system::take_off_stage(stage, cx).story;
    let turn = Turn {
        world: card_system::world(
            story.cards,
            &story.character,
            &story.messages,
            direction.as_ref(),
        ),
        telling: Telling {
            character: story.character,
            messages: story.messages,
        },
        vibe: written(&stage.story.vibe.0, cx).map(Vibe),
        direction: direction.clone(),
    };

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
            character: story.character,
            messages: story.messages,
        },
        cards: story.cards,
    };
    trouble_log::clear_what_has_passed(stage);
    stage.stop.lower();
    match stage.orders.try_send(Order::Remember(memory)) {
        Ok(()) => set_condition(stage, ModelCondition::Remembering),
        Err(_) => model_thread_ended(stage, cx),
    }
    cx.notify();
}

pub fn leave_the_model(stage: &mut Stage, cx: &mut Context<Stage>) -> Result<(), StillRemembering> {
    let Some(model) = &stage.model else {
        return Ok(());
    };
    match model.condition {
        ModelCondition::Remembering => {
            trouble_log::clear_what_has_passed(stage);
            return Err(StillRemembering);
        }
        ModelCondition::Replying { .. } => {
            give_back_direction(stage, cx);
            stage.stop.raise();
            set_condition(stage, ModelCondition::LeavingStory);
        }
        ModelCondition::Loading(_)
        | ModelCondition::Ready
        | ModelCondition::LeavingStory
        | ModelCondition::Failed => {}
    }
    Ok(())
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
        News::Loading { load, percent } => {
            if is_the_chosen(load, stage) {
                set_condition(stage, ModelCondition::Loading(percent));
            }
        }
        News::ModelReady(load) => {
            if is_the_chosen(load, stage) {
                set_condition(stage, ModelCondition::Ready);
            }
        }
        News::ModelFailed { load, error } => {
            if is_the_chosen(load, stage) {
                set_condition(stage, ModelCondition::Failed);
                trouble_log::raise(stage, Trouble::Model(error));
            }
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
        News::Remembered(written) => {
            if let Some(Model {
                condition: ModelCondition::Remembering,
                ..
            }) = stage.model
            {
                card_system::remember(stage, written.cards, cx);
                for card in written.not_understood {
                    trouble_log::raise(stage, Trouble::CardNotUnderstood(card));
                }
            }
            finish_remembering(stage);
        }
        News::StoppedRemembering => finish_remembering(stage),
        News::TurnFailed(error) => {
            if let Some(Model {
                condition: ModelCondition::Replying { .. },
                ..
            }) = stage.model
            {
                give_back_direction(stage, cx);
                if let TurnError::StoryIsFull { .. } = error {
                    give_back_your_words(stage, cx);
                }
                trouble_log::raise(stage, Trouble::Turn(error));
                save(stage, cx);
            } else {
                trouble_log::note(stage, &Trouble::Turn(error)); // that story has been left
            }
            finish(stage);
        }
        News::RememberingFailed(error) => {
            finish_remembering(stage);
            trouble_log::raise(stage, Trouble::Remembering(error));
        }
    }
    cx.notify();
}

pub fn hear_the_saving(stage: &mut Stage, news: SavingNews, cx: &mut Context<Stage>) {
    match news {
        SavingNews::Saved => {
            let would_not_close = stage
                .troubles
                .iter()
                .any(|trouble| matches!(trouble, Trouble::ClosingLosesWriting(_)));
            stage.troubles.retain(|trouble| {
                !matches!(
                    trouble,
                    Trouble::StoriesNotSaved(_) | Trouble::ClosingLosesWriting(_)
                )
            });
            if would_not_close {
                trouble_log::raise(stage, Trouble::SavedAfterAll);
            }
        }
        SavingNews::NotSaved(unsaved) => {
            stage
                .troubles
                .retain(|trouble| !matches!(trouble, Trouble::StoriesNotSaved(_)));
            trouble_log::raise(stage, Trouble::StoriesNotSaved(unsaved));
        }
    }
    cx.notify();
}

fn is_the_chosen(load: LoadId, stage: &Stage) -> bool {
    stage.model.as_ref().is_some_and(|model| model.load == load)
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

fn finish_remembering(stage: &mut Stage) {
    finish(stage);
    stage.troubles.retain(|trouble| {
        !matches!(
            trouble,
            Trouble::StillRemembering | Trouble::ClosingStopsRemembering
        )
    });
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
    let order = SavingOrder {
        story: shelf_system::take_off_stage(stage, cx),
        answer: None,
    };
    if stage.story_files.try_send(order).is_err() {
        saving_thread_ended(stage);
    }
}

pub fn close(stage: &mut Stage, cx: &mut Context<Stage>) -> Closing {
    let asked_about_writing = stage
        .troubles
        .iter()
        .any(|trouble| matches!(trouble, Trouble::ClosingLosesWriting(_)));
    if !asked_about_writing && let Err(not_saved) = save_and_wait(stage, cx) {
        trouble_log::raise(stage, Trouble::ClosingLosesWriting(not_saved));
        cx.notify();
        return Closing::NotYet;
    }

    let asked_about_remembering = stage
        .troubles
        .iter()
        .any(|trouble| matches!(trouble, Trouble::ClosingStopsRemembering));
    if let Some(Model {
        condition: ModelCondition::Remembering,
        ..
    }) = stage.model
        && !asked_about_remembering
    {
        trouble_log::raise(stage, Trouble::ClosingStopsRemembering);
        cx.notify();
        return Closing::NotYet;
    }
    Closing::Now
}

fn save_and_wait(stage: &Stage, cx: &Context<Stage>) -> Result<(), NotSaved> {
    let (answer, saved) = mpsc::channel();
    let order = SavingOrder {
        story: shelf_system::take_off_stage(stage, cx),
        answer: Some(answer),
    };
    stage
        .story_files
        .try_send(order)
        .map_err(|_| NotSaved::SavingThreadEnded)?;
    match saved.recv_timeout(LONGEST_WAIT_FOR_A_SAVE) {
        Ok(saved) => saved.map_err(NotSaved::Stories),
        Err(RecvTimeoutError::Timeout) => Err(NotSaved::TookTooLong),
        Err(RecvTimeoutError::Disconnected) => Err(NotSaved::SavingThreadEnded),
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

fn give_back_your_words(stage: &mut Stage, cx: &mut Context<Stage>) {
    let words = match stage.story.messages.pop() {
        Some(Message::You { words, .. }) => words,
        Some(character @ Message::Character { .. }) => {
            stage.story.messages.push(character);
            return;
        }
        None => return,
    };
    stage.story.you.0.update(cx, |you, cx| {
        let written_since = you.as_str().to_owned();
        let both = if written_since.is_empty() {
            words.0
        } else {
            format!("{}\n{written_since}", words.0)
        };
        you.emplace(&both, cx);
    });
}

fn written(field: &Entity<EditableTextState>, cx: &Context<Stage>) -> Option<String> {
    let words = field.read(cx).as_str().trim();
    (!words.is_empty()).then(|| words.to_owned())
}
