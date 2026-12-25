//! Stages by its cells: tickets, a release and a run through their steps, at three widths and without colour.
#![cfg(feature = "displays")]

use Step::{Ahead, Failed, Here, Skipped, Stopped, Unknown};
use tui_story::display::*;
use tui_story::ratatui::layout::Rect;
use tui_story::ratatui::style::{Color, Style};
use tui_story::ratatui::{buffer::Buffer, widgets::Widget};
use tui_story::testing::{Screen, screen};

const RED: Style = Style::new().fg(Color::Red);
const NAMELESS: [(&str, &str); 0] = [];
const TICKET: [(&str, &str); 6] = [
    ("Build", "Build"),
    ("Check", "Check"),
    ("Review", "Rev."),
    ("Mend", "Mend"),
    ("Landed", "Land"),
    ("In use", "Used"),
];

fn drawn(display: &Stages, width: u16, height: u16) -> Screen {
    screen(width, height, |f| f.render_widget(display, f.area()))
}

#[track_caller]
fn shows(display: &Stages, (width, height): (u16, u16), lines: &[&str]) {
    let text = drawn(display, width, height).text();
    let is: Vec<&str> = text.split('\n').map(str::trim_end).collect();
    assert_eq!(is, lines, "\n{text}");
}

fn done(took: &str) -> Step<'_> {
    Step::done(took)
}

fn tickets() -> Stages<'static> {
    Stages::new(
        TICKET,
        vec![
            Thing::new("Pay by card, and by a card of somebody else", "waits for the owner 23h · model-5", [Stopped])
                .alarm(RED),
            Thing::new("Print the bill", "19m · 132k", [done("42m"), Skipped, done("7m"), Here]),
            Thing::new("Open the doors", "not in use yet 5m", [done("12m"), Skipped, done("5m"), done("17m"), Stopped]),
        ],
    )
}

#[test]
fn tickets_stand_beside_their_names_where_it_is_wide() {
    let lines = [
        "                            Build    Check    Review   Mend     Landed   In use",
        "Pay by card, and by a card… ▛▀!▀▜    ·        ·        ·        ·        ·",
        "waits for the owner 23h · … ▀▀▀▀▀",
        "",
        "Print the bill              ━━━━━━━━━━━━━━━━━━━━━━━━━━━█████    ·        ·",
        "19m · 132k                  42m               7m       ▀▀▀▀▀",
        "",
        "Open the doors              ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▛▀▀▀▜    ·",
        "not in use yet 5m           12m               5m       17m      ▀▀▀▀▀",
    ];
    assert_eq!(tickets().height(82), 9);
    shows(&tickets(), (82, 9), &lines);
    let close: Vec<&str> = lines.into_iter().filter(|line| !line.is_empty()).collect();
    shows(&tickets(), (82, 7), &close);
    let cells = drawn(&tickets(), 82, 9);
    assert_eq!((cells.fg_of("▛▀!"), cells.fg_of("waits")), (Some(Color::Red), Some(Color::Red)));
    assert_eq!((cells.fg_of("█"), cells.fg_of("▛▀▀")), (Some(Color::Reset), Some(Color::DarkGray)));
}

#[test]
fn tickets_have_their_line_under_the_name_where_it_is_narrow() {
    let lines = [
        "Build Check Rev.  Mend  Land  Used",
        "Pay by card, and by a card of somebo…",
        "▛▀!▀▜ ·     ·     ·     ·     ·",
        "▀▀▀▀▀",
        "waits for the owner 23h · model-5",
        "",
        "Print the bill",
        "━━━━━━━━━━━━━━━━━━█████ ·     ·",
        "42m         7m    ▀▀▀▀▀",
        "19m · 132k",
        "",
        "Open the doors",
        "━━━━━━━━━━━━━━━━━━━━━━━━▛▀▀▀▜ ·",
        "12m         5m    17m   ▀▀▀▀▀",
        "not in use yet 5m",
    ];
    assert_eq!(tickets().height(37), 15);
    shows(&tickets(), (37, 15), &lines);
}

