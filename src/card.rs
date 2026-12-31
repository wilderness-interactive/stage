use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub names: Vec<CardName>,
    pub introduction: Introduction,
    pub words: CardWords,
    #[serde(default)]
    pub earlier: Vec<EarlierCard>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EarlierCard {
    pub introduction: Introduction,
    pub words: CardWords,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CardName(pub String);

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Introduction(pub String);

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct CardWords(pub String);

pub struct WrittenCards {
    pub cards: Vec<Card>,
    pub not_understood: Vec<CardNotUnderstood>,
}

pub struct CardNotUnderstood(pub String); // its first line

pub struct World {
    pub in_the_scene: Vec<Card>,
    pub elsewhere: Vec<Card>,
}
