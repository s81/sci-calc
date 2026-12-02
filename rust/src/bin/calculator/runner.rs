//! Runs Sci code on its own thread, so the window stays responsive and Stop works.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use foo::sci::{self, Interp, Scope};
use num_complex::Complex64;

/// Most characters of output kept from one run.
const LIMIT: usize = 100_000;

enum Command {
    Run { code: String, ans: f64 },
    Reset,
}

enum Event {
    Text(String),
    Done,
}

pub struct Runner {
    commands: Sender<Command>,
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
    pub running: bool,
    pub output: String,
}

impl Runner {
    /// `wake` is called whenever there is something new to show.
    pub fn new(wake: impl Fn() + Send + 'static) -> Runner {
        let (commands, inbox) = channel();
        let (outbox, events) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new()
            .stack_size(sci::STACK)
            .spawn(move || work(inbox, outbox, flag, Rc::new(wake)))
            .expect("cannot start the Sci thread");
        Runner { commands, events, stop, running: false, output: String::new() }
    }

    pub fn run(&mut self, code: &str, ans: f64) {
        if self.running {
            return;
        }
        self.output.clear();
        self.stop.store(false, Ordering::Relaxed);
        self.running = self.commands.send(Command::Run { code: code.to_string(), ans }).is_ok();
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn reset(&mut self) {
        if !self.running && self.commands.send(Command::Reset).is_ok() {
            self.output = "Variables cleared.\n".into();
        }
    }

    /// Collect what the thread has produced since last time.
    pub fn poll(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Text(text) => self.output.push_str(&text),
                Event::Done => {
                    self.running = false;
                    if self.output.is_empty() {
                        self.output = "done (nothing to show)\n".into();
                    }
                }
            }
        }
    }
}

fn work(inbox: Receiver<Command>, outbox: Sender<Event>, stop: Arc<AtomicBool>, wake: Rc<dyn Fn()>) {
    let size = Rc::new(Cell::new(0usize));
    let (counter, sender, waker) = (size.clone(), outbox.clone(), wake.clone());
    let mut interp = Interp::new(move |line| {
        let used = counter.get();
        if used >= LIMIT {
            return;
        }
        let mut text: String = line.chars().take(LIMIT - used).collect();
        text.push('\n');
        counter.set(used + text.len());
        if counter.get() >= LIMIT {
            text.push_str("... output cut off ...\n");
        }
        let _ = sender.send(Event::Text(text));
        waker();
    });
    interp.stop = stop;
    let mut scope = Scope::global();
    for command in inbox {
        match command {
            Command::Reset => scope = Scope::global(),
            Command::Run { code, ans } => {
                size.set(0);
                scope.set("ans", sci::clean(Complex64::new(ans, 0.0)));
                if let Err(message) = sci::run(&mut interp, &scope, &code) {
                    // errors are shown even when output was cut off
                    let _ = outbox.send(Event::Text(format!("error: {message}\n")));
                }
                let _ = outbox.send(Event::Done);
                wake();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait(r: &mut Runner) {
        let end = Instant::now() + Duration::from_secs(30);
        while r.running && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
            r.poll();
        }
        assert!(!r.running);
    }

    fn run(r: &mut Runner, code: &str) -> String {
        r.run(code, 42.0);
        wait(r);
        r.output.clone()
    }

    #[test]
    fn runs_stops_and_resets() {
        let mut r = Runner::new(|| {});
        assert_eq!(run(&mut r, "ans + 1"), "43\n");
        assert_eq!(run(&mut r, "x = 5"), "done (nothing to show)\n");
        assert_eq!(run(&mut r, "x * 2"), "10\n");
        r.reset();
        assert!(run(&mut r, "x").contains("unknown name"));
        assert_eq!(run(&mut r, "f(n) = if n == 0 then 0 else f(n-1)\nf(100000)"), "0\n");
        assert!(run(&mut r, "g(n) = 1 + g(n)\ng(1)").contains("too deep"));
        assert!(run(&mut r, "l(n) = if n == 0 then 0 else l(n - 1 + 0*len([print(n)]))\nl(100000)").contains("cut off"));
        r.run("spin(n) = spin(n + 1)\nspin(0)", 0.0);
        std::thread::sleep(Duration::from_millis(200));
        r.poll();
        assert!(r.running);
        r.stop();
        wait(&mut r);
        assert_eq!(r.output, "error: stopped\n");
        for example in crate::EXAMPLES {
            let out = run(&mut r, example.1);
            assert!(!out.lines().any(|l| l.starts_with("error:")), "{}: {out}", example.0);
        }
    }
}
