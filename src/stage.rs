use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

use async_channel::Sender;
use gpui::{Entity, ScrollHandle};
use gpui_ce_elements::editable_text::EditableTextState;
use serde::{Deserialize, Serialize};

use crate::{
    card::CardWords,
    model_system::Order,
    picture_system::{PictureFileName, PictureShelf},
    story_file::{ShelvedStory, StoryFileName},
    tokens::Percent,
    trouble::Trouble,
    turn::{DirectionWords, Message},
};

pub struct Stage {
    pub model: Option<Model>,
    pub shelf: Vec<ShelvedStory>,
    pub file_name: StoryFileName,
    pub character: CharacterBox,
    pub vibe: VibeBox,
    pub story: Vec<Message>,
    pub you: YouBox,
    pub direction: Direction,
    pub luck: Luck,
    pub cards: Vec<CardOnStage>,
    pub picture: Option<PictureFileName>,
    pub picture_shelf: PictureShelf,
    pub troubles: Vec<Trouble>,
    pub open_panel: Option<Panel>,
    pub story_scroll: ScrollHandle,
    pub orders: Sender<Order>,
    pub story_files: Sender<ShelvedStory>,
    pub stop: Arc<AtomicBool>,
}

pub struct CharacterBox(pub Entity<EditableTextState>);

pub struct VibeBox(pub Entity<EditableTextState>);

pub struct YouBox(pub Entity<EditableTextState>);

pub struct DirectionBox(pub Entity<EditableTextState>);

pub struct NamesBox(pub Entity<EditableTextState>);

pub struct CardWordsBox(pub Entity<EditableTextState>);

#[derive(Clone, Copy, PartialEq)]
pub struct CardId(pub u64);

pub struct CardOnStage {
    pub id: CardId,
    pub names: NamesBox,
    pub words: CardWordsBox,
    pub before: Option<CardWords>,
}

pub struct Model {
    pub path: PathBuf,
    pub condition: ModelCondition,
}

pub enum ModelCondition {
    Loading(Percent),
    Ready,
    Replying { direction: Option<DirectionWords> },
    Remembering,
    LeavingStory,
    Failed,
}

pub struct Direction {
    pub words: DirectionBox,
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
    World,
    Card(CardId),
    Pictures,
    Stories,
}
