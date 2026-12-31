//! The game: a window, its controls and tools for mods.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod added_files;
mod audio;
mod background;
mod battle;
mod command;
mod content_editor;
mod drawing;
mod editor;
mod film;
mod free_view;
mod input;
mod interface;
mod launcher;
mod model_editor;
mod online;
mod panel_look;
mod portrait;
mod presence;
mod program;
mod report;
mod screen;
mod script_editor;
mod settings;
#[cfg(test)]
mod tested_discs;
#[cfg(test)]
mod tested_graphics;
#[cfg(test)]
mod tested_prize;
mod timing;
mod window;
mod workshop;

use std::process::ExitCode;

use clap::Parser;

use crate::command::CommandLine;
use crate::report::{report_failure, report_panics, report_usage, run_guarded, start_log};

fn main() -> ExitCode {
    let line = match CommandLine::try_parse() {
        Ok(line) => line,
        Err(usage) => return u8::try_from(report_usage(&usage)).map_or(ExitCode::FAILURE, ExitCode::from),
    };
    let has_window = line.has_window();
    let log = match start_log(&line.log, line.log_file().as_deref()) {
        Ok(log) => log,
        Err(error) => {
            report_failure(&error.into(), None, has_window);
            return ExitCode::FAILURE;
        }
    };
    report_panics();
    match run_guarded(|| line.run()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            report_failure(&failure, log.as_deref(), has_window);
            ExitCode::FAILURE
        }
    }
}
