//! Responsive columns and one-row summary over a single status snapshot.
use super::{Browser, Mode, Sort};
use bd_ui::{
    Canvas, Depth, Design, Frame, Rect,
    Role::{self, *},
};

pub(super) fn page(height: usize) -> usize {
    height
        .saturating_sub(if height >= 15 { 11 } else { 6 })
        .max(1)
}

fn mib(kib: u64) -> String {
    format!("{:.1}", kib as f64 / 1024.0)
}

impl Browser {
    pub(super) fn design(&self) -> Design {
        Design::from(self.theme.resolve(self.monochrome)).resolve(if self.monochrome {
            Depth::Mono
        } else {
            self.depth
        })
    }
    #[cfg(test)]
    pub(super) fn view(&self, (w, h): (usize, usize)) -> bd_ui::Panel {
        let mut c = Canvas::try_sized(w, h, self.design(), bd_ui::surface::CELLS)
            .unwrap_or_else(|_| Canvas::styled(w, h, self.design()));
        self.paint(&mut c);
        c.finish()
    }
    pub(super) fn paint(&self, c: &mut Canvas) {
        let theme = self.theme.resolve(self.monochrome);
        let (w, h) = c.size();
        if w < 34 || h < 8 {
            c.text(0, 0, w, "bdprocess · q quit", Accent);
            c.text(0, 1, w, "Resize to 34 × 8", Muted);
            return;
        }
        if w >= 56 && h >= 15 && matches!(self.mode, Mode::Browse | Mode::Filter(..)) {
            self.dashboard(c, w, h);
            return;
        }
        let state = if self.paused { "Paused" } else { "Live" };
        c.text(
            1,
            0,
            w - 2,
            &format!("bdprocess   {state}   #{}", self.sample),
            Accent,
        );
        if w >= 55 {
            let info = format!(
                "{} ms   {}   read only",
                self.interval.as_millis(),
                theme.name()
            );
            c.text(w - 1 - info.len(), 0, info.len(), &info, Muted);
        }
        let available = self.table.rows().len();
        let coverage = if available < self.examined {
            format!("{available}/{}", self.examined)
        } else {
            available.to_string()
        };
        let order = match self.sort {
            Sort::Memory => "RSS",
            Sort::Pid => "PID",
            Sort::Name => "name",
        };
        let summary = format!(
            "{}/{}  ·  {coverage} rows  ·  {} skipped",
            self.table.position(),
            self.table.count(),
            self.skipped
        );
        c.text(
            1,
            1,
            w - 13,
            &summary,
            if available < self.examined || self.skipped > 0 {
                Alert
            } else {
                Muted
            },
        );
        c.text(w - 12, 1, 11, &format!("sort  {order}"), Accent);

        match self.mode {
            Mode::Help => self.help(c, w, h),
            Mode::Details => self.details(c, w, h),
            _ => self.results(c, w, h),
        }
        let similarity = self
            .table
            .filter()
            .ok()
            .and_then(|query| {
                let entry = self.table.selected()?;
                query.find(&entry.0.name)?.similarity
            })
            .map(|percent| format!("{percent}% word similarity · ties follow {order} order"));
        let (status, keys) = match self.mode {
            Mode::Help => ("Keyboard guide", "Esc back   q quit"),
            Mode::Details => ("Kernel status · current snapshot", "Enter back   q quit"),
            Mode::Filter(..) => (
                "Fuzzy search · kernel names",
                "Enter keep   Esc undo   Ctrl+U clear   ↑↓ move",
            ),
            Mode::Browse => (
                if w >= 68 {
                    "RSS bars relative to largest sampled row"
                } else {
                    "RSS in MiB · — unavailable"
                },
                "/ find   ? keys   q quit   ↵ detail   s sort   Space pause   r refresh   t theme",
            ),
        };
        let message = if matches!(self.mode, Mode::Filter(..) | Mode::Browse) {
            self.table.filter().err().or(self.warning)
        } else {
            None
        };
        c.text(
            1,
            h - 2,
            w - 2,
            message
                .or(match self.mode {
                    Mode::Browse | Mode::Filter(..) => similarity.as_deref(),
                    _ => None,
                })
                .unwrap_or(status),
            if message.is_some() { Alert } else { Muted },
        );
        c.text(1, h - 1, w - 2, keys, Accent);
    }

