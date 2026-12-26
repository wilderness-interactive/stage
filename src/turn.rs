use serde::{Deserialize, Serialize};

pub struct SystemPrompt(pub &'static str);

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

pub struct Turn {
    pub system_prompt: SystemPrompt,
    pub character: Character,
    pub story: Vec<Message>,
    pub vibe: Option<Vibe>,
    pub direction: Option<DirectionWords>,
    pub roll: Option<Roll>,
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
