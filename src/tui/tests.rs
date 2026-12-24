//! Synthetic process churn, names and snapshot scope.
use super::*;
fn app() -> Browser {
    let mut app = Browser::new(Sort::Pid, Theme::Vesper, Duration::from_secs(1), true);
    app.update(sample("python"));
    app
}
fn sample(name: &str) -> Report {
    Report {
        examined: 2,
        matched: 2,
        skipped: 1,
        rows: vec![
            Process {
                pid: 11,
                threads: 1,
                name: name.into(),
                rss_kib: None,
            },
            Process {
                pid: 44,
                threads: 3,
                name: "editor".into(),
                rss_kib: Some(2048),
            },
        ],
    }
}

#[test]
fn search_edits_have_no_shortcuts() {
    let mut a = app();
    for key in [
        Key::Char('/'),
        Key::Paste("q s".into()),
        Key::Ctrl(21),
        Key::Char('e'),
        Key::Char('r'),
        Key::Enter,
    ] {
        assert!(matches!(a.handle(key, 5), Action::Draw));
    }
    assert_eq!(a.table.selected().unwrap().0.pid, 44);
    a.handle(Key::Esc, 5);
    assert_eq!(a.table.count(), 2);
}

#[test]
fn disappearance_leaves_detail_mode() {
    let mut a = app();
    a.handle(Key::Enter, 5);
    a.update(sample("replacement"));
    assert!(a.mode == Mode::Browse);
    assert!(a.warning.is_some());
}

#[test]
fn tiny_and_wide_views_clip_names_and_preserve_missing_rss() {
    let mut a = app();
    a.update(sample("長い猫\x1b[2J"));
    for size in [
        (1, 1),
        (33, 9),
        (34, 8),
        (48, 12),
        (68, 15),
        (120, 40),
        (800, 500),
    ] {
        let rows = a.view(size).styled_rows().unwrap();
        assert!(rows.len() <= size.1);
        let text = rows.join("");
        assert!(!text.contains("\x1b[2J"));
        if size.0 >= 34 {
            assert!(text.contains('—') && text.contains("2.0"));
        }
    }
}

#[test]
fn cancelling_a_filter_restores_focus_after_refresh() {
    let mut a = app();
    a.handle(Key::Down, 3);
    a.handle(Key::Char('/'), 3);
    a.handle(Key::Char('p'), 3);
    assert_eq!(a.table.selected().unwrap().0.pid, 11);
    a.update(sample("python3"));
    a.handle(Key::Esc, 3);
    assert_eq!(a.table.selected().unwrap().0.pid, 44);
    assert_eq!(a.table.query(), "");
}

#[test]
fn dashboard_reflows_and_handles_wheel_events() {
    let mut a = app();
    let text = |a: &Browser, w| a.view((w, 24)).styled_rows().unwrap().join("");
    assert!(text(&a, 120).contains("Selection"));
    assert!(text(&a, 90).contains("Processes"));
    assert!(!text(&a, 90).contains("Selection"));
    a.handle(
        Key::Mouse(bd_terminal::Mouse {
            x: 0,
            y: 0,
            modifiers: Default::default(),
            gesture: bd_terminal::Gesture::Scroll(1),
        }),
        13,
    );
    assert_eq!(a.table.position(), 2);
}

#[test]
fn wide_snapshot_has_no_legacy_clamp() {
    let mut surface = bd_ui::surface::Surface::default();
    let a = app();
    let frame = surface
        .draw((500, 150), a.design(), |c| a.paint(c))
        .unwrap();
    assert_eq!(frame.rows.len(), 150);
    assert_eq!(
        surface
            .draw((500, 150), a.design(), |c| a.paint(c))
            .unwrap()
            .stats
            .encoded,
        0
    );
}
