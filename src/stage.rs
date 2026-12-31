use std::path::PathBuf;

use async_channel::Sender;
use gpui::{Entity, ScrollHandle};
use gpui_ce_elements::editable_text::EditableTextState;
use serde::{Deserialize, Serialize};

use crate::{
    card::EarlierCard,
    model_system::Order,
    picture_system::{PictureFileName, PictureShelf},
    stop_signal::StopSignal,
    story_file::{SavingOrder, ShelvedStory, StoryFileName},
    tokens::Percent,
    trouble::Trouble,
    turn::{DirectionWords, Message},
};

pub struct Stage {
    pub model: Option<Model>,
    pub story: StoryOnStage,
    pub shelf: Vec<ShelvedStory>,
    pub picture_shelf: Option<PictureShelf>,
    pub troubles: Vec<Trouble>,
    pub open_panel: Option<Panel>,
    pub story_scroll: ScrollHandle,
    pub orders: Sender<Order>,
    pub story_files: Sender<SavingOrder>,
    pub stop: StopSignal,
}

pub struct StoryOnStage {
    pub file_name: StoryFileName,
    pub character: CharacterBox,
    pub vibe: VibeBox,
    pub messages: Vec<Message>,
    pub you: YouBox,
    pub direction: Direction,
    pub luck: Luck,
    pub cards: Vec<CardOnStage>,
    pub picture: Option<PictureFileName>,
}

pub struct CharacterBox(pub Entity<EditableTextState>);

pub struct VibeBox(pub Entity<EditableTextState>);

pub struct YouBox(pub Entity<EditableTextState>);

pub struct DirectionBox(pub Entity<EditableTextState>);

pub struct NamesBox(pub Entity<EditableTextState>);

pub struct IntroductionBox(pub Entity<EditableTextState>);

pub struct CardWordsBox(pub Entity<EditableTextState>);

#[derive(Clone, Copy, PartialEq)]
pub struct CardId(pub u64);

pub struct CardOnStage {
    pub id: CardId,
    pub names: NamesBox,
    pub introduction: IntroductionBox,
    pub words: CardWordsBox,
    pub earlier: Vec<EarlierCard>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct LoadId(pub u64);

pub struct Model {
    pub load: LoadId,
    pub path: ModelPath,
    pub condition: ModelCondition,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ModelPath(pub PathBuf);

pub enum ModelCondition {
    Loading(Percent),
    Ready,
    Replying {
        direction_taken: Option<DirectionWords>,
    },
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
