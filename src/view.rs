//! What the window shows and what its buttons do.

use std::sync::mpsc::{self, Receiver, Sender};

use mochi_core::command::{Action, Invocation};
use mochi_glaze::TextSize;
use mochi_ui::{Align, Mark, Node, Tone};
use mochi_windows::shell;
use mochi_windows::window::Waker;

use crate::install::{self, Job, Stage};
use crate::products::{PRODUCTS, Product, Quiet};
use crate::release::{self, Release, is_newer};

/// About how many letters fit a line beside a switch.
const LINE: usize = 66;
/// How many lines a reason may take.
const LINES: usize = 3;

enum News {
    /// What was found for a program, and whether a preview was looked for.
    Found(usize, bool, Result<Release, String>),
    Stage(usize, Stage),
    Finished,
}

struct Row {
    product: &'static Product,
    installed: Option<String>,
    /// Its newest preview is wanted instead of its newest release.
    preview: bool,
    /// The newest release or preview; None while it is looked for.
    found: Option<Result<Release, String>>,
    chosen: bool,
    /// The user has decided about `chosen`.
    touched: bool,
    sign_in: bool,
    stage: Option<Stage>,
    /// It was installed just now, and does not run.
    to_start: bool,
}

impl Row {
    fn new(product: &'static Product) -> Self {
        let installed = product.installed();
        Self {
            product,
            preview: false,
            found: None,
            chosen: installed.is_none(),
            touched: false,
            // What is installed keeps what the user has set there.
            sign_in: product.can_start_at_sign_in() && (installed.is_none() || product.starts_at_sign_in()),
            stage: None,
            to_start: false,
            installed,
        }
    }

    fn found(&mut self, found: Result<Release, String>) {
        if let (Ok(release), Some(installed), false) = (&found, &self.installed, self.touched) {
            self.chosen = is_newer(&release.version, installed);
        }
        self.found = Some(found);
    }

    /// Where it stands, in words.
    fn status(&self) -> (String, Tone) {
        let newest = self.found.as_ref().and_then(|found| found.as_ref().ok()).map(|release| &release.version);
        let muted = |text: String| (text, Tone::Muted);
        match (&self.stage, &self.installed, newest) {
            (Some(Stage::Waiting), ..) => muted("Waiting".into()),
            (Some(Stage::Downloading), ..) => ("Downloading…".into(), Tone::Accent),
            (Some(Stage::Installing), ..) => ("Installing…".into(), Tone::Accent),
            (Some(Stage::Done), Some(version), _) => (format!("{version} is installed"), Tone::Accent),
            (Some(Stage::Done), None, _) => ("Installed".into(), Tone::Accent),
            (Some(Stage::Failed(_)), ..) => ("Not installed".into(), Tone::Warning),
            (None, Some(own), Some(new)) if is_newer(new, own) => (format!("{own} → {new}"), Tone::Accent),
            (None, Some(own), Some(new)) if own == new => muted(format!("{own}, up to date")),
            (None, Some(own), Some(new)) => muted(format!("{own}, newer than {new}")),
            (None, Some(own), None) => muted(format!("{own} is installed")),
            (None, None, Some(new)) => muted(new.clone()),
            (None, None, None) if self.found.is_none() => muted("Looking…".into()),
            (None, None, None) => muted(String::new()),
        }
    }

    fn problem(&self) -> Option<&str> {
        match (&self.stage, &self.found) {
            (Some(Stage::Failed(reason)), _) | (None, Some(Err(reason))) => Some(reason),
            _ => None,
        }
    }

    fn node(&self, index: usize) -> Node {
        let (status, tone) = self.status();
        let mut lines = vec![Node::Row {
            children: vec![
                Node::text(self.product.name).bold().into(),
                Node::text(status).size(TextSize::Caption).tone(tone).into(),
            ],
            gap: Some(10.0),
        }];
        match self.problem() {
            Some(reason) => lines.extend(
                wrap(reason, LINE, LINES)
                    .into_iter()
                    .map(|line| Node::text(line).size(TextSize::Caption).tone(Tone::Warning).into()),
            ),
            None => lines.push(Node::text(self.product.about).tone(Tone::Muted).into()),
        }
        if self.chosen && self.product.can_start_at_sign_in() {
            lines.push(Node::Row {
                children: vec![
                    switch(self.sign_in, "sign-in", index, format!("Start {} when I sign in", self.product.name)),
                    Node::text("Start when I sign in").size(TextSize::Caption).into(),
                ],
                gap: Some(8.0),
            });
        }
        let lines = Node::Column { children: lines, gap: Some(5.0), align: Align::Start };
        let label = format!("Install {}", self.product.name);
        let row = Node::Row { children: vec![switch(self.chosen, "choose", index, label), lines], gap: Some(14.0) };
        Node::card(row)
    }
}

