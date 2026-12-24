//! Single-threaded read-only process browser. Only the timer and explicit
//! refresh sample procfs. Navigation and search operate on the same snapshot.
mod view;
use bd_cli::Request;
use bd_process::{Process, Report, Sort, list};
use bd_search::Query;
use bd_terminal::{
    Key, Screen,
    signals::{Signal, Signals},
};
use bd_theme::Theme;
use bd_ui::{Row, Table};
use std::{
    io,
    time::{Duration, Instant},
};

struct Entry(Process);
impl Row for Entry {
    // A focus hint only. Never infer lifetime or deltas from repeated PIDs.
    type Key = (u32, String);
    fn key(&self) -> Self::Key {
        (self.0.pid, self.0.name.clone())
    }
    fn has_key(&self, key: &Self::Key) -> bool {
        self.0.pid == key.0 && self.0.name == key.1
    }
    fn text(&self) -> &str {
        &self.0.name
    }
}

#[derive(PartialEq, Eq)]
enum Mode {
    Browse,
    Filter(String, Option<(u32, String)>),
    Details,
    Help,
}

struct Browser {
    table: Table<Entry>,
    mode: Mode,
    sort: Sort,
    theme: Theme,
    monochrome: bool,
    depth: bd_theme::Depth,
    interval: Duration,
    paused: bool,
    sample: usize,
    examined: usize,
    skipped: usize,
    peak: u64,
    warning: Option<&'static str>,
}

enum Action {
    Draw,
    Refresh,
    Quit,
    Suspend,
    Ignore,
}

impl Browser {
    fn new(sort: Sort, theme: Theme, interval: Duration, paused: bool) -> Self {
        Self {
            table: Table::new(vec![]),
            mode: Mode::Browse,
            sort,
            theme,
            depth: match bd_terminal::Capabilities::detect().colors {
                0 => bd_theme::Depth::Mono,
                16 => bd_theme::Depth::Ansi16,
                256 => bd_theme::Depth::Indexed,
                _ => bd_theme::Depth::TrueColor,
            },
            monochrome: std::env::var_os("NO_COLOR").is_some(),
            interval,
            paused,
            sample: 0,
            examined: 0,
            skipped: 0,
            peak: 0,
            warning: None,
        }
    }

    fn update(&mut self, report: Report) {
        self.sample += 1;
        self.examined = report.examined;
        self.skipped = report.skipped;
        self.peak = report
            .rows
            .iter()
            .filter_map(|p| p.rss_kib)
            .max()
            .unwrap_or(0);
        let prior = self.table.selected().map(Row::key);
        self.table
            .replace(report.rows.into_iter().map(Entry).collect());
        if self.mode == Mode::Details && self.table.selected().map(Row::key) != prior {
            self.mode = Mode::Browse;
            self.warning = Some("Selected row left this snapshot");
        }
    }

    fn handle(&mut self, key: Key, page: usize) -> Action {
        self.warning = None;
        match key {
            Key::Mouse(bd_terminal::Mouse {
                gesture: bd_terminal::Gesture::Scroll(n),
                ..
            }) if matches!(self.mode, Mode::Browse | Mode::Filter(..)) => {
                self.table.move_by(isize::from(n) * 3);
                return Action::Draw;
            }
            Key::Ctrl(3 | 4) => return Action::Quit,
            Key::Ctrl(26) => return Action::Suspend,
            Key::Rejected => {
                self.warning = Some("Input rejected");
                return Action::Draw;
            }
            _ => {}
        }
        // A paste is a single edit even when it contains shortcut letters.
        if let Mode::Filter(original, focus) = &self.mode {
            match key {
                Key::Esc => {
                    self.table.set_query(original);
                    if let Some(key) = focus {
                        self.table.focus(key);
                    }
                    self.mode = Mode::Browse;
                }
                Key::Enter if self.table.filter().is_ok() => self.mode = Mode::Browse,
                Key::Backspace => self.table.backspace(),
                Key::Ctrl(21) => self.table.set_query(""),
                Key::Paste(s) => self.table.insert(&s),
                Key::Char(c) => self.table.insert(&c.to_string()),
                Key::Up => self.table.move_by(-1),
                Key::Down => self.table.move_by(1),
                _ => return Action::Ignore,
            }
            return Action::Draw;
        }
        if key == Key::Char('q') {
            return Action::Quit;
        }
        if matches!(self.mode, Mode::Help | Mode::Details) {
            if matches!(key, Key::Esc | Key::Enter | Key::Char('?')) {
                self.mode = Mode::Browse;
                return Action::Draw;
            }
            return Action::Ignore;
        }

        match key {
            Key::Char('/') => {
                self.mode = Mode::Filter(
                    self.table.query().to_owned(),
                    self.table.selected().map(Row::key),
                )
            }
            Key::Char('?') => self.mode = Mode::Help,
            Key::Enter if self.table.selected().is_some() => self.mode = Mode::Details,
            Key::Esc | Key::Ctrl(21) => self.table.set_query(""),
            Key::Char('j') | Key::Down => self.table.move_by(1),
            Key::Char('k') | Key::Up => self.table.move_by(-1),
            Key::PageUp => self.table.move_by(-(page as isize)),
            Key::PageDown => self.table.move_by(page as isize),
            Key::Home | Key::Char('g') => self.table.move_by(isize::MIN),
            Key::End | Key::Char('G') => self.table.move_by(isize::MAX),
            Key::Char('s') | Key::Tab => {
                self.sort = match self.sort {
                    Sort::Memory => Sort::Pid,
                    Sort::Pid => Sort::Name,
                    Sort::Name => Sort::Memory,
                };
                self.table.sort_by(|a, b| self.sort.compare(&a.0, &b.0));
                if self.examined > self.table.rows().len() {
                    self.warning = Some("Order changed within sample · r to resample");
                }
            }
            Key::Char('t') => self.theme = self.theme.next(),
            Key::Char(' ') => {
                self.paused = !self.paused;
                if !self.paused {
                    return Action::Refresh;
                }
            }
            Key::Char('r') => return Action::Refresh,
            _ => return Action::Ignore,
        }
        Action::Draw
    }

