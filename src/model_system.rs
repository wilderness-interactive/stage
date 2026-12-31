use std::{
    ffi::c_char,
    fs::File,
    hash::{BuildHasher, Hasher, RandomState},
    num::NonZeroU32,
    path::Path,
    pin::pin,
};

use async_channel::{Receiver, RecvError, SendError, Sender};
use encoding_rs::CoderResult;
use llama_cpp_2::{
    context::{LlamaContext, params::LlamaContextParams, session::LlamaStateSeqFlags},
    gguf::GgufContext,
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{
        LlamaModel,
        params::{LlamaModelParams, kv_overrides::ParamOverrideValue},
    },
    sampling::LlamaSampler,
    token::LlamaToken,
    vocab::LlamaVocab,
};

use tracing::subscriber::SetGlobalDefaultError;

use crate::{
    card::WrittenCards,
    llama_log,
    model_error::{ModelError, RememberingError, Stumble, TurnError},
    muse_prompt::{self, Heading, Mark, Part},
    stage::{LoadId, ModelPath},
    stop_signal::StopSignal,
    tokens::{Percent, Place, Tokens},
    turn::{CharacterWords, Memory, Turn},
};

const CONTEXT: Tokens = Tokens(65_536);
const READ_AT_ONCE: Tokens = Tokens(128); // 512 takes 385 MiB more of the graphics card
const KEPT_FOR_THE_REPLY: Tokens = Tokens(4_096);
const KEPT_FOR_REMEMBERING: Tokens = Tokens(12_288);

struct SequenceId(i32);
struct TopK(i32);
struct TopP(f32);
struct Temperature(f32);
struct FewestToPickFrom(usize);

const STORY: SequenceId = SequenceId(0);
const TOP_K: TopK = TopK(64);
const TOP_P: TopP = TopP(0.95);
const TEMPERATURE: Temperature = Temperature(1.0);
const FEWEST_TO_PICK_FROM: FewestToPickFrom = FewestToPickFrom(1);

pub enum Order {
    LoadModel { load: LoadId, path: ModelPath },
    TakeTurn(Turn),
    Remember(Memory),
}

pub enum News {
    LlamaLogNotStarted(SetGlobalDefaultError),
    Loading { load: LoadId, percent: Percent },
    ModelReady(LoadId),
    ModelFailed { load: LoadId, error: ModelError },
    Wrote(CharacterWords),
    ReplyFinished,
    TurnFailed(TurnError),
    Remembered(WrittenCards),
    StoppedRemembering,
    RememberingFailed(RememberingError),
}

enum Ending {
    Finished,
    SaidNothing,
    Stopped,
    RanOutOfRoom,
    NobodyListening,
}

enum Listener {
    StillHere,
    Gone,
}

pub struct WindowClosed;

impl From<RecvError> for WindowClosed {
    fn from(_: RecvError) -> Self {
        WindowClosed
    }
}

impl From<SendError<News>> for WindowClosed {
    fn from(_: SendError<News>) -> Self {
        WindowClosed
    }
}

pub fn run(
    orders: Receiver<Order>,
    news: Sender<News>,
    stop: StopSignal,
) -> Result<(), WindowClosed> {
    if let Err(error) = llama_log::start() {
        news.send_blocking(News::LlamaLogNotStarted(error))?;
    }

    let mut order = orders.recv_blocking()?;
    let backend = loop {
        match LlamaBackend::init() {
            Ok(backend) => break backend,
            Err(error) => news.send_blocking(match order {
                Order::LoadModel { load, .. } => News::ModelFailed {
                    load,
                    error: ModelError::LlamaDidNotStart(error),
                },
                Order::TakeTurn(_) => News::TurnFailed(TurnError::NoModelLoaded),
                Order::Remember(_) => News::RememberingFailed(RememberingError::NoModelLoaded),
            })?,
        }
        order = orders.recv_blocking()?;
    };

    loop {
        order = match order {
            Order::LoadModel { load, path } => {
                play_with_model(&backend, load, &path.0, &orders, &news, &stop)?
            }
            Order::TakeTurn(_) => {
                news.send_blocking(News::TurnFailed(TurnError::NoModelLoaded))?;
                orders.recv_blocking()?
            }
            Order::Remember(_) => {
                news.send_blocking(News::RememberingFailed(RememberingError::NoModelLoaded))?;
                orders.recv_blocking()?
            }
        };
    }
}