    fn results(&self, c: &mut Canvas, w: usize, h: usize) {
        let editing = matches!(self.mode, Mode::Filter(..));
        let query = self.table.query();
        let label = if editing {
            format!("/ {query}▏")
        } else if query.is_empty() {
            "/  Filter kernel names".into()
        } else {
            format!("/ {query}")
        };
        c.input(1, 2, w - 2, &label, if editing { Accent } else { Body });
        self.grid(c, w, 3, h.saturating_sub(6));
    }

    fn grid(&self, c: &mut Canvas, w: usize, top: usize, height: usize) {
        let bars = if w >= 68 { (w / 4).min(36) } else { 0 };
        let rss = w - 11 - bars;
        let threads = if w >= 48 { 8 } else { 0 };
        let name = rss - threads - 12;
        c.text(3, top, 7, "    PID", Muted);
        c.text(11, top, name, "PROCESS", Muted);
        if threads > 0 {
            c.text(rss - 8, top, 8, " THREADS", Muted);
        }
        c.text(rss, top, 10, "   RSS MiB", Muted);
        if bars > 0 {
            c.text(rss + 12, top, bars - 1, "RELATIVE RSS", Muted);
        }
        let Ok(filter) = self.table.filter() else {
            return;
        };
        if self.table.count() == 0 {
            c.text(2, top + 1, w - 3, "No matching processes", Alert);
        }
        for (i, (entry, focused)) in self.table.visible(height).enumerate() {
            let row = &entry.0;
            let y = top + 1 + i;
            let role = if focused {
                c.fill(0, y, w, Focus);
                c.text(1, y, 1, "›", Focus);
                Role::Focus
            } else {
                Body
            };
            c.text(3, y, 7, &format!("{:>7}", row.pid), role);
            c.matched(11, y, name, &row.name, filter, focused);
            if threads > 0 {
                c.text(rss - 8, y, 8, &format!("{:>8}", row.threads), role);
            }
            let text = row.rss_kib.map_or_else(|| "—".into(), mib);
            c.text(rss, y, 10, &format!("{text:>10}"), role);
            if bars > 0
                && let Some(value) = row.rss_kib
            {
                c.bar(rss + 12, y, bars - 2, value, self.peak);
            }
        }
    }

