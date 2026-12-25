use serde::{Deserialize, Serialize};

pub struct Turn {
    pub system_prompt: String,
    pub character: String,
    pub story: Vec<Message>,
    pub vibe: Option<String>,
    pub direction: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Message {
    pub speaker: Speaker,
    pub words: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Speaker {
    You,
    Character,
}
