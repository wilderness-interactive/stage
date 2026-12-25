use std::sync::atomic::Ordering;

use gpui::{Context, Entity, Focusable, Window, px};
use gpui_ce_elements::editable_text::EditableTextState;

use crate::{
    model_system::{News, Order},
    stage::{Direction, ModelCondition, Padlock, Panel, Stage, Trouble},
    story_file::StoryFile,
    turn::{Message, Speaker, Turn},
};

const SYSTEM_PROMPT: &str = "This is a story told in turns. The user plays one person in it, and you play the character described below. Write only what the character says and does. The user's words, actions and feelings are the user's to write. Put actions in *asterisks* and speech in quotation marks.";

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
        });
        stage.you.update(cx, |you, cx| you.emplace("", cx));
    }
    let Some(Message {
        speaker: Speaker::You,
        ..
    }) = stage.story.last()
    else {
        return;
    };

    let direction = written(&stage.direction.words, cx);
    let turn = Turn {
        system_prompt: SYSTEM_PROMPT.to_owned(),
        character: stage.character.read(cx).as_str().trim().to_owned(),
        story: stage.story.clone(),
        vibe: written(&stage.vibe, cx),
        direction: direction.clone(),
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
        None => &stage.you,
    };
    window.focus(&writing.focus_handle(cx), cx);
    cx.notify();
}

pub fn hear(stage: &mut Stage, news: News, cx: &mut Context<Stage>) {
    let Some(model) = &mut stage.model else {
        return;
    };

    match news {
        News::Loading { percent } => model.condition = ModelCondition::Loading { percent },
        News::ModelReady => model.condition = ModelCondition::Ready,
        News::ModelFailed(error) => {
            model.condition = ModelCondition::Failed;
            stage.trouble = Some(Trouble::Model(error));
        }
        News::Wrote(words) => {
            let below = stage.story_scroll.max_offset().y + stage.story_scroll.offset().y;
            match stage.story.last_mut() {
                Some(Message {
                    speaker: Speaker::Character,
                    words: reply,
                }) => reply.push_str(&words),
                Some(Message {
                    speaker: Speaker::You,
                    ..
                })
                | None => stage.story.push(Message {
                    speaker: Speaker::Character,
                    words,
                }),
            }
            if below < px(40.0) {
                stage.story_scroll.scroll_to_bottom();
            }
            save(stage, cx);
        }
        News::ReplyFinished => {
            if let Some(Message {
                speaker: Speaker::You,
                ..
            }) = stage.story.last()
            {
                give_back_direction(&model.condition, &stage.direction, cx);
            }
            model.condition = ModelCondition::Ready;
            save(stage, cx);
        }
        News::TurnFailed(error) => {
            give_back_direction(&model.condition, &stage.direction, cx);
            model.condition = ModelCondition::Ready;
            stage.trouble = Some(Trouble::Turn(error));
            save(stage, cx);
        }
    }
    cx.notify();
}

pub fn save(stage: &Stage, cx: &Context<Stage>) {
    let story = StoryFile {
        character: stage.character.read(cx).as_str().to_owned(),
        vibe: stage.vibe.read(cx).as_str().to_owned(),
        story: stage.story.clone(),
        you: stage.you.read(cx).as_str().to_owned(),
        direction: stage.direction.words.read(cx).as_str().to_owned(),
        padlock: stage.direction.padlock,
    };
    stage.story_files.try_send(story).ok();
}

fn give_back_direction(condition: &ModelCondition, direction: &Direction, cx: &mut Context<Stage>) {
    if let ModelCondition::Replying {
        direction: Some(given),
    } = condition
        && direction.words.read(cx).as_str().is_empty()
    {
        direction
            .words
            .update(cx, |words, cx| words.emplace(given, cx));
    }
}

fn written(field: &Entity<EditableTextState>, cx: &Context<Stage>) -> Option<String> {
    let words = field.read(cx).as_str().trim();
    (!words.is_empty()).then(|| words.to_owned())
}