fn command(name: &str, index: usize) -> Action {
    Action::Command(Invocation::with_arg(name, index.to_string()))
}

fn switch(on: bool, name: &str, index: usize, label: String) -> Node {
    Node::Switch { on, action: command(name, index), label }
}

fn button(text: &str, name: &str, filled: bool) -> Node {
    Node::Button {
        content: Box::new(Node::text(text).into()),
        action: Action::command(name),
        label: text.into(),
        filled,
    }
}

/// `text` in at most `lines` lines of about `width` letters: the kit draws a text as one line.
fn wrap(text: &str, width: usize, lines: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split_whitespace() {
        let full = out.len() == lines;
        let last = out.last_mut().expect("starts with a line");
        if last.is_empty() {
            last.push_str(word);
        } else if last.chars().count() + 1 + word.chars().count() <= width {
            last.push(' ');
            last.push_str(word);
        } else if !full {
            out.push(word.into());
        } else {
            last.push('…');
            break;
        }
    }
    out
}

pub struct Setup {
    rows: Vec<Row>,
    working: bool,
    finished: bool,
    problem: Option<String>,
    waker: Option<Waker>,
    tx: Sender<News>,
    rx: Receiver<News>,
}

impl Setup {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let rows = PRODUCTS.iter().map(Row::new).collect();
        Self { rows, working: false, finished: false, problem: None, waker: None, tx, rx }
    }

    pub fn is_working(&self) -> bool {
        self.working
    }

    /// The window exists: looks for the newest releases, all at once.
    pub fn started(&mut self, waker: Waker) {
        self.waker = Some(waker);
        for index in 0..self.rows.len() {
            self.look(index);
        }
    }

    fn look(&mut self, index: usize) {
        let row = &mut self.rows[index];
        row.found = None;
        let (product, preview) = (row.product, row.preview);
        self.spawn(move |tell| tell(News::Found(index, preview, release::find(product, preview))));
    }

    /// Changes between releases and previews, for the programs that have them.
    fn toggle_previews(&mut self) {
        for index in 0..self.rows.len() {
            let row = &mut self.rows[index];
            if row.product.previews {
                (row.preview, row.touched, row.stage) = (!row.preview, false, None);
                self.look(index);
            }
        }
        self.finished = false;
    }

    /// Runs `work` on a thread of its own; what it tells arrives in `woke`.
    fn spawn(&mut self, work: impl FnOnce(&dyn Fn(News)) + Send + 'static) -> bool {
        let Some(waker) = self.waker else { return false };
        let tx = self.tx.clone();
        let tell = move |news| {
            let _ = tx.send(news);
            waker.wake();
        };
        let started = std::thread::Builder::new().name("mochi-suite-work".into()).spawn(move || work(&tell));
        self.problem = started.as_ref().err().map(|e| format!("Windows does not start the work: {e}"));
        started.is_ok()
    }

    pub fn woke(&mut self) {
        while let Ok(news) = self.rx.try_recv() {
            match news {
                News::Found(index, preview, found) => {
                    // An answer from before previews were turned on or off is of no use.
                    if self.rows[index].preview == preview {
                        self.rows[index].found(found);
                    }
                }
                News::Stage(index, stage) => {
                    let row = &mut self.rows[index];
                    if stage == Stage::Done {
                        row.installed = row.product.installed();
                        row.chosen = false;
                        // The others start by themselves, and so does this one if it ran before.
                        row.to_start = row.product.quiet == Quiet::Console && !row.product.is_running();
                    }
                    row.stage = Some(stage);
                }
                News::Finished => (self.working, self.finished) = (false, true),
            }
        }
    }

    fn install(&mut self) {
        let mut jobs = Vec::new();
        for (index, row) in self.rows.iter_mut().enumerate() {
            (row.stage, row.to_start) = (row.chosen.then_some(Stage::Waiting), false);
            if row.chosen {
                let release = row.found.as_ref().and_then(|found| found.clone().ok());
                jobs.push(Job { index, release, preview: row.preview, sign_in: row.sign_in });
            }
        }
        if jobs.is_empty() {
            return;
        }
        self.working = self.spawn(move |tell| {
            install::run(jobs, |index, stage| tell(News::Stage(index, stage)));
            tell(News::Finished);
        });
    }

    /// Does what a button says; false when the window is to close.
    pub fn act(&mut self, invocation: &Invocation) -> bool {
        if self.working {
            return true;
        }
        let row = invocation.arg.as_deref().and_then(|arg| arg.parse().ok()).and_then(|i: usize| self.rows.get_mut(i));
        match (invocation.name.as_str(), row) {
            ("choose", Some(row)) => (row.chosen, row.touched) = (!row.chosen, true),
            ("sign-in", Some(row)) => row.sign_in = !row.sign_in,
            ("start", Some(row)) => {
                // By its shortcut, as the user would.
                let link = mochi_windows::shortcut::programs_folder()
                    .map(|folder| folder.join(format!("{}.lnk", row.product.name)).display().to_string());
                match link.and_then(|link| shell::open(&link)) {
                    Ok(()) => return false,
                    Err(e) => self.problem = Some(format!("{} cannot be started: {e}", row.product.name)),
                }
            }
            ("install", _) => self.install(),
            ("preview", _) => self.toggle_previews(),
            ("close", _) => return false,
            _ => {}
        }
        true
    }

    pub fn node(&self) -> Node {
        let failed = self.rows.iter().any(|row| matches!(row.stage, Some(Stage::Failed(_))));
        let title = match (self.working, self.finished) {
            (true, _) => "Installing Mochi…",
            (_, true) if failed => "Not everything could be installed",
            (_, true) => "Mochi is ready",
            _ => "Install Mochi",
        };
        let line = if self.working {
            "Small windows of the programs' own setups may come and go."
        } else if self.rows.iter().any(|row| row.preview) {
            "For you alone, without administrator rights. Shell and Files as previews."
        } else {
            "For you alone, without administrator rights. Always the newest releases."
        };
        let mut children = vec![
            Node::row([
                Node::Mark { mark: Mark::Mochi, size: TextSize::Title },
                Node::text(title).size(TextSize::Title).heading().into(),
            ]),
            Node::text(line).into(),
        ];
        children.extend(self.rows.iter().enumerate().map(|(index, row)| row.node(index)));
        for line in self.problem.iter().flat_map(|problem| wrap(problem, LINE, LINES)) {
            children.push(Node::text(line).tone(Tone::Warning).into());
        }
        let mut buttons = Vec::new();
        if !self.working {
            let chosen = self.rows.iter().any(|row| row.chosen);
            if chosen {
                buttons.push(button(if failed { "Try again" } else { "Install" }, "install", true));
            }
            for (index, row) in self.rows.iter().enumerate().filter(|(_, row)| row.to_start) {
                let text = format!("Start {}", row.product.name);
                buttons.push(Node::Button {
                    content: Box::new(Node::text(&text).into()),
                    action: command("start", index),
                    label: text,
                    filled: !chosen,
                });
            }
            buttons.push(button("Close", "close", false));
        }
        children.push(Node::row(buttons));
        Node::Column { children, gap: Some(12.0), align: Align::Start }
    }
}

