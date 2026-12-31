use std::ops::Range;

use gpui::{
    AnyElement, Context, ElementId, Entity, FontStyle, FontWeight, HighlightStyle, ObjectFit, Rgba,
    SharedString, Stateful, StyledText, Window, actions, div, img, linear_color_stop,
    linear_gradient, prelude::*, px, rgb_to_hsla, rgba,
};
use gpui_ce_elements::editable_text::{EditableTextState, text_area, text_input};

use crate::{
    card::CardWords,
    card_system, model_picker, picture_system, play_system, shelf_system,
    stage::{CardOnStage, Luck, Model, ModelCondition, Padlock, Panel, Stage},
    trouble::Trouble,
    turn::{Message, Roll},
};

#[derive(Clone, Copy)]
struct Color(u32); // red, green, blue, alpha

impl Color {
    fn paint(self) -> Rgba {
        rgba(self.0)
    }
}

const BACKGROUND: Color = Color(0x1a1c1eff);
const CHARACTER_BUBBLE: Color = Color(0x000000d9);
const CHARACTER_WORDS: Color = Color(0xf0f0f0e6);
const CHARACTER_ACTIONS: Color = Color(0xb0d8fbff);
const YOUR_BUBBLE: Color = Color(0xf0f0f0d9);
const YOUR_WORDS: Color = Color(0x000000ff);
const YOUR_ACTIONS: Color = Color(0x44729cff);
const QUIET: Color = Color(0xf0f0f099);
const TERRACOTTA: Color = Color(0xe2725bff);
const POINTED_AT: Color = Color(0xf0f0f01a);
const SHADOW: Color = Color(0x000000b3);
const DUSK: Color = Color(0x000000cc);
const CLEAR: Color = Color(0x00000000);

const ICONS: &str = "Segoe MDL2 Assets";
const SEND: &str = "\u{E724}";
const STOP: &str = "\u{E71A}";
const LOCKED: &str = "\u{E72E}";
const UNLOCKED: &str = "\u{E785}";

const DICE: &str = "Segoe UI Symbol";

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
            .child(self.panel_chip(stage, Panel::Character, "Character", &stage.character.0, cx))
            .child(self.panel_chip(stage, Panel::Vibe, "Vibe", &stage.vibe.0, cx))
            .child(self.shelf_chip(stage, Panel::World, "World", cx))
            .child(self.shelf_chip(stage, Panel::Pictures, "Picture", cx))
            .child(self.shelf_chip(stage, Panel::Stories, "Story", cx));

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
            .bg(BACKGROUND.paint())
            .text_color(CHARACTER_WORDS.paint())
            .text_size(px(14.0))
            .line_height(px(21.0))
            .children(stage.picture.as_ref().map(|picture| {
                img(stage.picture_shelf.path(picture))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .with_fallback(|| {
                        div()
                            .p(px(16.0))
                            .text_color(TERRACOTTA.paint())
                            .child("This story's picture could not be opened.")
                            .into_any_element()
                    })
            }))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .size_full()
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(CLEAR.paint(), 0.0),
                        linear_color_stop(DUSK.paint(), 1.0),
                    )),
            )
            .child(story)
            .child(
                div()
                    .pb(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .children(stage.troubles.iter().map(trouble))
                    .children(
                        stage
                            .open_panel
                            .map(|panel| self.open_panel(stage, panel, cx)),
                    )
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
                        linear_color_stop(SHADOW.paint(), 0.0),
                        linear_color_stop(CLEAR.paint(), 1.0),
                    )),
            )
    }
}

