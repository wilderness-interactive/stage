use std::{
    fmt::{self, Debug, Write},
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

static ERRORS: Mutex<Vec<Line>> = Mutex::new(Vec::new());

pub struct LlamaSaid(Vec<Line>);

impl fmt::Display for LlamaSaid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return f.write_str("llama.cpp gave no reason");
        }
        f.write_str("llama.cpp said:")?;
        for line in &self.0 {
            write!(f, " {}", line.0)?;
        }
        Ok(())
    }
}

pub fn start() -> Result<(), SetGlobalDefaultError> {
    set_global_default(LlamaLog)?;
    send_logs_to_tracing(LogOptions::default().with_logs_enabled(true));
    Ok(())
}

pub fn take_errors() -> LlamaSaid {
    match ERRORS.lock() {
        Ok(mut errors) => LlamaSaid(errors.drain(..).collect()),
        Err(poisoned) => LlamaSaid(poisoned.into_inner().drain(..).collect()),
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
            Ok(mut errors) => errors.push(line),
            Err(poisoned) => poisoned.into_inner().push(line),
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