fn play_with_model(
    backend: &LlamaBackend,
    load: LoadId,
    path: &Path,
    orders: &Receiver<Order>,
    news: &Sender<News>,
    stop: &StopSignal,
) -> Result<Order, WindowClosed> {
    llama_log::take_errors();

    if let Err(error) = File::open(path) {
        let path = path.to_owned();
        let error = ModelError::FileNotOpened { path, error };
        news.send_blocking(News::ModelFailed { load, error })?;
        return Ok(orders.recv_blocking()?);
    }
    let Some(file) = GgufContext::from_file(path) else {
        let error = ModelError::NotAModel {
            path: path.to_owned(),
            llama_said: llama_log::take_errors(),
        };
        news.send_blocking(News::ModelFailed { load, error })?;
        return Ok(orders.recv_blocking()?);
    };
    let tokenizer = file.val_str(file.find_key("tokenizer.ggml.pre"));

    let loading_news = news.clone();
    let newer_orders = orders.clone();
    // Windows keeps a mapped file in memory after it has been copied to the graphics card
    let mut model_params = pin!(
        LlamaModelParams::default()
            .with_use_mmap(false)
            .with_progress_callback(move |progress| {
                let percent = Percent::of_the_way(progress);
                newer_orders.is_empty()
                    && !newer_orders.is_closed()
                    && loading_news
                        .send_blocking(News::Loading { load, percent })
                        .is_ok()
            })
    );
    if tokenizer == Some("inkling2") {
        // llama.cpp 0.1.161 has inkling2's word pattern under the name llama4
        let mut name = [0; 128];
        for (letter, byte) in name.iter_mut().zip(b"llama4") {
            *letter = *byte as c_char;
        }
        model_params
            .as_mut()
            .append_kv_override(c"tokenizer.ggml.pre", ParamOverrideValue::Str(name));
    }
    let model = match LlamaModel::load_from_file(backend, path, &model_params) {
        Ok(model) => model,
        Err(error) => {
            if orders.is_empty() {
                let error = ModelError::DidNotLoad {
                    path: path.to_owned(),
                    error,
                    llama_said: llama_log::take_errors(),
                };
                news.send_blocking(News::ModelFailed { load, error })?;
            }
            return Ok(orders.recv_blocking()?);
        }
    };

    let context_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(CONTEXT.0 as u32))
        .with_n_batch(READ_AT_ONCE.0 as u32)
        .with_n_ubatch(READ_AT_ONCE.0 as u32)
        .with_swa_full(false);
    let mut context = match model.new_context(backend, context_params) {
        Ok(context) => context,
        Err(error) => {
            let error = ModelError::NoRoomMadeForAStory {
                path: path.to_owned(),
                tokens: CONTEXT,
                error,
                llama_said: llama_log::take_errors(),
            };
            news.send_blocking(News::ModelFailed { load, error })?;
            return Ok(orders.recv_blocking()?);
        }
    };

    let vocab = model.vocab();
    let mut story_read = Vec::new();
    news.send_blocking(News::ModelReady(load))?;

    loop {
        let finished = match orders.recv_blocking()? {
            Order::LoadModel { load, path } => return Ok(Order::LoadModel { load, path }),
            Order::TakeTurn(turn) => {
                take_turn(&mut context, &vocab, &mut story_read, &turn, news, stop)
                    .unwrap_or_else(News::TurnFailed)
            }
            Order::Remember(memory) => {
                remember(&mut context, &vocab, &mut story_read, &memory, stop)
                    .unwrap_or_else(News::RememberingFailed)
            }
        };
        news.send_blocking(finished)?;
    }
}