impl StageWindow {
    fn you_box(&self, stage: &Stage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let button = match &stage.model {
            Some(Model {
                condition: ModelCondition::Replying { .. } | ModelCondition::Remembering,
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
                condition:
                    ModelCondition::Loading(_) | ModelCondition::LeavingStory | ModelCondition::Failed,
                ..
            })
            | None => icon_button("send", SEND, QUIET),
        };

        let luck = match stage.luck {
            Luck::Off => QUIET,
            Luck::On => TERRACOTTA,
        };

        writing_box(px(456.0))
            .child(
                text_input(writing_id("you", stage))
                    .state(stage.you.0.downgrade())
                    .placeholder("You")
                    .placeholder_color(QUIET.paint())
                    .caret_blink_interval_500ms()
                    .flex_1()
                    .min_h(px(21.0))
                    .max_h(px(168.0))
                    .whitespace_normal()
                    .overflow_y_scroll(),
            )
            .child(
                icon_button("luck", die(Roll::Five), luck)
                    .font_family(DICE)
                    .text_size(px(20.0))
                    .on_click(cx.listener(|window, _, _, cx| {
                        window.stage.update(cx, play_system::turn_luck);
                    })),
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
                text_input(writing_id("direction", stage))
                    .state(stage.direction.words.0.downgrade())
                    .placeholder("Direction")
                    .placeholder_color(QUIET.paint())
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
                    ModelCondition::Loading(percent) => Some(format!("loading {}%", percent.0)),
                    ModelCondition::Failed => Some("not loaded".to_owned()),
                    ModelCondition::Ready
                    | ModelCondition::Replying { .. }
                    | ModelCondition::LeavingStory => None,
                    ModelCondition::Remembering => Some("remembering".to_owned()),
                };
                (file.to_string_lossy().into_owned(), condition)
            }
            None => ("Choose a model".to_owned(), None),
        };

        chip("model")
            .max_w(px(232.0))
            .child(div().truncate().child(name))
            .children(condition.map(|condition| {
                div()
                    .flex_shrink_0()
                    .text_color(TERRACOTTA.paint())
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
            .w(px(144.0))
            .when(stage.open_panel == Some(panel), |chip| {
                chip.border_color(TERRACOTTA.paint())
            })
            .child(div().font_weight(FontWeight::MEDIUM).child(name))
            .when(!words.is_empty(), |chip| {
                chip.child(div().truncate().text_color(QUIET.paint()).child(words))
            })
            .on_click(cx.listener(move |stage_window, _, window, cx| {
                stage_window.stage.update(cx, |stage, cx| {
                    play_system::open_or_close(stage, panel, window, cx);
                });
            }))
    }

    fn shelf_chip(
        &self,
        stage: &Stage,
        panel: Panel,
        name: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_open = match stage.open_panel {
            Some(Panel::Card(_)) => panel == Panel::World,
            open_panel => open_panel == Some(panel),
        };

        chip(name)
            .flex_shrink_0()
            .when(is_open, |chip| chip.border_color(TERRACOTTA.paint()))
            .child(div().font_weight(FontWeight::MEDIUM).child(name))
            .on_click(cx.listener(move |stage_window, _, window, cx| {
                stage_window.stage.update(cx, |stage, cx| {
                    play_system::open_or_close(stage, panel, window, cx);
                });
            }))
    }

    fn open_panel(&self, stage: &Stage, panel: Panel, cx: &Context<Self>) -> AnyElement {
        match panel {
            Panel::Character => writing_panel(
                writing_id("character", stage),
                &stage.character.0,
                "Who the character is",
            )
            .into_any_element(),
            Panel::Vibe => writing_panel(
                writing_id("vibe", stage),
                &stage.vibe.0,
                "How the character is, every turn, until you change it",
            )
            .into_any_element(),
            Panel::World => self.world(stage, cx).into_any_element(),
            Panel::Card(id) => match stage.cards.iter().find(|card| card.id == id) {
                Some(card) => self.card(card, cx).into_any_element(),
                None => self.world(stage, cx).into_any_element(),
            },
            Panel::Pictures => self.pictures(stage, cx).into_any_element(),
            Panel::Stories => self.shelf(stage, cx).into_any_element(),
        }
    }

    fn world(&self, stage: &Stage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let new_card = shelf_row("new card")
            .child(div().text_color(TERRACOTTA.paint()).child("New card"))
            .on_click(cx.listener(|stage_window, _, window, cx| {
                stage_window.stage.update(cx, |stage, cx| {
                    card_system::write_new_card(stage, window, cx);
                });
            }));
        let remember = match &stage.model {
            Some(Model {
                condition: ModelCondition::Ready,
                ..
            }) if !stage.story.is_empty() => Some(
                shelf_row("remember")
                    .child(
                        div()
                            .text_color(TERRACOTTA.paint())
                            .child("Remember this story"),
                    )
                    .child(quiet_line(
                        "Muse writes down what everybody now knows, for this story and the next",
                    ))
                    .on_click(cx.listener(|stage_window, _, _, cx| {
                        stage_window.stage.update(cx, play_system::remember_story);
                    })),
            ),
            Some(Model {
                condition: ModelCondition::Remembering,
                ..
            }) => Some(shelf_row("remember").child(quiet_line("Remembering this story"))),
            Some(_) | None => None,
        };
        let cards = stage.cards.iter().map(|card| {
            let id = card.id;
            let names = card.names.0.read(cx).as_str().trim().to_owned();
            let words = CardWords(card.words.0.read(cx).as_str().to_owned());

            shelf_row(("card", id.0))
                .child(div().truncate().child(names))
                .child(quiet_line(card_system::first_sentence(&words).to_owned()))
                .on_click(cx.listener(move |stage_window, _, window, cx| {
                    stage_window.stage.update(cx, |stage, cx| {
                        play_system::open_or_close(stage, Panel::Card(id), window, cx);
                    });
                }))
        });

        panel_list("world")
            .child(new_card)
            .children(remember)
            .children(cards)
    }

    fn card(&self, card: &CardOnStage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let id = card.id;
        let back = shelf_row("back to the world")
            .child(
                div()
                    .text_color(TERRACOTTA.paint())
                    .child("Back to the world"),
            )
            .on_click(cx.listener(|stage_window, _, window, cx| {
                stage_window.stage.update(cx, |stage, cx| {
                    play_system::open_or_close(stage, Panel::World, window, cx);
                });
            }));
        let before = card.before.as_ref().map(|before| {
            shelf_row("put back")
                .child(
                    div()
                        .text_color(TERRACOTTA.paint())
                        .child("Put back what it said before"),
                )
                .child(quiet_line(before.0.replace('\n', " ")))
                .on_click(cx.listener(move |stage_window, _, _, cx| {
                    stage_window
                        .stage
                        .update(cx, |stage, cx| card_system::put_back(stage, id, cx));
                }))
        });

        panel_list("card")
            .child(back)
            .child(
                div().px(px(12.0)).py(px(8.0)).child(
                    text_input(("names", id.0))
                        .state(card.names.0.downgrade())
                        .placeholder("Their name, and anything else they are called, with commas between")
                        .placeholder_color(QUIET.paint())
                        .caret_blink_interval_500ms()
                        .w_full()
                        .min_h(px(21.0)),
                ),
            )
            .child(
                div().px(px(12.0)).py(px(8.0)).child(
                    text_area(("words", id.0))
                        .state(card.words.0.downgrade())
                        .placeholder("Say who they are in the first sentence. Muse always sees that one. The rest is for when they turn up.")
                        .placeholder_color(QUIET.paint())
                        .caret_blink_interval_500ms()
                        .w_full()
                        .min_h(px(105.0))
                        .max_h(px(210.0))
                        .whitespace_normal()
                        .overflow_y_scroll(),
                ),
            )
            .children(before)
    }

    fn pictures(&self, stage: &Stage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let add = picture_tile("add a picture")
            .child(div().text_color(TERRACOTTA.paint()).child("Add a picture"))
            .on_click(cx.listener(|stage_window, _, _, cx| {
                stage_window
                    .stage
                    .update(cx, |_, cx| picture_system::add_picture(cx));
            }));
        let none = picture_tile("no picture")
            .when(stage.picture.is_none(), |tile| {
                tile.border_color(TERRACOTTA.paint())
            })
            .child("No picture")
            .on_click(cx.listener(|stage_window, _, _, cx| {
                stage_window
                    .stage
                    .update(cx, |stage, cx| picture_system::hang(stage, None, cx));
            }));
        let pictures = stage.picture_shelf.pictures.iter().map(|picture| {
            let chosen = picture.clone();
            picture_tile(picture.0.clone())
                .when(stage.picture.as_ref() == Some(picture), |tile| {
                    tile.border_color(TERRACOTTA.paint())
                })
                .child(
                    img(stage.picture_shelf.path(picture))
                        .size_full()
                        .rounded(px(7.0))
                        .object_fit(ObjectFit::Cover),
                )
                .on_click(cx.listener(move |stage_window, _, _, cx| {
                    stage_window.stage.update(cx, |stage, cx| {
                        picture_system::hang(stage, Some(chosen.clone()), cx);
                    });
                }))
        });

        div()
            .id("pictures")
            .w(px(768.0))
            .max_h(px(336.0))
            .p(px(16.0))
            .rounded(px(12.0))
            .bg(CHARACTER_BUBBLE.paint())
            .overflow_y_scroll()
            .flex()
            .flex_wrap()
            .gap(px(12.0))
            .child(add)
            .child(none)
            .children(pictures)
    }

    fn shelf(&self, stage: &Stage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let new_story = shelf_row("new story")
            .child(div().text_color(TERRACOTTA.paint()).child("New story"))
            .on_click(cx.listener(|stage_window, _, window, cx| {
                stage_window.stage.update(cx, |stage, cx| {
                    shelf_system::start_new_story(stage, window, cx);
                });
            }));

        let stories = stage.shelf.iter().map(|shelved| {
            let character = shelved.story.character.0.trim().replace('\n', " ");
            let last_words = match shelved.story.story.last() {
                Some(Message::You { words, .. }) => words.0.replace('*', "").replace('\n', " "),
                Some(Message::Character { words }) => words.0.replace('*', "").replace('\n', " "),
                None => shelved.story.you.0.replace('\n', " "),
            };
            let file_name = shelved.file_name.clone();

            shelf_row(shelved.file_name.0.clone())
                .child(div().truncate().child(character))
                .child(quiet_line(last_words))
                .on_click(cx.listener(move |stage_window, _, window, cx| {
                    stage_window.stage.update(cx, |stage, cx| {
                        shelf_system::open_story(stage, &file_name, window, cx);
                    });
                }))
        });

        panel_list("shelf").child(new_story).children(stories)
    }
}

fn panel_list(id: &'static str) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(768.0))
        .max_h(px(378.0))
        .p(px(8.0))
        .rounded(px(12.0))
        .bg(CHARACTER_BUBBLE.paint())
        .overflow_y_scroll()
        .flex()
        .flex_col()
}

fn quiet_line(words: impl Into<SharedString>) -> gpui::Div {
    div()
        .truncate()
        .text_size(px(12.0))
        .text_color(QUIET.paint())
        .child(words.into())
}

fn picture_tile(id: impl Into<ElementId>) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(137.0))
        .h(px(86.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .border_1()
        .border_color(POINTED_AT.paint())
        .overflow_hidden()
        .cursor_pointer()
}

fn shelf_row(id: impl Into<ElementId>) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .cursor_pointer()
        .hover(|row| row.bg(POINTED_AT.paint()))
}