#[test]
fn steps_that_nothing_is_at_give_way_and_are_counted() {
    let lines = [
        "Build  Mend   Landed +3",
        "Pay by card, and by a c…",
        "▛▀!▀▜  ·      ·",
        "▀▀▀▀▀",
        "waits for the owner 23h…",
        "",
        "Print the bill",
        "━━━━━━━█████  ·",
        "42m    ▀▀▀▀▀",
        "19m · 132k",
        "",
        "Open the doors",
        "━━━━━━━━━━━━━━▛▀▀▀▜",
        "12m    17m    ▀▀▀▀▀",
        "not in use yet 5m",
    ];
    shows(&tickets(), (24, 15), &lines);
}

#[test]
fn a_low_place_has_a_line_for_each_and_counts_the_rest() {
    let lines = [
        "                            Build    Check    Review   Mend     Landed   In use",
        "Pay by card, and by a card… ▛▀!▀▜    ·        ·        ·        ·        ·",
        "Print the bill              ━━━━━━━━━╌╌╌╌╌╌╌╌╌━━━━━━━━━█████    ·        ·",
        "Open the doors              ━━━━━━━━━╌╌╌╌╌╌╌╌╌━━━━━━━━━━━━━━━━━━▛▀▀▀▜    ·",
    ];
    shows(&tickets(), (82, 4), &lines);
    shows(&tickets(), (82, 3), &[lines[0], lines[1], "↓ 2 more"]);
    shows(&tickets(), (82, 2), &[lines[1], "↓ 2 more"]);
    shows(&tickets(), (82, 1), &["↓ 3 more"]);
    shows(&tickets(), (2, 1), &["+3"]);
}

