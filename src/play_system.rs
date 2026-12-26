use std::{
    hash::{BuildHasher, Hasher, RandomState},
    sync::atomic::Ordering,
};

use gpui::{Context, Entity, Focusable, Window, px};
use gpui_ce_elements::editable_text::EditableTextState;

use crate::{
    model_system::{News, Order},
    shelf_system,
    stage::{Luck, Model, ModelCondition, Padlock, Panel, Stage, Trouble},
    turn::{Message, Roll, Speaker, Turn},
};

const SYSTEM_PROMPT: &str = include_str!("story_prompt.txt");

pub fn take_turn(stage: &mut Stage, cx: &mut Context<Stage>) {
    let Some(model) = &mut stage.model else {
        return;
    };
    let ModelCondition::Ready = model.condition else {
        return;
    };

    if let Some(words) = written(&stage.you, cx) {
        stage.story.push(Message {
            speaker: Speaker::You,
            words,
            roll: match stage.luck {
                Luck::Off => None,
                Luck::On => Some(roll()),
            },
        });
        stage.you.update(cx, |you, cx| you.emplace("", cx));
    }
    let Some(Message {
        speaker: Speaker::You,
        roll,
        ..
    }) = stage.story.last()
    else {
        return;
    };

    let direction = written(&stage.direction.words, cx);
    let turn = Turn {
        system_prompt: SYSTEM_PROMPT.trim().to_owned(),
        character: stage.character.read(cx).as_str().trim().to_owned(),
        story: stage.story.clone(),
        vibe: written(&stage.vibe, cx),
        direction: direction.clone(),
        roll: *roll,
    };

    stage.trouble = None;
    stage.stop.store(false, Ordering::Relaxed);
    if stage.orders.try_send(Order::TakeTurn(turn)).is_ok() {
        if let Padlock::Unlocked = stage.direction.padlock {
            stage
                .direction
                .words
                .update(cx, |words, cx| words.emplace("", cx));
        }
        model.condition = ModelCondition::Replying { direction };
    }

    stage.story_scroll.scroll_to_bottom();
    save(stage, cx);
    cx.notify();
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
    match RandomState::new().build_hasher().finish() % 6 {
        0 => Roll::One,
        1 => Roll::Two,
        2 => Roll::Three,
        3 => Roll::Four,
        4 => Roll::Five,
        _ => Roll::Six,
    }
}

pub fn open_or_close(
    stage: &mut Stage,
    panel: Panel,
    window: &mut Window,
    cx: &mut Context<Stage>,
) {
    stage.open_panel = (stage.open_panel != Some(panel)).then_some(panel);
    let writing = match stage.open_panel {
        Some(Panel::Character) => &stage.character,
        Some(Panel::Vibe) => &stage.vibe,
        Some(Panel::Stories) | None => &stage.you,
    };
    window.focus(&writing.focus_handle(cx), cx);
    cx.notify();
}

pub fn hear(stage: &mut Stage, news: News, cx: &mut Context<Stage>) {
    match news {
        News::Loading { percent } => set_condition(stage, ModelCondition::Loading { percent }),
        News::ModelReady => set_condition(stage, ModelCondition::Ready),
        News::ModelFailed(error) => {
            set_condition(stage, ModelCondition::Failed);
            stage.trouble = Some(Trouble::Model(error));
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
        News::TurnFailed(error) => {
            give_back_unused_direction(stage, cx);
            set_condition(stage, ModelCondition::Ready);
            stage.trouble = Some(Trouble::Turn(error));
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

fn write_down(stage: &mut Stage, words: String) {
    let below = stage.story_scroll.max_offset().y + stage.story_scroll.offset().y;
    match stage.story.last_mut() {
        Some(Message {
            speaker: Speaker::Character,
            words: reply,
            ..
        }) => reply.push_str(&words),
        Some(Message {
            speaker: Speaker::You,
            ..
        })
        | None => stage.story.push(Message {
            speaker: Speaker::Character,
            words,
            roll: None,
        }),
    }
    if below < px(40.0) {
        stage.story_scroll.scroll_to_bottom();
    }
}

pub fn save(stage: &Stage, cx: &Context<Stage>) {
    stage
        .story_files
        .try_send(shelf_system::on_stage(stage, cx))
        .ok();
}

pub fn give_back_unused_direction(stage: &Stage, cx: &mut Context<Stage>) {
    if let Some(Model {
        condition: ModelCondition::Replying {
            direction: Some(given),
        },
        ..
    }) = &stage.model
        && let Some(Message {
            speaker: Speaker::You,
            ..
        }) = stage.story.last()
        && stage.direction.words.read(cx).as_str().is_empty()
    {
        stage
            .direction
            .words
            .update(cx, |words, cx| words.emplace(given, cx));
    }
}

fn written(field: &Entity<EditableTextState>, cx: &Context<Stage>) -> Option<String> {
    let words = field.read(cx).as_str().trim();
    (!words.is_empty()).then(|| words.to_owned())
}