#[cfg(test)]
mod tests {
    use mochi_glaze::Theme;
    use mochi_ui::layout;
    use mochi_windows::paint::TextMeasurer;

    use super::*;
    use crate::window::{HEIGHT, PAD, TOP, WIDTH};

    fn setup() -> Setup {
        let (tx, rx) = mpsc::channel();
        let row = |product| Row {
            product,
            installed: None,
            preview: false,
            found: None,
            chosen: true,
            touched: false,
            sign_in: true,
            stage: None,
            to_start: false,
        };
        let rows = PRODUCTS.iter().map(row).collect();
        Setup { rows, working: false, finished: false, problem: None, waker: None, tx, rx }
    }

    fn release(version: &str) -> Release {
        Release { version: version.into(), url: String::new(), sha256: [0; 32] }
    }

    #[test]
    fn everything_fits_the_window() {
        let measure = TextMeasurer::new().unwrap();
        let long = "3 windows did not come back, because their program hangs or runs as administrator; end it, then \
                    try again. The download failed: The server name or address could not be resolved by this PC.";
        let mut worst = setup();
        for row in &mut worst.rows {
            row.stage = Some(Stage::Failed(long.into()));
        }
        worst.finished = true;
        let mut working = setup();
        working.working = true;
        let mut previews = setup();
        for row in previews.rows.iter_mut().filter(|row| row.product.previews) {
            row.preview = true;
            row.installed = Some("0.10.10-preview.1000".into());
            row.found = Some(Ok(release("0.10.10-preview.1001")));
        }
        for (what, setup) in [("asking", setup()), ("working", working), ("failed", worst), ("previews", previews)] {
            let laid = layout(&setup.node(), WIDTH - 2.0 * PAD, &Theme::default(), &measure);
            let room = (WIDTH - 2.0 * PAD, HEIGHT - TOP - PAD);
            assert!(laid.width <= room.0 && laid.height <= room.1, "{what}: {} × {}", laid.width, laid.height);
        }
    }