#[test]
fn a_release_that_is_over_is_a_line_to_its_end() {
    let names = [("Check", "Check"), ("Go", "Go"), ("Out", "Out"), ("Confirmed", "Conf.")];
    let release = |name, said, steps: [Step<'static>; 4]| Thing::new(name, said, steps);
    let all = Stages::new(
        names,
        vec![
            release("alpha 1.4.2", "confirmed", [done("6m"), done("2h 10m"), done("40s"), done("9m")]),
            release("beta 0.9.0", "waits for a go", [done("4m"), Stopped, Ahead, Ahead]),
        ],
    );
    let lines = [
        "                     Check     Go        Out       Confirmed",
        "alpha 1.4.2          ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━",
        "confirmed            6m        2h 10m    40s       9m",
        "beta 0.9.0           ━━━━━━━━━━▛▀▀▀▜     ·         ·",
        "waits for a go       4m        ▀▀▀▀▀",
    ];
    shows(&all, (62, 5), &lines);
}

#[test]
fn every_state_is_told_apart_without_colour() {
    let names = [("Queued", "Wait"), ("Set-up", "Set"), ("Tests", "Tests"), ("Done", "Done")];
    let run = |name, said, steps: [Step<'static>; 4]| Thing::new(name, said, steps).alarm(Style::new());
    let calm = Thing::new("main", "passed, no time kept", [done(""), Step::Done(None), Skipped, done("1s")]);
    let all = Stages::new(
        names,
        vec![
            run("fix-login", "failed after 3m", [done("12s"), done("40s"), Failed, Ahead]),
            run("next", "slow", [done("9s"), Unknown, Here, Unknown]),
            calm,
        ],
    )
    .tones(Tones::plain());
    let lines = [
        "                     Queued    Set-up    Tests     Done",
        "fix-login            ━━━━━━━━━━━━━━━━━━━━▛▀✕▀▜     ·",
        "failed after 3m      12s       40s       ▀▀▀▀▀",
        "next                 ━━━━━━━━━━?━━━━━━━━━██!██     ?",
        "slow                 9s                  ▀▀▀▀▀",
        "main                 ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━",
        "passed, no time kept ?         ?                   1s",
    ];
    shows(&all, (62, 7), &lines);
}

#[test]
fn one_that_went_back_keeps_the_time_of_the_step_it_came_from() {
    let steps = [done("40m"), done("10m"), Here, done("12m"), Skipped];
    let back = Stages::new(TICKET, vec![Thing::new("alpha", "1m", steps)]);
    let lines = [
        "Build Check Rev.  Mend  Land  Used",
        "alpha",
        "━━━━━━━━━━━━█████ ·           ·",
        "40m   10m   ▀▀▀▀▀ 12m",
        "1m",
    ];
    shows(&back, (37, 5), &lines);
}

#[test]
fn the_cells_of_a_block_can_be_asked_for() {
    let mut all = tickets();
    let at = |all: &Stages, area| all.blocks(area);
    let area = Rect::new(3, 2, 82, 9);
    let block = |x, y, height| Some(Rect::new(x, y, 5, height));
    assert_eq!(at(&all, area), [block(31, 3, 2), block(58, 6, 2), block(67, 9, 2)]);
    assert_eq!(at(&all, Rect::new(0, 0, 37, 15)), [block(0, 2, 2), block(18, 7, 2), block(24, 12, 2)]);
    assert_eq!(at(&all, Rect::new(0, 0, 82, 3)), [block(28, 1, 1), None, None]);
    all = Stages::new(TICKET, vec![Thing::new("over", "", TICKET.map(|_| done("1m")))]);
    assert_eq!(at(&all, area), [None]);

    let mut buf = Buffer::empty(Rect::new(0, 0, 90, 20));
    (&tickets()).render(area, &mut buf);
    for (block, first) in tickets().blocks(area).into_iter().flatten().zip(["▛", "█", "▛"]) {
        assert_eq!((buf[(block.x, block.y)].symbol(), buf[(block.right() - 1, block.y + 1)].symbol()), (first, "▀"));
        assert_eq!(buf[(block.right(), block.y)].symbol(), " ");
    }
}

#[test]
fn an_amount_is_whole_or_gives_way_whole() {
    let lower = |took: &str| {
        let all = Stages::new(TICKET, vec![Thing::new("alpha", "", [done(took), Here])]);
        drawn(&all, 37, 5).text().lines().nth(3).unwrap().split('▀').next().unwrap().trim_end().to_string()
    };
    assert_eq!(["10h05m", "1h 30m", "1 250 ms", "2 h 5 m", "a while"].map(lower), ["…", "…", "…", "…", "a wh…"]);
    let said = |said: &str| {
        let all = Stages::new(TICKET, vec![Thing::new("alpha", said, [Here])]);
        drawn(&all, 20, 5).text().lines().nth(4).unwrap().trim_end().to_string()
    };
    assert_eq!(said("waits for this 1h 30m"), "waits for this…");
    assert_eq!(said("waits since 1500 minutes"), "waits since…");
    assert_eq!(said("waits for 1h 5m · model-5"), "waits for 1h 5m · m…");
    assert_eq!(said("for 23h · model-five-5"), "for 23h · model-fiv…");
}

#[test]
fn what_failed_or_waits_gives_way_last_and_what_goes_is_counted() {
    let steps = || [done("8s"), Unknown, Failed, done("2s"), Here];
    let two = Stages::new(TICKET, vec![Thing::new("alpha", "", steps()), Thing::new("beta", "", steps())]);
    shows(&two, (9, 2), &["al… ▯✕━+5", "be… ▯✕━+5"]);
    assert_eq!(drawn(&two, 9, 12).text().matches('✕').count(), 2);
    for steps in [[Here, Stopped, Failed], [Failed, Stopped, Here]] {
        let odd = Stages::new(TICKET, vec![Thing::new("a", "", steps.clone())]);
        assert!(drawn(&odd, 11, 5).text().contains('✕'), "{steps:?}");
    }
    let late = Thing::new("b", "", [Here]).alarm(RED);
    let alarmed = Stages::new(TICKET, vec![Thing::new("a", "", [Ahead, Ahead, Here]), late]);
    assert!(drawn(&alarmed, 9, 2).text().contains('!'));
    for (width, height) in (2..36).flat_map(|width| [1, 2, 3, 5, 9, 12].map(|height| (width, height))) {
        let text = drawn(&two, width, height).text();
        assert!(text.contains('+') || text.contains("more"), "{width}x{height}\n{text}");
    }
}

#[test]
fn every_state_differs_from_every_other_at_every_size() {
    let states = || [Ahead, done("1m"), Here, Stopped, Skipped, Failed, Unknown];
    for (width, height) in (8..90).flat_map(|width| [1, 2, 5].map(|height| (width, height))) {
        for is_alarmed in [false, true] {
            let look = |step: Step<'static>| {
                let thing = Thing::new("a", "", [step]);
                let thing = if is_alarmed { thing.alarm(Style::new()) } else { thing };
                drawn(&Stages::new([("On", "On")], vec![thing]).tones(Tones::plain()), width, height).text()
            };
            let mut looks = states().map(look).to_vec();
            looks.sort();
            looks.dedup();
            assert_eq!(looks.len(), 7, "{width}x{height} {is_alarmed} {looks:#?}");
        }
    }
    for height in [2, 3] {
        let look = |before: Step<'static>, after: Step<'static>| {
            let thing = Thing::new("a", "", [before, Here, after]);
            drawn(&Stages::new(TICKET, vec![thing]), 60, height).text()
        };
        for other in [done("1m"), Skipped, Unknown] {
            assert_ne!(look(Ahead, Ahead), look(other.clone(), Ahead), "{other:?} before");
            assert_ne!(look(Ahead, Ahead), look(Ahead, other.clone()), "{other:?} after");
        }
    }
}

#[test]
fn a_step_ahead_breaks_the_line_and_one_line_shows_what_was_over() {
    let all = Stages::new(TICKET, vec![Thing::new("alpha", "", [done("2m"), Ahead, Here, done("5m")])]);
    shows(
        &all,
        (37, 5),
        &["Build Check Rev.  Mend  Land  Used", "alpha", "━━━━━━·     █████ ·     ·     ·", "2m          ▀▀▀▀▀ 5m", ""],
    );
    shows(&all, (61, 1), &["alpha                ━━━━━━·     █████ ━     ·     ·"]);
}

/// The rows of the display it was made from, as they stood there.
#[test]
fn it_looks_as_the_flow_it_was_made_from() {
    let all = Stages::new(
        TICKET,
        vec![
            Thing::new(
                "Alpha's own runs wait in a queue of others",
                "waits for the owner 23h · opus-5-6 · 9k",
                [Stopped],
            )
            .alarm(RED),
            Thing::new("The first tile", "19m · opus-5-6 · 132k", [done("42m"), Skipped, done("7m"), Here]),
            Thing::new(
                "Pages, and switching between all of them",
                "not in use yet 5m · sonnet-5-6 · 51k",
                [done("23m"), Skipped, Skipped, Skipped, Stopped],
            ),
            Thing::new("More than one way to see it", "13m · opus-5-6 · 73k", [Here]),
        ],
    );
    let wide = [
        "                            Build    Check    Review   Mend     Landed   In use",
        "Alpha's own runs wait in a… ▛▀!▀▜    ·        ·        ·        ·        ·",
        "waits for the owner 23h · … ▀▀▀▀▀",
        "",
        "The first tile              ━━━━━━━━━━━━━━━━━━━━━━━━━━━█████    ·        ·",
        "19m · opus-5-6 · 132k       42m               7m       ▀▀▀▀▀",
        "",
        "Pages, and switching betwe… ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▛▀▀▀▜    ·",
        "not in use yet 5m · sonnet… 23m                                 ▀▀▀▀▀",
        "",
        "More than one way to see it █████    ·        ·        ·        ·        ·",
        "13m · opus-5-6 · 73k        ▀▀▀▀▀",
    ];
    shows(&all, (82, 12), &wide);
    let narrow = [
        "Build Check Rev.  Mend  Land  Used",
        "Alpha's own runs wait in a queue of …",
        "▛▀!▀▜ ·     ·     ·     ·     ·",
        "▀▀▀▀▀",
        "waits for the owner 23h · opus-5-6 ·…",
        "",
        "The first tile",
        "━━━━━━━━━━━━━━━━━━█████ ·     ·",
        "42m         7m    ▀▀▀▀▀",
        "19m · opus-5-6 · 132k",
        "",
        "Pages, and switching between all of …",
        "━━━━━━━━━━━━━━━━━━━━━━━━▛▀▀▀▜ ·",
        "23m                     ▀▀▀▀▀",
        "not in use yet 5m · sonnet-5-6 · 51k",
        "",
        "More than one way to see it",
        "█████ ·     ·     ·     ·     ·",
        "▀▀▀▀▀",
        "13m · opus-5-6 · 73k",
    ];
    shows(&all, (37, 20), &narrow);
    let cells = drawn(&all, 82, 12);
    let colour = |needle| cells.fg_of(needle).unwrap();
    assert_eq!(["▛▀!", "waits"].map(colour), [Color::Red; 2]);
    assert_eq!(["Build", "━", "·  ", "42m", "19m", "▛▀▀"].map(colour), [Color::DarkGray; 6]);
    assert_eq!(["Alpha", "███"].map(colour), [Color::Reset; 2]);
}

#[test]
fn nothing_and_not_known_are_words() {
    let height = |all: &Stages| all.height(60);
    let (none, unknown) = (Stages::new(TICKET, vec![]), Stages::new(TICKET, None));
    assert_eq!((height(&none), height(&unknown)), (1, 1));
    shows(&none, (9, 1), &["none"]);
    shows(&unknown, (9, 1), &["not known"]);
    shows(&unknown, (2, 1), &["?"]);
    let owned = Stages::new([(String::from("Go"), String::from("Go"))], vec![Thing::new("a", "", [Here])]);
    shows(&owned, (9, 2), &["    Go", "a   ████"]);
}

#[test]
fn odd_places_names_and_counts_are_no_trouble() {
    let long = "長い名前\u{7}\n".repeat(700);
    let names = [(&*long, &*long), ("", ""), ("検査", "検")];
    let thing = |steps| Thing::new(&*long, &*long, vec![Step::done(&*long); steps]).alarm(RED);
    let blocks = |step: Step<'static>| Thing::new("b", "", vec![step; 9]);
    let many = || vec![thing(0), thing(3), thing(40), blocks(Here), blocks(Failed), blocks(Unknown), blocks(Skipped)];
    let displays = [
        Stages::new(names, many()),
        Stages::new(NAMELESS, many()),
        Stages::new(NAMELESS, vec![thing(0)]),
        Stages::new(TICKET, vec![blocks(Stopped); 300]),
        tickets(),
    ];
    let whole = Rect::new(0, 0, 90, 30);
    for display in &displays {
        let sizes =
            (0..12).chain([24, 37, 58, 59, 89]).flat_map(|width| [0, 1, 2, 3, 9, 30].map(|height| (width, height)));
        let areas = sizes.map(|(width, height)| Rect::new(4, 3, width, height));
        for area in areas.chain([Rect::new(80, 25, 60, 60), Rect::new(200, 200, 9, 9), Rect::new(65_530, 65_530, 5, 5)])
        {
            let mut buf = Buffer::empty(whole);
            display.render(area, &mut buf);
            let is_outside = |x, y| !area.contains((x, y).into());
            let stray = whole.positions().find(|at| is_outside(at.x, at.y) && buf[*at].symbol() != " ");
            assert_eq!(stray, None, "{area}");
            assert!(display.blocks(area).into_iter().flatten().all(|block| area.intersection(block) == block));
        }
        for width in [0, 1, 40, u16::MAX] {
            assert!(display.height(width) > 0);
        }
    }
    assert_eq!(Stages::new(NAMELESS, vec![Thing::new("alpha", "", []); 70_000]).height(80), u16::MAX);
}
