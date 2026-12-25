use std::ops::Range;

use gpui::{
    Context, Entity, FontStyle, FontWeight, HighlightStyle, Hsla, SharedString, Stateful,
    StyledText, Window, actions, div, linear_color_stop, linear_gradient, prelude::*, px, rgb,
    rgb_to_hsla, rgba,
};
use gpui_ce_elements::editable_text::{EditableTextState, text_area, text_input};

use crate::{
    model_picker, play_system,
    stage::{Model, ModelCondition, Padlock, Panel, Stage, Trouble},
    story_file::StoryNotOpened,
    turn::{Message, Speaker},
};

const BACKGROUND: u32 = 0x1a1c1e;
const CHARACTER_BUBBLE: u32 = 0x000000d9;
const CHARACTER_WORDS: u32 = 0xf0f0f0e6;
const CHARACTER_ACTIONS: u32 = 0xb0d8fbff;
const YOUR_BUBBLE: u32 = 0xf0f0f0d9;
const YOUR_WORDS: u32 = 0x000000ff;
const YOUR_ACTIONS: u32 = 0x44729cff;
const QUIET: u32 = 0xf0f0f099;
const TERRACOTTA: u32 = 0xe2725bff;

const ICONS: &str = "Segoe MDL2 Assets";
const SEND: &str = "\u{E724}";
const STOP: &str = "\u{E71A}";
const LOCKED: &str = "\u{E72E}";
const UNLOCKED: &str = "\u{E785}";

actions!(stage, [Say]);

pub struct StageWindow {
    pub stage: Entity<Stage>,
}

impl Render for StageWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stage = self.stage.read(cx);

        let story = div()
            .id("story")
            .track_scroll(&stage.story_scroll)
            .flex_1()
            .w_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .w(px(768.0))
                    .pt(px(96.0))
                    .pb(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(stage.story.iter().map(bubble)),
            );

        let boxes = div()
            .w(px(768.0))
            .flex()
            .items_end()
            .gap(px(8.0))
            .child(self.you_box(stage, cx))
            .child(self.direction_box(stage, cx));

        let chips = div()
            .w(px(768.0))
            .flex()
            .gap(px(8.0))
            .child(self.model_chip(stage, cx))
            .child(self.panel_chip(stage, Panel::Character, "Character", &stage.character, cx))
            .child(self.panel_chip(stage, Panel::Vibe, "Vibe", &stage.vibe, cx));

        div()
            .key_context("Stage")
            .on_action(cx.listener(|window, _: &Say, _, cx| {
                window.stage.update(cx, play_system::take_turn);
            }))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .bg(rgb(BACKGROUND))
            .text_color(rgba(CHARACTER_WORDS))
            .text_size(px(14.0))
            .line_height(px(21.0))
            .child(story)
            .child(
                div()
                    .pb(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .children(stage.trouble.as_ref().map(trouble))
                    .children(stage.open_panel.map(|panel| open_panel(stage, panel)))
                    .child(boxes)
                    .child(chips),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(72.0))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(rgba(0x000000b3), 0.0),
                        linear_color_stop(rgba(0x00000000), 1.0),
                    )),
            )
    }
}

impl StageWindow {
    fn you_box(&self, stage: &Stage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let button = match &stage.model {
            Some(Model {
                condition: ModelCondition::Replying { .. },
                ..
            }) => {
                icon_button("stop", STOP, TERRACOTTA).on_click(cx.listener(|window, _, _, cx| {
                    window.stage.update(cx, |stage, _| play_system::stop(stage));
                }))
            }
            Some(Model {
                condition: ModelCondition::Ready,
                ..
            }) => icon_button("send", SEND, CHARACTER_WORDS).on_click(cx.listener(
                |window, _, _, cx| {
                    window.stage.update(cx, play_system::take_turn);
                },
            )),
            Some(Model {
                condition: ModelCondition::Loading { .. } | ModelCondition::Failed,
                ..
            })
            | None => icon_button("send", SEND, QUIET),
        };

        writing_box(px(456.0))
            .child(
                text_input("you")
                    .state(stage.you.downgrade())
                    .placeholder("You")
                    .placeholder_color(rgba(QUIET))
                    .caret_blink_interval_500ms()
                    .flex_1()
                    .min_h(px(21.0))
                    .max_h(px(168.0))
                    .whitespace_normal()
                    .overflow_y_scroll(),
            )
            .child(button)
    }

    fn direction_box(&self, stage: &Stage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (icon, color) = match stage.direction.padlock {
            Padlock::Unlocked => (UNLOCKED, QUIET),
            Padlock::Locked => (LOCKED, TERRACOTTA),
        };

        writing_box(px(304.0))
            .child(
                text_input("direction")
                    .state(stage.direction.words.downgrade())
                    .placeholder("Direction")
                    .placeholder_color(rgba(QUIET))
                    .caret_blink_interval_500ms()
                    .flex_1()
                    .min_h(px(21.0))
                    .max_h(px(168.0))
                    .whitespace_normal()
                    .overflow_y_scroll(),
            )
            .child(
                icon_button("padlock", icon, color).on_click(cx.listener(|window, _, _, cx| {
                    window.stage.update(cx, play_system::turn_padlock);
                })),
            )
    }

