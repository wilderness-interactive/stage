use std::{fmt::Display, panic, time::SystemTime};

use crate::{
    files::{self, FileError},
    stage::Stage,
    trouble::{self, Trouble},
};

pub const LOG: &str = "stage.log";

const SECONDS_IN_A_DAY: u64 = 86_400;

pub fn raise(stage: &mut Stage, trouble: Trouble) {
    note(stage, &trouble);
    stage.troubles.push(trouble);
}

pub fn note(stage: &mut Stage, trouble: &Trouble) {
    let written = write(trouble);
    stage
        .troubles
        .retain(|trouble| !matches!(trouble, Trouble::LogNotWritten(_)));
    if let Err(error) = written {
        stage.troubles.push(Trouble::LogNotWritten(error));
    }
}

pub fn clear_what_has_passed(stage: &mut Stage) {
    stage.troubles.retain(trouble::is_still_true);
}

pub fn write(happened: &impl Display) -> Result<(), FileError> {
    let log = files::stage_folder()?.join(LOG);
    files::add_line(&log, &format!("{} {happened}", now()))
}

pub fn write_down_crashes() {
    let usual = panic::take_hook();
    panic::set_hook(Box::new(move |crash| {
        if let Err(error) = write(crash) {
            eprintln!("The crash is not in {LOG}. {error}");
        }
        usual(crash);
    }));
}

fn now() -> String {
    let Ok(since_1970) = SystemTime::UNIX_EPOCH.elapsed() else {
        return "[before 1970]".to_owned();
    };
    let seconds = since_1970.as_secs();
    let Date { year, month, day } = date(seconds / SECONDS_IN_A_DAY);
    let time = seconds % SECONDS_IN_A_DAY;
    format!(
        "[{}-{:02}-{:02} {:02}:{:02}:{:02} UTC]",
        year.0,
        month.0,
        day.0,
        time / 3_600,
        time / 60 % 60,
        time % 60
    )
}

struct Year(u64);
struct Month(u64);
struct Day(u64);

struct Date {
    year: Year,
    month: Month,
    day: Day,
}

fn date(mut days: u64) -> Date {
    let mut year = 1970;
    while days >= days_in_year(year) {
        days -= days_in_year(year);
        year += 1;
    }
    let mut month = 1;
    while days >= days_in_month(year, month) {
        days -= days_in_month(year, month);
        month += 1;
    }
    Date {
        year: Year(year),
        month: Month(month),
        day: Day(days + 1),
    }
}

fn days_in_year(year: u64) -> u64 {
    if is_leap_year(year) { 366 } else { 365 }
}

fn days_in_month(year: u64, month: u64) -> u64 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_leap_year(year: u64) -> bool {
    year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400)
}