    #[test]
    fn what_is_new_is_chosen_until_the_user_decides() {
        let mut rows = setup().rows;
        rows[0].installed = Some("0.1.0".into());
        rows[0].chosen = false;
        rows[0].found(Ok(release("0.2.0")));
        assert!(rows[0].chosen, "an update");
        rows[0].found(Ok(release("0.1.0")));
        assert!(!rows[0].chosen, "up to date");
        rows[1].found(Ok(release("0.1.0")));
        assert!(rows[1].chosen, "not installed");
        rows[2].installed = Some("0.1.0".into());
        (rows[2].chosen, rows[2].touched) = (false, true);
        rows[2].found(Ok(release("0.2.0")));
        assert!(!rows[2].chosen, "the user said no");
    }

    #[test]
    fn a_late_answer_does_not_replace_the_preview() {
        let mut setup = setup();
        setup.act(&Invocation::new("preview"));
        assert_eq!(setup.rows.iter().map(|row| row.preview).collect::<Vec<_>>(), [true, true, false]);
        setup.tx.send(News::Found(0, true, Ok(release("0.2.2-preview.54")))).unwrap();
        setup.tx.send(News::Found(0, false, Ok(release("0.2.1")))).unwrap();
        setup.woke();
        assert_eq!(setup.rows[0].found, Some(Ok(release("0.2.2-preview.54"))));
        setup.act(&Invocation::new("preview"));
        assert!(!setup.rows[0].preview && setup.rows[0].found.is_none(), "back to releases, looked for again");
        setup.working = true;
        setup.act(&Invocation::new("preview"));
        assert!(!setup.rows[0].preview, "not while it works");
    }

    #[test]
    fn nothing_can_be_pressed_while_it_works() {
        let mut setup = setup();
        setup.working = true;
        assert!(!setup.node().texts().contains(&"Install"));
        assert!(setup.act(&Invocation::with_arg("choose", "0")) && setup.rows[0].chosen);
        assert!(setup.act(&Invocation::new("close")), "and the window stays");
        (setup.working, setup.finished) = (false, true);
        assert!(!setup.act(&Invocation::new("close")));
    }

    #[test]
    fn only_what_failed_is_tried_again() {
        let mut setup = setup();
        setup.tx.send(News::Stage(0, Stage::Failed("no".into()))).unwrap();
        setup.tx.send(News::Stage(2, Stage::Done)).unwrap();
        setup.tx.send(News::Finished).unwrap();
        setup.woke();
        assert!(setup.rows[0].chosen && !setup.rows[2].chosen);
        let node = setup.node();
        let texts = node.texts();
        assert!(texts.contains(&"Try again"), "{texts:?}");
    }

    #[test]
    fn long_reasons_are_cut() {
        assert_eq!(wrap("one two three four five", 7, 2), ["one two", "three…"]);
        assert_eq!(wrap("one", 7, 2), ["one"]);
    }
}
