use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

use async_channel::Sender;
use gpui::{Entity, ScrollHandle};
use gpui_ce_elements::editable_text::EditableTextState;
use serde::{Deserialize, Serialize};

use crate::{
    model_error::{ModelError, TurnError},
    model_system::Order,
    story_file::{ShelvedStory, StoryNotOpened},
    turn::Message,
};

pub struct Stage {
    pub model: Option<Model>,
    pub shelf: Vec<ShelvedStory>,
    pub file_name: String,
    pub character: Entity<EditableTextState>,
    pub vibe: Entity<EditableTextState>,
    pub story: Vec<Message>,
    pub you: Entity<EditableTextState>,
    pub direction: Direction,
    pub luck: Luck,
    pub trouble: Option<Trouble>,
    pub open_panel: Option<Panel>,
    pub story_scroll: ScrollHandle,
    pub orders: Sender<Order>,
    pub story_files: Sender<ShelvedStory>,
    pub stop: Arc<AtomicBool>,
}

pub struct Model {
    pub path: PathBuf,
    pub condition: ModelCondition,
}

pub enum ModelCondition {
    Loading { percent: u8 },
    Ready,
    Replying { direction: Option<String> },
    LeavingStory,
    Failed,
}

pub struct Direction {
    pub words: Entity<EditableTextState>,
    pub padlock: Padlock,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Padlock {
    Unlocked,
    Locked,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub enum Luck {
    #[default]
    Off,
    On,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Panel {
    Character,
    Vibe,
    Stories,
}

pub enum Trouble {
    Model(ModelError),
    Turn(TurnError),
    FilePicker(String),
    ModelNotRemembered(std::io::Error),
    StoriesNotOpened(Vec<StoryNotOpened>),
    ShelfNotOpened(std::io::Error),
    StoryNotSaved(std::io::Error),
}
