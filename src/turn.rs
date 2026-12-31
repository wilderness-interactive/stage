use serde::{Deserialize, Serialize};

use crate::card::{Card, World};

#[derive(Clone, Serialize, Deserialize)]
pub struct Character(pub String);

#[derive(Clone, Serialize, Deserialize)]
pub struct Vibe(pub String);

#[derive(Clone, Serialize, Deserialize)]
pub struct DirectionWords(pub String);

#[derive(Clone, Serialize, Deserialize)]
pub struct YourWords(pub String);

#[derive(Clone, Serialize, Deserialize)]
pub struct CharacterWords(pub String);

pub struct Telling {
    pub character: Character,
    pub messages: Vec<Message>,
}

pub struct Memory {
    pub telling: Telling,
    pub cards: Vec<Card>,
}

pub struct Turn {
    pub telling: Telling,
    pub world: World,
    pub vibe: Option<Vibe>,
    pub direction: Option<DirectionWords>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "speaker")]
pub enum Message {
    You {
        words: YourWords,
        #[serde(default)]
        roll: Option<Roll>,
    },
    Character {
        words: CharacterWords,
    },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Roll {
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
}