fn take_turn(
    context: &mut LlamaContext,
    vocab: &LlamaVocab,
    story_read: &mut Vec<LlamaToken>,
    turn: &Turn,
    news: &Sender<News>,
    stop: &StopSignal,
) -> Result<News, TurnError> {
    let story = muse_prompt::write_story(vocab, &turn.telling);
    let after = muse_prompt::write_after_the_story(vocab, turn);

    let kept_free = KEPT_FOR_THE_REPLY.and(KEPT_FOR_REMEMBERING);
    if Tokens(story.len()).and(Tokens(after.len())).and(kept_free) > CONTEXT {
        return Err(TurnError::StoryIsFull {
            story: Tokens(story.len()),
            held: CONTEXT,
        });
    }

    let hear = |words| match news.send_blocking(News::Wrote(words)) {
        Ok(()) => Listener::StillHere,
        Err(_) => Listener::Gone,
    };
    match read_story_and_speak(context, vocab, story_read, &story, &after, stop, hear)
        .map_err(TurnError::Stumbled)?
    {
        Ending::Finished | Ending::Stopped | Ending::NobodyListening => Ok(News::ReplyFinished),
        Ending::SaidNothing => Err(TurnError::SaidNothing),
        Ending::RanOutOfRoom => Err(TurnError::RanOutOfRoom { held: CONTEXT }),
    }
}

fn remember(
    context: &mut LlamaContext,
    vocab: &LlamaVocab,
    story_read: &mut Vec<LlamaToken>,
    memory: &Memory,
    stop: &StopSignal,
) -> Result<News, RememberingError> {
    let story = muse_prompt::write_story(vocab, &memory.telling);
    let after = muse_prompt::write_memory_after_the_story(vocab, memory);

    if Tokens(story.len())
        .and(Tokens(after.len()))
        .and(KEPT_FOR_THE_REPLY)
        > CONTEXT
    {
        return Err(RememberingError::TooMuchToRead {
            story: Tokens(story.len()),
            cards: Tokens(after.len()),
            held: CONTEXT,
        });
    }

    let mut written = String::new();
    let hear = |words: CharacterWords| {
        written.push_str(&words.0);
        Listener::StillHere
    };
    match read_story_and_speak(context, vocab, story_read, &story, &after, stop, hear)
        .map_err(RememberingError::Stumbled)?
    {
        Ending::Finished => {
            let written = muse_prompt::read_cards(&written);
            if written.cards.is_empty() && written.not_understood.is_empty() {
                Err(RememberingError::WroteNoCards)
            } else {
                Ok(News::Remembered(written))
            }
        }
        Ending::SaidNothing => Err(RememberingError::WroteNoCards),
        Ending::Stopped | Ending::NobodyListening => Ok(News::StoppedRemembering),
        Ending::RanOutOfRoom => Err(RememberingError::RanOutOfRoom { held: CONTEXT }),
    }
}

fn read_story_and_speak(
    context: &mut LlamaContext,
    vocab: &LlamaVocab,
    story_read: &mut Vec<LlamaToken>,
    story: &[LlamaToken],
    after: &[LlamaToken],
    stop: &StopSignal,
    hear: impl FnMut(CharacterWords) -> Listener,
) -> Result<Ending, Stumble> {
    if !story.starts_with(story_read) {
        context.clear_kv_cache();
        story_read.clear();
    }

    for piece in story[story_read.len()..].chunks(READ_AT_ONCE.0) {
        if stop.is_raised() {
            return Ok(Ending::Stopped);
        }
        if let Err(stumble) = read(context, piece, Place::after(Tokens(story_read.len()))) {
            context.clear_kv_cache();
            story_read.clear();
            return Err(stumble);
        }
        story_read.extend_from_slice(piece);
    }

    let end_of_story = context
        .state_seq_get(STORY.0, LlamaStateSeqFlags::PARTIAL_ONLY)
        .map_err(Stumble::EndOfStoryNotKept)?;

    let spoken = speak(
        context,
        vocab,
        after,
        Place::after(Tokens(story_read.len())),
        stop,
        hear,
    );

    let returned = context
        .state_seq_set(&end_of_story, STORY.0)
        .map_err(Stumble::EndOfStoryNotReturnedTo)
        .and_then(|_| {
            context
                .kv_cache_seq_rm(STORY.0, Some(story_read.len() as u32), None)
                .map_err(Stumble::WhatCameAfterNotTakenOut)
        });
    if returned.is_err() || spoken.is_err() {
        context.clear_kv_cache();
        story_read.clear();
    }

    let spoken = spoken?;
    returned?;
    Ok(spoken)
}