fn writing_panel(
    id: SharedString,
    words: &Entity<EditableTextState>,
    placeholder: &'static str,
) -> impl IntoElement + use<> {
    div()
        .w(px(768.0))
        .p(px(16.0))
        .rounded(px(12.0))
        .bg(CHARACTER_BUBBLE.paint())
        .child(
            text_area(id)
                .state(words.downgrade())
                .placeholder(placeholder)
                .placeholder_color(QUIET.paint())
                .caret_blink_interval_500ms()
                .w_full()
                .min_h(px(126.0))
                .max_h(px(336.0))
                .whitespace_normal()
                .overflow_y_scroll(),
        )
}

fn writing_id(name: &str, stage: &Stage) -> SharedString {
    format!("{name} {}", stage.file_name.0).into()
}

fn bubble(message: &Message) -> impl IntoElement + use<> {
    match message {
        Message::You { words, roll } => empty_bubble()
            .self_end()
            .bg(YOUR_BUBBLE.paint())
            .text_color(YOUR_WORDS.paint())
            .children(
                paragraphs(&words.0).map(|paragraph| words_and_actions(paragraph, YOUR_ACTIONS)),
            )
            .children(roll.map(|roll| {
                div()
                    .self_end()
                    .h(px(21.0))
                    .font_family(DICE)
                    .text_size(px(20.0))
                    .text_color(YOUR_ACTIONS.paint())
                    .child(die(roll))
            })),
        Message::Character { words } => {
            let has_speech = words.0.contains(['"', '\u{201C}']);
            empty_bubble()
                .self_start()
                .bg(CHARACTER_BUBBLE.paint())
                .text_color(CHARACTER_WORDS.paint())
                .children(paragraphs(&words.0).map(|paragraph| {
                    if has_speech {
                        speech_and_narration(paragraph, CHARACTER_ACTIONS)
                    } else {
                        words_and_actions(paragraph, CHARACTER_ACTIONS)
                    }
                }))
        }
    }
}