    fn event_loop(&mut self) -> io::Result<u8> {
        let all = Query::parse("").map_err(io::Error::other)?;
        let signals = Signals::install()?;
        let protocols = bd_terminal::Options {
            mouse: true,
            ..Default::default()
        };
        let mut screen = Screen::with_options(protocols)?;
        let mut next = Instant::now();
        let mut surface = bd_ui::surface::Surface::default();
        let mut last = (0, 0);
        let mut dirty = true;
        let mut refresh = true;
        loop {
            if refresh || (!self.paused && Instant::now() >= next) {
                self.update(list(&all, self.sort, 4096)?);
                next = Instant::now() + self.interval;
                dirty = true;
                refresh = false;
            }
            let physical = screen.size();
            let size = if physical.0.saturating_mul(physical.1) > bd_ui::surface::CELLS {
                (physical.0.min(360), physical.1.min(120))
            } else {
                physical
            };
            if dirty || physical != last {
                let frame = surface
                    .draw(size, self.design(), |c| self.paint(c))
                    .map_err(io::Error::other)?;
                screen.present_rows(frame.rows)?;
                last = physical;
                dirty = false;
            }
            let action = match signals.poll()? {
                Some(Signal::SIGTSTP) => Action::Suspend,
                Some(sig) => return Ok(128 + sig as u8),
                None => {
                    let wait = if self.paused {
                        80
                    } else {
                        next.saturating_duration_since(Instant::now())
                            .as_millis()
                            .clamp(1, 80) as u16
                    };
                    let Some(key) = screen.read(wait)? else {
                        continue;
                    };
                    self.handle(
                        key,
                        if size.0 < 56 {
                            size.1.saturating_sub(6).max(1)
                        } else {
                            view::page(size.1)
                        },
                    )
                }
            };
            match action {
                Action::Quit => return Ok(0),
                Action::Suspend => {
                    drop(screen);
                    signals.suspend()?;
                    screen = Screen::with_options(protocols)?;
                    dirty = true;
                }
                Action::Refresh => refresh = true,
                Action::Draw => dirty = true,
                Action::Ignore => {}
            }
        }
    }
}

pub(super) fn run(req: &Request, sort: Sort) -> Result<(), (u8, String)> {
    let theme = req.values["theme"]
        .parse()
        .map_err(|e: &str| (2, e.into()))?;
    let millis = req.values["interval"]
        .parse()
        .map_err(|_| (2, "invalid interval".into()))?;
    let mut app = Browser::new(
        sort,
        theme,
        Duration::from_millis(millis),
        req.values.contains_key("paused"),
    );
    if let Some(text) = req.values.get("filter") {
        app.table.set_query(text);
        app.table.filter().map_err(|e| (2, e.into()))?;
    }
    match app.event_loop() {
        Ok(0) => Ok(()),
        Ok(code) => Err((code, "interrupted".into())),
        Err(e) => Err((1, e.to_string())),
    }
}

#[cfg(test)]
mod tests;
