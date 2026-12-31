use std::{fmt::Display, panic, time::SystemTime};

use crate::{
    files::{self, FileError},
    stage::Stage,
    trouble::Trouble,
};

const SECONDS_IN_A_DAY: u64 = 86_400;

pub fn raise(stage: &mut Stage, trouble: Trouble) {
    stage.troubles.push(match write(&trouble) {
        Ok(()) => trouble,
        Err(error) => Trouble::NotLogged {
            trouble: Box::new(trouble),
            error,
        },
    });
}

pub fn write(happened: &impl Display) -> Result<(), FileError> {
    let log = files::stage_folder()?.join("stage.log");
    files::add_line(&log, &format!("{} {happened}", now()))
}

pub fn write_down_crashes() {
    let usual = panic::take_hook();
    panic::set_hook(Box::new(move |crash| {
        if let Err(error) = write(crash) {
            eprintln!("The crash is not in stage.log. {error}");
        }
        usual(crash);
    }));
}

fn now() -> String {
    let Ok(since_1970) = SystemTime::UNIX_EPOCH.elapsed() else {
        return "[before 1970]".to_owned();
    };
    let seconds = since_1970.as_secs();
    let (year, month, day) = date(seconds / SECONDS_IN_A_DAY);
    let time = seconds % SECONDS_IN_A_DAY;
    format!(
        "[{year}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC]",
        time / 3_600,
        time / 60 % 60,
        time % 60
    )
}

fn date(mut days: u64) -> (u64, u64, u64) {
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
    (year, month, days + 1)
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
