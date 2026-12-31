use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Card {
    pub names: CardNames,
    pub words: CardWords,
    #[serde(default)]
    pub before: Option<CardWords>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CardNames(pub String); // "Dennis, the man on the ladder"

#[derive(Clone, Serialize, Deserialize)]
pub struct CardWords(pub String);

pub struct World {
    pub in_the_scene: Vec<Card>,
    pub elsewhere: Vec<Card>,
}
