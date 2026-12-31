use crate::{
    card::{Card, CardWords, Introduction},
    card_system,
    picture_system::PictureFileName,
    stage::{Luck, Padlock},
    story_file::{self, ShelvedStory, Story},
    turn::{Character, CharacterWords, DirectionWords, Message, Vibe, YourWords},
};

pub const PICTURE: &[u8] = include_bytes!("../pictures/lighthouse.jpg");

const CHARACTER: &str = r#"Morwenna keeps the lighthouse alone. She is sixty, blunt, and has work to do. She has kept it twenty-six years, since the last keeper walked into the sea, and she does not talk about why."#;

const VIBE: &str = r#"Wary. She does not know him and does not like strangers near the lamp."#;

const OPENING: &str = r#"*The pier was longer than it had looked from the road, and by the time the last of the daylight had gone out of the water there was only the wind on it, and the slow white arm of the lamp going round overhead.*

*A door stood open at the foot of the tower. A woman was sitting on the step with a wrench across her knees and a rag in her hand, and she had plainly been watching for some time.*

"Ferry's gone," *she said.* "There's not another till Thursday. So you'd best have a good reason.""#;

pub fn write_first_story(picture: Option<PictureFileName>) -> ShelvedStory {
    ShelvedStory {
        file_name: story_file::new_file_name(),
        story: Story {
            character: Character(CHARACTER.to_owned()),
            vibe: Vibe(VIBE.to_owned()),
            messages: vec![Message::Character {
                words: CharacterWords(OPENING.to_owned()),
            }],
            you: YourWords(String::new()),
            direction: DirectionWords(String::new()),
            padlock: Padlock::Unlocked,
            luck: Luck::Off,
            cards: cards(),
            picture,
        },
    }
}

fn cards() -> Vec<Card> {
    vec![
        card(
            r#"Jabez Rowe, the last keeper, the old keeper"#,
            r#"Jabez Rowe kept the light before Morwenna, and one night in January twenty-six years ago he walked down the pier and into the sea with his boots on."#,
            r#"His chair is still in the lamp room, facing the wrong way. She has never moved it. Every other lamp-room chair on this coast faces the sea."#,
        ),
        card(
            r#"The lamp"#,
            r#"The lamp has not gone out since Morwenna came."#,
            r#"It burns paraffin, and the lens turns on a bath of mercury with a sound like somebody breathing in. She winds it every four hours, all night. She talks to it when she thinks she is alone."#,
        ),
        card(
            r#"The logbook, the book"#,
            r#"The logbook has a line for every ship and every night, all in Morwenna's square hand."#,
            r#"One page is cut out, very neatly. She will say it was damp."#,
        ),
        card(
            r#"Pasco, the ferryman"#,
            r#"Pasco runs the ferry, on Mondays and Thursdays, weather permitting."#,
            r#"He brings Morwenna her paraffin, her flour and the news, and has asked her to marry him every spring for nineteen years. He does not land after dark, and will not say why."#,
        ),
    ]
}

fn card(names: &str, introduction: &str, words: &str) -> Card {
    Card {
        names: card_system::names_from_a_line(names),
        introduction: Introduction(introduction.to_owned()),
        words: CardWords(words.to_owned()),
        earlier: Vec::new(),
    }
}