fn empty_bubble() -> gpui::Div {
    div()
        .max_w(px(529.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(12.0))
        .flex()
        .flex_col()
        .gap(px(7.0))
}

fn paragraphs(words: &str) -> impl Iterator<Item = &str> {
    words
        .split('\n')
        .filter(|paragraph| !paragraph.trim().is_empty())
}

fn die(roll: Roll) -> &'static str {
    match roll {
        Roll::One => "\u{2680}",
        Roll::Two => "\u{2681}",
        Roll::Three => "\u{2682}",
        Roll::Four => "\u{2683}",
        Roll::Five => "\u{2684}",
        Roll::Six => "\u{2685}",
    }
}

fn speech_and_narration(paragraph: &str, color: Color) -> StyledText {
    let mut words = String::with_capacity(paragraph.len());
    let mut narration: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    let mut narration_from = Some(0);

    for letter in paragraph.chars().filter(|letter| *letter != '*') {
        match (letter, narration_from) {
            ('"' | '\u{201C}', Some(start)) => {
                narration.push((start..words.len(), narrated(color)));
                narration_from = None;
                words.push(letter);
            }
            ('"' | '\u{201D}', None) => {
                words.push(letter);
                narration_from = Some(words.len());
            }
            (letter, _) => words.push(letter),
        }
    }
    if let Some(start) = narration_from {
        narration.push((start..words.len(), narrated(color)));
    }
    narration.retain(|(place, _)| !place.is_empty());

    StyledText::new(words).with_highlights(narration)
}

