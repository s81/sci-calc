//! Command-line Sci: a prompt, a script runner, or one line with -c.

use std::io::Write;

use foo::sci::{self, Interp, Scope};
use rustyline::error::ReadlineError;

fn interpreter() -> Interp {
    Interp::new(|line| {
        // a closed pipe (for example `| head`) just ends the program
        if writeln!(std::io::stdout(), "{line}").is_err() {
            std::process::exit(0);
        }
    })
}

fn prompt() -> i32 {
    let Ok(mut editor) = rustyline::DefaultEditor::new() else {
        eprintln!("error: cannot open the terminal");
        return 1;
    };
    println!("Sci: scientific functional language. Type :help for examples.");
    let (mut interp, scope) = (interpreter(), Scope::global());
    // Ctrl+C interrupts a running script
    let stop = interp.stop.clone();
    let _ = ctrlc::set_handler(move || stop.store(true, std::sync::atomic::Ordering::Relaxed));
    let mut pending = String::new();
    loop {
        let line = match editor.readline(if pending.is_empty() { "sci> " } else { "...> " }) {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => {
                pending.clear();
                continue;
            }
            Err(_) => return 0,
        };
        let command = line.trim();
        match command {
            ":quit" | ":q" => return 0,
            ":help" => {
                println!("{}", sci::HELP);
                continue;
            }
            ":names" => {
                println!("{}", scope.names().join(" "));
                continue;
            }
            _ => {}
        }
        let _ = editor.add_history_entry(line.as_str());
        pending.push_str(&line);
        pending.push('\n');
        if !command.is_empty() && sci::unfinished(&pending) {
            continue;
        }
        interp.stop.store(false, std::sync::atomic::Ordering::Relaxed);
        if let Err(message) = sci::run(&mut interp, &scope, &pending) {
            println!("error: {message}");
        }
        pending.clear();
    }
}

fn script(source: &str) -> i32 {
    match sci::run(&mut interpreter(), &Scope::global(), source) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    }
}

fn start(args: Vec<String>) -> i32 {
    match args.as_slice() {
        [] => prompt(),
        [flag, code] if flag == "-c" => script(code),
        [path, ..] => match std::fs::read_to_string(path) {
            Ok(source) => script(&source),
            Err(problem) => {
                eprintln!("error: {path}: {problem}");
                1
            }
        },
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // a large stack, so deep recursion in scripts is safe
    let worker = std::thread::Builder::new().stack_size(sci::STACK).spawn(move || start(args));
    let code = worker.ok().and_then(|w| w.join().ok()).unwrap_or(1);
    std::process::exit(code);
}
