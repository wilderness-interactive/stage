use std::{
    ffi::c_char,
    hash::{BuildHasher, Hasher, RandomState},
    num::NonZeroU32,
    path::{Path, PathBuf},
    pin::pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use async_channel::{Receiver, RecvError, SendError, Sender};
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

use crate::{
    llama_log,
    model_error::{ModelError, TurnError},
    muse_prompt::{self, Part},
    turn::Turn,
};

const CONTEXT: usize = 65_536; // tokens
const READ_AT_ONCE: usize = 512; // tokens
const KEPT_FOR_THE_REPLY: usize = 4_096; // tokens
const STORY: i32 = 0;

pub enum Order {
    LoadModel(PathBuf),
    TakeTurn(Turn),
}

pub enum News {
    Loading { percent: u8 },
    ModelReady,
    ModelFailed(ModelError),
    Wrote(String),
    ReplyFinished,
    TurnFailed(TurnError),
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
    stop: Arc<AtomicBool>,
) -> Result<(), WindowClosed> {
    if let Err(error) = llama_log::start() {
        news.send_blocking(News::ModelFailed(ModelError::LogDidNotStart(error)))?;
    }
    let backend = match LlamaBackend::init() {
        Ok(backend) => backend,
        Err(error) => {
            news.send_blocking(News::ModelFailed(ModelError::LlamaDidNotStart(error)))?;
            return Ok(());
        }
    };

    let mut order = orders.recv_blocking()?;
    loop {
        order = match order {
            Order::LoadModel(path) => play_with_model(&backend, &path, &orders, &news, &stop)?,
            Order::TakeTurn(_) => orders.recv_blocking()?,
        };
    }
}

fn play_with_model(
    backend: &LlamaBackend,
    path: &Path,
    orders: &Receiver<Order>,
    news: &Sender<News>,
    stop: &AtomicBool,
) -> Result<Order, WindowClosed> {
    llama_log::take_errors();

    let Some(file) = GgufContext::from_file(path) else {
        news.send_blocking(News::ModelFailed(ModelError::NotAModel(path.to_owned())))?;
        return Ok(orders.recv_blocking()?);
    };
    let tokenizer = file.val_str(file.find_key("tokenizer.ggml.pre"));

    let loading_news = news.clone();
    let mut model_params = pin!(LlamaModelParams::default().with_progress_callback(
        move |progress| {
            let percent = (progress * 100.0) as u8;
            loading_news
                .send_blocking(News::Loading { percent })
                .is_ok()
        }
    ));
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
    let Ok(model) = LlamaModel::load_from_file(backend, path, &model_params) else {
        news.send_blocking(News::ModelFailed(ModelError::DidNotLoad {
            path: path.to_owned(),
            llama_said: llama_log::take_errors(),
        }))?;
        return Ok(orders.recv_blocking()?);
    };

    let context_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(CONTEXT as u32))
        .with_n_batch(READ_AT_ONCE as u32)
        .with_n_ubatch(READ_AT_ONCE as u32)
        .with_swa_full(false);
    let Ok(mut context) = model.new_context(backend, context_params) else {
        news.send_blocking(News::ModelFailed(ModelError::NoMemoryForAStory {
            path: path.to_owned(),
            tokens: CONTEXT,
            llama_said: llama_log::take_errors(),
        }))?;
        return Ok(orders.recv_blocking()?);
    };

    let vocab = model.vocab();
    let mut story_read = Vec::new();
    news.send_blocking(News::ModelReady)?;

    loop {
        let turn = match orders.recv_blocking()? {
            Order::LoadModel(path) => return Ok(Order::LoadModel(path)),
            Order::TakeTurn(turn) => turn,
        };

        match take_turn(&mut context, &vocab, &mut story_read, &turn, news, stop) {
            Ok(()) => news.send_blocking(News::ReplyFinished)?,
            Err(error) => {
                context.clear_kv_cache();
                story_read.clear();
                news.send_blocking(News::TurnFailed(error))?;
            }
        }
    }
}