fn narrated(color: Color) -> HighlightStyle {
    HighlightStyle {
        color: Some(rgb_to_hsla(color.paint())),
        font_style: Some(FontStyle::Italic),
        ..HighlightStyle::default()
    }
}

fn words_and_actions(paragraph: &str, color: Color) -> StyledText {
    let mut words = String::with_capacity(paragraph.len());
    let mut actions: Vec<(Range<usize>, HighlightStyle)> = Vec::new();

    for (place, piece) in paragraph.split('*').enumerate() {
        let start = words.len();
        words.push_str(piece);
        if place % 2 == 1 && !piece.is_empty() {
            actions.push((start..words.len(), narrated(color)));
        }
    }

    StyledText::new(words).with_highlights(actions)
}

fn trouble(trouble: &Trouble) -> impl IntoElement + use<> {
    div()
        .w(px(768.0))
        .px(px(16.0))
        .py(px(8.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(TERRACOTTA.paint())
        .child(trouble.to_string())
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
        .bg(CHARACTER_BUBBLE.paint())
}

fn icon_button(id: &'static str, icon: &'static str, color: Color) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .cursor_pointer()
        .h(px(21.0))
        .flex()
        .items_center()
        .font_family(ICONS)
        .text_size(px(16.0))
        .text_color(color.paint())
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
        .border_color(CLEAR.paint())
        .bg(CHARACTER_BUBBLE.paint())
        .text_size(px(12.0))
        .line_height(px(18.0))
        .cursor_pointer()
}
