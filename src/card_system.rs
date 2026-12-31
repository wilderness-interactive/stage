use std::hash::{BuildHasher, Hasher, RandomState};

use gpui::{Context, Focusable, Window};

use crate::{
    card::{Card, CardNames, CardWords, World},
    play_system, shelf_system,
    stage::{CardId, CardOnStage, CardWordsBox, NamesBox, Panel, Stage},
    turn::{DirectionWords, Message},
};

const MESSAGES_IN_A_SCENE: usize = 4;

pub fn world(cards: &[Card], story: &[Message], direction: Option<&DirectionWords>) -> World {
    let recent = story.iter().rev().take(MESSAGES_IN_A_SCENE);
    let mut scene = String::new();
    for message in recent {
        match message {
            Message::You { words, .. } => scene.push_str(&words.0),
            Message::Character { words } => scene.push_str(&words.0),
        }
        scene.push('\n');
    }
    if let Some(direction) = direction {
        scene.push_str(&direction.0);
    }
    let scene = scene.to_lowercase();

    let (in_the_scene, elsewhere) = cards
        .iter()
        .cloned()
        .partition(|card| names(&card.names).any(|name| is_named_in(&name, &scene)));
    World {
        in_the_scene,
        elsewhere,
    }
}

pub fn first_sentence(words: &CardWords) -> &str {
    let words = words.0.trim();
    let line = words.lines().next().unwrap_or(words);
    match line.find(". ") {
        Some(end) => &line[..=end],
        None => line,
    }
}

pub fn set_out(cards: Vec<Card>, cx: &mut Context<Stage>) -> Vec<CardOnStage> {
    cards.into_iter().map(|card| on_stage(card, cx)).collect()
}

pub fn gather(stage: &Stage, cx: &Context<Stage>) -> Vec<Card> {
    stage
        .cards
        .iter()
        .map(|card| Card {
            names: CardNames(card.names.0.read(cx).as_str().to_owned()),
            words: CardWords(card.words.0.read(cx).as_str().to_owned()),
            before: card.before.clone(),
        })
        .filter(|card| !card.names.0.trim().is_empty() || !card.words.0.trim().is_empty())
        .collect()
}

pub fn write_new_card(stage: &mut Stage, window: &mut Window, cx: &mut Context<Stage>) {
    let card = on_stage(
        Card {
            names: CardNames(String::new()),
            words: CardWords(String::new()),
            before: None,
        },
        cx,
    );
    window.focus(&card.names.0.focus_handle(cx), cx);
    stage.open_panel = Some(Panel::Card(card.id));
    stage.cards.push(card);
    cx.notify();
}

pub fn remember(stage: &mut Stage, cards: Vec<Card>, cx: &mut Context<Stage>) {
    for card in cards {
        let known = stage.cards.iter_mut().find(|known| {
            let known = CardNames(known.names.0.read(cx).as_str().to_owned());
            names(&known).any(|known| names(&card.names).any(|name| name == known))
        });
        match known {
            Some(known) => {
                known.before = Some(CardWords(known.words.0.read(cx).as_str().to_owned()));
                known
                    .words
                    .0
                    .update(cx, |words, cx| words.emplace(&card.words.0, cx));
            }
            None => {
                let card = on_stage(card, cx);
                stage.cards.push(card);
            }
        }
    }
    play_system::save(stage, cx);
    cx.notify();
}

pub fn put_back(stage: &mut Stage, id: CardId, cx: &mut Context<Stage>) {
    if let Some(card) = stage.cards.iter_mut().find(|card| card.id == id)
        && let Some(before) = card.before.take()
    {
        card.before = Some(CardWords(card.words.0.read(cx).as_str().to_owned()));
        card.words
            .0
            .update(cx, |words, cx| words.emplace(&before.0, cx));
        play_system::save(stage, cx);
        cx.notify();
    }
}

fn on_stage(card: Card, cx: &mut Context<Stage>) -> CardOnStage {
    CardOnStage {
        id: CardId(RandomState::new().build_hasher().finish()),
        names: NamesBox(shelf_system::writing(card.names.0, cx)),
        words: CardWordsBox(shelf_system::writing(card.words.0, cx)),
        before: card.before,
    }
}

fn names(names: &CardNames) -> impl Iterator<Item = String> {
    names
        .0
        .split(',')
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
}

fn is_named_in(name: &str, scene: &str) -> bool {
    scene.match_indices(name).any(|(start, _)| {
        let before = scene[..start].chars().next_back();
        let after = scene[start + name.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}
