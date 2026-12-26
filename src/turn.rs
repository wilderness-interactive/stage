use serde::{Deserialize, Serialize};

pub struct Turn {
    pub system_prompt: String,
    pub character: String,
    pub story: Vec<Message>,
    pub vibe: Option<String>,
    pub direction: Option<String>,
    pub roll: Option<Roll>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Message {
    pub speaker: Speaker,
    pub words: String,
    #[serde(default)]
    pub roll: Option<Roll>,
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

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Speaker {
    You,
    Character,
}
