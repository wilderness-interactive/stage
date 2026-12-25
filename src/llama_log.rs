use std::{
    fmt::{Debug, Write},
    sync::Mutex,
};

use llama_cpp_2::{LogOptions, send_logs_to_tracing};
use tracing::{
    Event, Level, Metadata, Subscriber,
    field::{Field, Visit},
    level_filters::LevelFilter,
    span::{Attributes, Id, Record},
    subscriber::{SetGlobalDefaultError, set_global_default},
};

static ERRORS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn start() -> Result<(), SetGlobalDefaultError> {
    set_global_default(LlamaLog)?;
    send_logs_to_tracing(LogOptions::default().with_logs_enabled(true));
    Ok(())
}

pub fn take_errors() -> String {
    match ERRORS.lock() {
        Ok(mut errors) => errors.drain(..).collect::<Vec<_>>().join(" "),
        Err(poisoned) => poisoned
            .into_inner()
            .drain(..)
            .collect::<Vec<_>>()
            .join(" "),
    }
}

struct LlamaLog;

impl Subscriber for LlamaLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "llama-cpp-2" && *metadata.level() == Level::ERROR
    }

    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(LevelFilter::ERROR)
    }

    fn event(&self, event: &Event<'_>) {
        let mut line = Line(String::new());
        event.record(&mut line);
        match ERRORS.lock() {
            Ok(mut errors) => errors.push(line.0),
            Err(poisoned) => poisoned.into_inner().push(line.0),
        }
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

struct Line(String);

impl Visit for Line {
    fn record_str(&mut self, field: &Field, words: &str) {
        if field.name() == "message" {
            self.0.push_str(words.trim());
        }
    }

    fn record_debug(&mut self, field: &Field, words: &dyn Debug) {
        if field.name() == "message" {
            write!(self.0, "{words:?}").ok();
        }
    }
}
