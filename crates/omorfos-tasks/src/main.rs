//! The `omorfos-tasks` executable: the task manager of the omorfos
//! desktop, in the terminal it is started in, or in a window of its own.

use std::ffi::OsString;
use std::os::fd::AsFd;
use std::process::ExitCode;
use std::{env, io};

use omorfos_ipc::help::answered;

fn main() -> ExitCode {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    if answered(&omorfos_tasks::ABOUT, &arguments, &mut io::stdout()) {
        return ExitCode::SUCCESS;
    }
    let window = arguments.iter().any(|argument| argument == "--window");
    let (input, output) = (io::stdin(), io::stdout());
    ExitCode::from(omorfos_tasks::start(
        input.as_fd(),
        output.as_fd(),
        (&mut output.lock(), &mut io::stderr()),
        &|name| env::var(name).ok(),
        window,
    ))
}