fn speak(
    context: &mut LlamaContext,
    vocab: &LlamaVocab,
    after: &[LlamaToken],
    end_of_story: Place,
    stop: &StopSignal,
    mut hear: impl FnMut(CharacterWords) -> Listener,
) -> Result<Ending, Stumble> {
    let mut place = end_of_story;
    for piece in after.chunks(READ_AT_ONCE.0) {
        if stop.is_raised() {
            return Ok(Ending::Stopped);
        }
        read(context, piece, place)?;
        place = place.further_by(Tokens(piece.len()));
    }

    let mut sampler = LlamaSampler::chain_simple([
        LlamaSampler::top_k(TOP_K.0),
        LlamaSampler::top_p(TOP_P.0, FEWEST_TO_PICK_FROM.0),
        LlamaSampler::temp(TEMPERATURE.0),
        LlamaSampler::dist(RandomState::new().build_hasher().finish() as u32),
    ]);
    let mut letters = encoding_rs::UTF_8.new_decoder_without_bom_handling();
    let mut part = Part::Heading(Heading(String::new()));
    let mut spoke = false;

    while place.is_within(CONTEXT) {
        if stop.is_raised() {
            return Ok(Ending::Stopped);
        }
        let token = sampler.sample(context, -1);
        if vocab.is_eog(token) {
            return Ok(if spoke {
                Ending::Finished
            } else {
                Ending::SaidNothing
            });
        }

        let bytes = vocab.token_to_piece(token, true, None);
        let mut words = String::with_capacity(bytes.len() * 3 + 3);
        let (written, _, _) = letters.decode_to_string(&bytes, &mut words, false);
        if let CoderResult::OutputFull = written {
            return Err(Stumble::WordsDidNotFit { place });
        }
        match (&mut part, muse_prompt::mark(&words)) {
            (_, Some(Mark::Start)) => part = Part::Heading(Heading(String::new())),
            (Part::Heading(heading), Some(Mark::Message)) => {
                part = muse_prompt::part_under(heading);
            }
            (Part::Thinking | Part::Speaking, Some(Mark::Message))
            | (_, Some(Mark::EndOfMessage))
            | (Part::Thinking, None) => {}
            (Part::Heading(heading), None) => heading.0.push_str(&words),
            (Part::Speaking, None) => {
                spoke = true;
                if let Listener::Gone = hear(CharacterWords(words)) {
                    return Ok(Ending::NobodyListening);
                }
            }
        }

        read(context, &[token], place)?;
        place = place.further_by(Tokens(1));
    }

    Ok(Ending::RanOutOfRoom)
}

fn read(context: &mut LlamaContext, tokens: &[LlamaToken], start: Place) -> Result<(), Stumble> {
    let mut batch = LlamaBatch::new(tokens.len(), 1);
    for (index, token) in tokens.iter().enumerate() {
        let place = start.further_by(Tokens(index));
        let last = index + 1 == tokens.len();
        batch
            .add(*token, place.0 as i32, &[STORY.0], last)
            .map_err(|error| Stumble::TokenDidNotFit { place, error })?;
    }
    context
        .decode(&mut batch)
        .map_err(|error| Stumble::ReadingStopped {
            place: start,
            error,
            llama_said: llama_log::take_errors(),
        })
}