    fn model_chip(&self, stage: &Stage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (name, condition) = match &stage.model {
            Some(model) => {
                let file = model.path.file_stem().unwrap_or(model.path.as_os_str());
                let condition = match model.condition {
                    ModelCondition::Loading { percent } => Some(format!("loading {percent}%")),
                    ModelCondition::Failed => Some("not loaded".to_owned()),
                    ModelCondition::Ready | ModelCondition::Replying { .. } => None,
                };
                (file.to_string_lossy().into_owned(), condition)
            }
            None => ("Choose a model".to_owned(), None),
        };

        chip("model")
            .max_w(px(360.0))
            .child(div().truncate().child(name))
            .children(condition.map(|condition| {
                div()
                    .flex_shrink_0()
                    .text_color(rgba(TERRACOTTA))
                    .child(condition)
            }))
            .on_click(cx.listener(|window, _, _, cx| {
                window.stage.update(cx, model_picker::choose_model);
            }))
    }

    fn panel_chip(
        &self,
        stage: &Stage,
        panel: Panel,
        name: &'static str,
        words: &Entity<EditableTextState>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let words: SharedString = words.read(cx).as_str().trim().replace('\n', " ").into();

        chip(name)
            .w(px(192.0))
            .when(stage.open_panel == Some(panel), |chip| {
                chip.border_color(rgba(TERRACOTTA))
            })
            .child(div().font_weight(FontWeight::MEDIUM).child(name))
            .when(!words.is_empty(), |chip| {
                chip.child(div().truncate().text_color(rgba(QUIET)).child(words))
            })
            .on_click(cx.listener(move |stage_window, _, window, cx| {
                stage_window.stage.update(cx, |stage, cx| {
                    play_system::open_or_close(stage, panel, window, cx);
                });
            }))
    }
}

fn bubble(message: &Message) -> impl IntoElement + use<> {
    let (words, actions, bubble) = match message.speaker {
        Speaker::You => (YOUR_WORDS, YOUR_ACTIONS, YOUR_BUBBLE),
        Speaker::Character => (CHARACTER_WORDS, CHARACTER_ACTIONS, CHARACTER_BUBBLE),
    };

    div()
        .max_w(px(529.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(12.0))
        .bg(rgba(bubble))
        .text_color(rgba(words))
        .flex()
        .flex_col()
        .gap(px(7.0))
        .map(|bubble| match message.speaker {
            Speaker::You => bubble.self_end(),
            Speaker::Character => bubble.self_start(),
        })
        .children(
            message
                .words
                .split('\n')
                .filter(|paragraph| !paragraph.trim().is_empty())
                .map(|paragraph| words_and_actions(paragraph, rgb_to_hsla(rgba(actions)))),
        )
}

fn words_and_actions(paragraph: &str, color: Hsla) -> StyledText {
    let mut words = String::with_capacity(paragraph.len());
    let mut actions: Vec<(Range<usize>, HighlightStyle)> = Vec::new();

    for (place, piece) in paragraph.split('*').enumerate() {
        let start = words.len();
        words.push_str(piece);
        if place % 2 == 1 && !piece.is_empty() {
            actions.push((
                start..words.len(),
                HighlightStyle {
                    color: Some(color),
                    font_style: Some(FontStyle::Italic),
                    ..HighlightStyle::default()
                },
            ));
        }
    }

    StyledText::new(words).with_highlights(actions)
}

fn open_panel(stage: &Stage, panel: Panel) -> impl IntoElement + use<> {
    let (id, words, placeholder) = match panel {
        Panel::Character => ("character", &stage.character, "Who the character is"),
        Panel::Vibe => (
            "vibe",
            &stage.vibe,
            "How the character is, every turn, until you change it",
        ),
    };

    div()
        .w(px(768.0))
        .p(px(16.0))
        .rounded(px(12.0))
        .bg(rgba(CHARACTER_BUBBLE))
        .child(
            text_area(id)
                .state(words.downgrade())
                .placeholder(placeholder)
                .placeholder_color(rgba(QUIET))
                .caret_blink_interval_500ms()
                .w_full()
                .min_h(px(126.0))
                .max_h(px(336.0))
                .whitespace_normal()
                .overflow_y_scroll(),
        )
}

fn trouble(trouble: &Trouble) -> impl IntoElement + use<> {
    let words = match trouble {
        Trouble::Model(error) => error.to_string(),
        Trouble::Turn(error) => error.to_string(),
        Trouble::FilePicker(error) => format!("The file picker did not open: {error}"),
        Trouble::ModelNotRemembered(error) => {
            format!("The model will load, but its place was not remembered: {error}")
        }
        Trouble::StoryNotOpened(StoryNotOpened::NotRead(error)) => {
            format!("The saved story could not be read: {error}")
        }
        Trouble::StoryNotOpened(StoryNotOpened::SetAside { error, kept }) => format!(
            "The saved story did not open: {error}. It is kept at {}",
            kept.display()
        ),
        Trouble::StoryNotSaved(error) => format!("The story was not saved: {error}"),
    };

    div()
        .w(px(768.0))
        .px(px(16.0))
        .py(px(8.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(rgba(TERRACOTTA))
        .child(words)
}

fn writing_box(width: gpui::Pixels) -> gpui::Div {
    div()
        .w(width)
        .px(px(16.0))
        .py(px(12.0))
        .flex()
        .items_end()
        .gap(px(12.0))
        .rounded(px(23.0))
        .bg(rgba(CHARACTER_BUBBLE))
}

fn icon_button(id: &'static str, icon: &'static str, color: u32) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .cursor_pointer()
        .font_family(ICONS)
        .text_size(px(16.0))
        .text_color(rgba(color))
        .child(icon)
}

fn chip(id: &'static str) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(32.0))
        .px(px(12.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(rgba(0x00000000))
        .bg(rgba(CHARACTER_BUBBLE))
        .text_size(px(12.0))
        .line_height(px(18.0))
        .cursor_pointer()
}