fn take_turn(
    context: &mut LlamaContext,
    vocab: &LlamaVocab,
    story_read: &mut Vec<LlamaToken>,
    turn: &Turn,
    news: &Sender<News>,
    stop: &AtomicBool,
) -> Result<(), TurnError> {
    let story = muse_prompt::write_story(vocab, turn);
    let vibe_direction_and_opening = muse_prompt::write_vibe_direction_and_opening(vocab, turn);

    if story.len() + vibe_direction_and_opening.len() + KEPT_FOR_THE_REPLY > CONTEXT {
        return Err(TurnError::StoryTooLong {
            story: story.len(),
            held: CONTEXT,
            kept_for_the_reply: KEPT_FOR_THE_REPLY,
        });
    }

    if !story.starts_with(story_read) {
        context.clear_kv_cache();
        story_read.clear();
    }

    for piece in story[story_read.len()..].chunks(READ_AT_ONCE) {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        read(context, piece, story_read.len())?;
        story_read.extend_from_slice(piece);
    }

    let end_of_story = context
        .state_seq_get(STORY, LlamaStateSeqFlags::PARTIAL_ONLY)
        .map_err(TurnError::EndOfStoryNotKept)?;

    let reply = write_reply(
        context,
        vocab,
        &vibe_direction_and_opening,
        story_read.len(),
        news,
        stop,
    );

    context
        .state_seq_set(&end_of_story, STORY)
        .map_err(TurnError::EndOfStoryNotReturnedTo)?;
    context
        .kv_cache_seq_rm(STORY, Some(story_read.len() as u32), None)
        .map_err(TurnError::VibeAndDirectionNotTakenOut)?;

    reply
}

fn write_reply(
    context: &mut LlamaContext,
    vocab: &LlamaVocab,
    vibe_direction_and_opening: &[LlamaToken],
    end_of_story: usize,
    news: &Sender<News>,
    stop: &AtomicBool,
) -> Result<(), TurnError> {
    let mut position = end_of_story;
    for piece in vibe_direction_and_opening.chunks(READ_AT_ONCE) {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        read(context, piece, position)?;
        position += piece.len();
    }

    let mut sampler = LlamaSampler::chain_simple([
        LlamaSampler::top_k(64),
        LlamaSampler::top_p(0.95, 1),
        LlamaSampler::temp(1.0),
        LlamaSampler::dist(RandomState::new().build_hasher().finish() as u32),
    ]);
    let mut letters = encoding_rs::UTF_8.new_decoder_without_bom_handling();
    let mut part = Part::Heading(String::new());
    let mut spoke = false;

    while position < CONTEXT && !stop.load(Ordering::Relaxed) {
        let token = sampler.sample(context, -1);
        if vocab.is_eog(token) {
            return if spoke {
                Ok(())
            } else {
                Err(TurnError::SaidNothing)
            };
        }

        let bytes = vocab.token_to_piece(token, true, None);
        let mut words = String::with_capacity(bytes.len() * 3 + 3);
        let (_, _, _) = letters.decode_to_string(&bytes, &mut words, false);
        match (&mut part, words.as_str()) {
            (_, "<|start|>") => part = Part::Heading(String::new()),
            (Part::Heading(heading), "<|message|>") => part = muse_prompt::part_under(heading),
            (_, "<|message|>" | "<|eom|>") => {}
            (Part::Heading(heading), words) => heading.push_str(words),
            (Part::Thinking, _) => {}
            (Part::Speaking, _) => {
                spoke = true;
                if news.send_blocking(News::Wrote(words)).is_err() {
                    return Ok(());
                }
            }
        }

        read(context, &[token], position)?;
        position += 1;
    }

    Ok(())
}

fn read(
    context: &mut LlamaContext,
    tokens: &[LlamaToken],
    position: usize,
) -> Result<(), TurnError> {
    let mut batch = LlamaBatch::new(tokens.len(), 1);
    for (place, token) in tokens.iter().enumerate() {
        let position = position + place;
        let last = place + 1 == tokens.len();
        batch
            .add(*token, position as i32, &[STORY], last)
            .map_err(|error| TurnError::TokenDidNotFit { position, error })?;
    }
    context
        .decode(&mut batch)
        .map_err(|error| TurnError::ReadingStopped {
            position,
            error,
            llama_said: llama_log::take_errors(),
        })
}