    fn dashboard(&self, c: &mut Canvas, w: usize, h: usize) {
        let editing = matches!(self.mode, Mode::Filter(..));
        let state = if self.paused { "Paused" } else { "Live" };
        let theme = self.theme.resolve(self.monochrome);
        let order = match self.sort {
            Sort::Memory => "RSS",
            Sort::Name => "name",
            Sort::Pid => "PID",
        };
        let title = format!("bdprocess   {state}   #{}", self.sample);
        let header = c.frame(
            Rect::new(0, 0, w as u16, 3),
            Frame {
                active: !editing,
                ..Frame::new(&title)
            },
        );
        let tally = format!(
            "{}/{}   {} of {} sampled   {} skipped",
            self.table.position(),
            self.table.count(),
            self.table.rows().len(),
            self.examined,
            self.skipped
        );
        let status = if w >= 82 {
            format!(
                "sort  {order}   {} ms   {}   read only",
                self.interval.as_millis(),
                theme.name()
            )
        } else {
            format!("sort  {order}")
        };
        c.property(header, &tally, &status);

        let search = c.frame(
            Rect::new(0, 3, w as u16, 3),
            Frame {
                active: editing,
                ..Frame::new(if editing { "Fuzzy search" } else { "Filter" })
            },
        );
        let query = self.table.query();
        let value = if editing {
            format!("/ {query}▏")
        } else if query.is_empty() {
            "/  Filter kernel names".into()
        } else {
            format!("/ {query}")
        };
        c.input(
            search.x.into(),
            search.y.into(),
            search.width.into(),
            &value,
            if editing { Accent } else { Body },
        );

        let side = if w >= 108 { 32 } else { 0 };
        let content = Rect::new(0, 6, (w - side) as u16, (h - 8) as u16);
        let area = c.frame(
            content,
            Frame {
                active: !editing,
                padding: Some((0, 0)),
                ..Frame::new("Processes")
            },
        );
        c.region(area, |body| {
            self.grid(
                body,
                area.width.into(),
                0,
                area.height.saturating_sub(1).into(),
            )
        });
        if side > 0 {
            let detail = c.frame(
                Rect::new(content.width, 6, side as u16, content.height),
                Frame::new("Selection"),
            );
            c.region(detail, |pane| {
                let (width, height) = pane.size();
                if let Some(entry) = self.table.selected() {
                    let row = &entry.0;
                    pane.text(0, 0, width, &row.name, Accent);
                    let rss = row
                        .rss_kib
                        .map_or_else(|| "unavailable".into(), |n| format!("{} MiB", mib(n)));
                    for (n, (label, value)) in [
                        ("PID", row.pid.to_string()),
                        ("Threads", row.threads.to_string()),
                        ("Resident", rss),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        pane.property(Rect::new(0, n as u16 + 2, width as u16, 1), label, &value);
                    }
                    if let Some(kib) = row.rss_kib {
                        pane.bar(0, 6, width, kib, self.peak);
                        pane.text(0, 7, width, &format!("{kib} KiB"), Muted);
                    }
                    if height > 10 {
                        pane.text(0, height - 1, width, "Enter   Full details", Muted);
                    }
                } else {
                    pane.text(0, 0, width, "No selection", Muted);
                }
            });
        }
        let hint = if editing {
            "Enter keep   Esc undo   Ctrl+U clear   ↑↓ move"
        } else {
            "/ find   ? keys   q quit   Enter detail   s sort   Space pause   r refresh   t theme"
        };
        let similarity = self
            .table
            .filter()
            .ok()
            .and_then(|q| q.find(&self.table.selected()?.0.name)?.similarity)
            .map(|n| format!("{n}% word similarity"));
        let msg = self.table.filter().err().or(self.warning);
        let info = if w - side >= 70 {
            "RSS compared with largest sampled row   ·   — unavailable"
        } else {
            "Resident memory in MiB   ·   — unavailable"
        };
        c.text(
            1,
            h - 2,
            w - 2,
            msg.or(similarity.as_deref()).unwrap_or(info),
            if msg.is_some() { Alert } else { Muted },
        );
        c.text(1, h - 1, w - 2, hint, Accent);
    }

    fn details(&self, c: &mut Canvas, w: usize, h: usize) {
        let Some(entry) = self.table.selected() else {
            return;
        };
        let row = &entry.0;
        c.text(1, 2, w - 2, &format!("Process   {}", row.name), Accent);
        c.text(1, 3, w - 2, &format!("PID       {}", row.pid), Body);
        c.text(1, 4, w - 2, &format!("Threads   {}", row.threads), Body);
        let memory = row.rss_kib.map_or_else(
            || "unavailable".to_string(),
            |n| format!("{n} KiB  ({} MiB)", mib(n)),
        );
        c.text(1, 5, w - 2, &format!("RSS       {memory}"), Body);
        if h >= 11 {
            c.text(
                1,
                7,
                w - 2,
                "Resident pages can be shared. PIDs can be reused.",
                Muted,
            );
            c.text(
                1,
                8,
                w - 2,
                "No arguments, environment or process controls.",
                Muted,
            );
        }
    }

    fn help(&self, c: &mut Canvas, w: usize, h: usize) {
        for (i, line) in [
            "Navigation     ↑ ↓  j k  PgUp PgDn  Home End  g G",
            "Search         / edit   Enter keep   Esc undo or clear",
            "Selection      Enter opens details   Esc returns",
            "Sampling       Space pause or resume   r refresh",
            "Ordering       s or Tab cycles RSS, PID and name",
            "Appearance     t cycles themes   NO_COLOR forces mono",
            "Expressions    ^prefix   end$   !exclude   'substring",
            "               re:pattern   ~80 word   a | b",
            "Ranking        best match first, ties use chosen sort",
            "Scope          at most 4096 rows per sample",
            "Session        Ctrl+Z suspend   q or Ctrl+C quit",
        ]
        .iter()
        .take(h - 4)
        .enumerate()
        {
            c.text(1, i + 2, w - 2, line, if i % 2 == 0 { Body } else { Muted });
        }
    }
}
