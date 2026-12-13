//! A wheel turn that only forwards to the program draws nothing new.
use super::pane_verb_tests::{framed_terminal, rect};
use super::*;
use rex_rune::connection::Command;

fn fixture(output: &[u8]) -> (Runtime<Workspace>, flume::Receiver<HostCommand>) {
    let (mut ws, _host) = tabbed_workspace("single");
    let (sender, sent) = flume::unbounded();
    framed_terminal(&mut ws, "block:a", &sender, output);
    let mut rt = runtime(ws);
    // The live-only self-check adds commits of its own in debug builds.
    rt.check_live_only(false);
    for _ in 0..8 {
        rt.frame(1. / 60.);
    }
    let _ = sent.try_iter().count();
    (rt, sent)
}

/// One wheel turn over the grid, as the number of commits it caused.
fn wheel(rt: &mut Runtime<Workspace>, dy: f32) -> u64 {
    let [x, y, _, _] = rect(rt, "grid:block:a");
    let cell = rt.state.metrics().cell;
    let before = rt.stats.commits;
    rt.wheel_event(
        rune::WheelEvent::new(0., dy * cell.1)
            .at(x + cell.0, y + cell.1)
            .mods(Mods::default()),
    );
    rt.frame(1. / 60.);
    rt.stats.commits - before
}

fn commands(sent: &flume::Receiver<HostCommand>) -> Vec<Command> {
    sent.try_iter()
        .map(|event| match event {
            HostCommand::Terminal { block, command, .. } => {
                assert_eq!(block, "block:a");
                command
            }
            _ => panic!("unexpected host command"),
        })
        .collect()
}

#[test]
fn a_wheel_turn_a_tracking_program_reads_commits_nothing() {
    // DEC 1000: the program reports the wheel itself, so the turn is only input.
    let (mut rt, sent) = fixture(b"tracking\x1b[?1000h");
    assert_eq!(wheel(&mut rt, -1.), 0, "forwarding a turn draws nothing");
    let sent = commands(&sent);
    assert!(
        sent.iter()
            .any(|command| matches!(command, Command::Wheel(_))),
        "the turn still reached the program"
    );
}

#[test]
fn a_wheel_turn_a_dead_terminal_scrolls_commits_nothing() {
    // Not live, so the turn scrolls this client's copy of the scrollback and the frame
    // arrives from the data worker afterwards.
    let (mut rt, sent) = fixture(b"scrollback\r\n");
    let key = rt.state.term_key("block:a");
    {
        let term = rt.state.terminals.get(&key).expect("the pane");
        let mut model = term.connection.model.lock().unwrap();
        model.connected = false;
        model.control_connected = false;
    }
    assert_eq!(wheel(&mut rt, -1.), 0, "a local scroll draws nothing here");
    let sent = commands(&sent);
    assert!(
        sent.iter()
            .any(|command| matches!(command, Command::Scroll(_))),
        "the turn still asked the worker to scroll"
    );
}

#[test]
fn a_wheel_turn_below_one_line_commits_nothing() {
    let (mut rt, sent) = fixture(b"sub-line\x1b[?1000h");
    assert_eq!(wheel(&mut rt, -0.25), 0, "a sub-line delta draws nothing");
    assert!(commands(&sent).is_empty(), "and sends nothing");
}

#[test]
fn a_wheel_notch_scrolls_three_rows_whatever_the_cell_height() {
    // A host-shaped line-delta turn carries both the points (120 on Linux, scaled by
    // the OS line height) and the raw notch count. The rows come from the notch, so
    // the jump no longer depends on how tall a cell is.
    let (mut rt, sent) = fixture(b"scrollback\r\n");
    let [x, y, _, _] = rect(&rt, "grid:block:a");
    rt.wheel_event(
        rune::WheelEvent::new(0., 120.)
            .at(x + 1., y + 1.)
            .ticks(Some(1.)),
    );
    rt.frame(1. / 60.);
    assert!(
        matches!(commands(&sent).as_slice(), [Command::Scroll(-3)],),
        "one notch must scroll three rows, whatever the cell height"
    );
}

#[test]
fn a_shift_notch_scrolls_locally_from_its_ticks() {
    // Rune turns a Shift wheel horizontal before the app sees it: the points land in
    // dx and dy is zeroed, while ticks keeps the notch — the local turn reads it, so
    // Shift still scrolls this client's copy even over a tracking program.
    let (mut rt, sent) = fixture(b"tracking\x1b[?1000h");
    let [x, y, _, _] = rect(&rt, "grid:block:a");
    rt.wheel_event(
        rune::WheelEvent::new(120., 0.)
            .at(x + 1., y + 1.)
            .ticks(Some(1.))
            .unrouted_dy(Some(120.))
            .mods(Mods {
                shift: true,
                ..Mods::default()
            }),
    );
    rt.frame(1. / 60.);
    assert!(
        matches!(commands(&sent).as_slice(), [Command::Scroll(-3)],),
        "a Shift notch must still scroll three local rows"
    );
}

#[test]
fn a_page_notch_scrolls_its_points_not_three_rows() {
    // Windows WHEEL_PAGESCROLL / DOM_DELTA_PAGE keeps `ticks` as the raw notch
    // count, but a notch there is a screenful: those points still divide by the
    // cell height instead of collapsing to WHEEL_LINES.
    let (mut rt, sent) = fixture(b"scrollback\r\n");
    let [x, y, _, _] = rect(&rt, "grid:block:a");
    let cell = rt.state.metrics().cell;
    rt.wheel_event(
        rune::WheelEvent::new(0., 10. * cell.1)
            .at(x + 1., y + 1.)
            .ticks(Some(1.))
            .page(true),
    );
    rt.frame(1. / 60.);
    assert!(
        matches!(commands(&sent).as_slice(), [Command::Scroll(-10)],),
        "a page notch scrolls its points, not three rows"
    );
}
