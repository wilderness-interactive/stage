use std::hash::{BuildHasher, Hasher, RandomState};

use gpui::{Context, Focusable, Window};

use crate::{
    card::{Card, CardName, CardWords, EarlierCard, Introduction, World},
    play_system, shelf_system,
    stage::{CardId, CardOnStage, CardWordsBox, IntroductionBox, NamesBox, Panel, Stage},
    turn::{Character, DirectionWords, Message},
};

const MESSAGES_IN_A_SCENE: usize = 4;

pub fn world(
    cards: Vec<Card>,
    character: &Character,
    story: &[Message],
    direction: Option<&DirectionWords>,
) -> World {
    let mut scene = character.0.clone();
    for message in story.iter().rev().take(MESSAGES_IN_A_SCENE) {
        scene.push('\n');
        match message {
            Message::You { words, .. } => scene.push_str(&words.0),
            Message::Character { words } => scene.push_str(&words.0),
        }
    }
    if let Some(direction) = direction {
        scene.push('\n');
        scene.push_str(&direction.0);
    }
    let scene = scene.to_lowercase();

    let (in_the_scene, elsewhere) = cards
        .into_iter()
        .filter(|card| !card.names.is_empty())
        .partition(|card| card.names.iter().any(|name| is_named_in(name, &scene)));
    World {
        in_the_scene,
        elsewhere,
    }
}

pub fn put_on_stage(card: Card, cx: &mut Context<Stage>) -> CardOnStage {
    CardOnStage {
        id: CardId(RandomState::new().build_hasher().finish()),
        names: NamesBox(shelf_system::writing(names_in_a_line(&card.names), cx)),
        introduction: IntroductionBox(shelf_system::writing(card.introduction.0, cx)),
        words: CardWordsBox(shelf_system::writing(card.words.0, cx)),
        earlier: card.earlier,
    }
}

pub fn take_off(card: &CardOnStage, cx: &Context<Stage>) -> Card {
    Card {
        names: names_from_a_line(card.names.0.read(cx).as_str()),
        introduction: Introduction(card.introduction.0.read(cx).as_str().to_owned()),
        words: CardWords(card.words.0.read(cx).as_str().to_owned()),
        earlier: card.earlier.clone(),
    }
}

pub fn has_nothing_on_it(card: &Card) -> bool {
    card.names.is_empty()
        && card.introduction.0.trim().is_empty()
        && card.words.0.trim().is_empty()
        && card.earlier.is_empty()
}

pub fn write_new_card(stage: &mut Stage, window: &mut Window, cx: &mut Context<Stage>) {
    let blank = Card {
        names: Vec::new(),
        introduction: Introduction(String::new()),
        words: CardWords(String::new()),
        earlier: Vec::new(),
    };
    let card = put_on_stage(blank, cx);
    window.focus(&card.names.0.focus_handle(cx), cx);
    stage.open_panel = Some(Panel::Card(card.id));
    stage.story.cards.push(card);
    cx.notify();
}

pub fn remember(stage: &mut Stage, cards: Vec<Card>, cx: &mut Context<Stage>) {
    for new in cards {
        let known = stage.story.cards.iter_mut().find_map(|known| {
            let old = take_off(known, cx);
            let is_the_same = old
                .names
                .iter()
                .any(|old| new.names.iter().any(|new| is_same_name(old, new)));
            is_the_same.then_some((known, old))
        });
        match known {
            Some((known, old)) => bring_up_to_date(known, old, new, cx),
            None => {
                let card = put_on_stage(new, cx);
                stage.story.cards.push(card);
            }
        }
    }
    play_system::save(stage, cx);
    cx.notify();
}

pub fn put_back_earlier(stage: &mut Stage, id: CardId, cx: &mut Context<Stage>) {
    let Some(card) = stage.story.cards.iter_mut().find(|card| card.id == id) else {
        return;
    };
    let Some(earlier) = card.earlier.pop() else {
        return;
    };

    let now = take_off(card, cx);
    card.earlier.insert(
        0,
        EarlierCard {
            introduction: now.introduction,
            words: now.words,
        },
    );
    write_on_card(card, &earlier.introduction, &earlier.words, cx);
    play_system::save(stage, cx);
    cx.notify();
}

fn bring_up_to_date(known: &mut CardOnStage, old: Card, new: Card, cx: &mut Context<Stage>) {
    let mut names = old.names.clone();
    for name in new.names {
        if !names.iter().any(|known| is_same_name(known, &name)) {
            names.push(name);
        }
    }
    if names.len() > old.names.len() {
        let line = names_in_a_line(&names);
        known
            .names
            .0
            .update(cx, |names, cx| names.emplace(&line, cx));
    }

    if new.introduction != old.introduction || new.words != old.words {
        known.earlier.push(EarlierCard {
            introduction: old.introduction,
            words: old.words,
        });
        write_on_card(known, &new.introduction, &new.words, cx);
    }
}

fn write_on_card(
    card: &CardOnStage,
    introduction: &Introduction,
    words: &CardWords,
    cx: &mut Context<Stage>,
) {
    card.introduction
        .0
        .update(cx, |line, cx| line.emplace(&introduction.0, cx));
    card.words
        .0
        .update(cx, |page, cx| page.emplace(&words.0, cx));
}

pub fn names_in_a_line(names: &[CardName]) -> String {
    names
        .iter()
        .map(|name| name.0.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn names_from_a_line(line: &str) -> Vec<CardName> {
    line.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| CardName(name.to_owned()))
        .collect()
}

fn is_same_name(a: &CardName, b: &CardName) -> bool {
    a.0.to_lowercase() == b.0.to_lowercase()
}

fn is_named_in(name: &CardName, scene: &str) -> bool {
    let name = name.0.to_lowercase();
    scene.match_indices(&name).any(|(start, _)| {
        let before = scene[..start].chars().next_back();
        let after = scene[start + name.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}
