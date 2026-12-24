//! The displays by their cells: the full form, the smaller ones, what isn't known, and without colour.
#![cfg(feature = "displays")]

use tui_story::display::*;
use tui_story::ratatui::style::{Color, Modifier, Style};
use tui_story::ratatui::widgets::Widget;
use tui_story::testing::{Screen, screen};

const RED: Style = Style::new().fg(Color::Red);
const BLUE: Style = Style::new().fg(Color::Blue);
const NONE: Style = Style::new();

fn drawn(display: impl Widget, width: u16, height: u16) -> Screen {
    screen(width, height, |f| f.render_widget(display, f.area()))
}

/// The lines without what is blank at their ends.
#[track_caller]
fn shows(display: impl Widget, (width, height): (u16, u16), lines: &[&str]) {
    let text = drawn(display, width, height).text();
    let is: Vec<&str> = text.split('\n').map(str::trim_end).collect();
    assert_eq!(is, lines, "\n{text}");
}

#[test]
fn a_number_is_large_where_it_has_room_and_a_line_where_not() {
    let free = Number::new(4, "workers free").of(10).note("beta is next and needs 3");
    assert_eq!((free.height(60), free.height(12)), (3, 2));
    shows(&free, (60, 3), &["█ █  workers free", "▀▀█  of 10. beta is next and needs 3", "  ▀"]);
    shows(&free, (28, 3), &["█ █  workers free", "▀▀█  of 10. beta is next and", "  ▀  needs 3"]);
    shows(&free, (28, 2), &["4 of 10 workers free", "beta is next and needs 3"]);
    shows(&free, (12, 1), &["4 of 10 wor…"]);
    shows(&Number::new(12, "tickets"), (30, 3), &["▄█  ▀▀█  tickets", " █  █▀▀", "▀▀▀ ▀▀▀"]);
}

#[test]
fn a_number_that_is_not_known_is_not_nought() {
    let unknown = Number::new(None, "runners free").of(4).note("workshop doesn't answer");
    let lines = ["▀▀█  runners free: not known", " ▀▀  workshop doesn't answer", " ▀"];
    shows(&unknown, (60, 3), &lines);
    shows(&unknown, (60, 2), &["runners free: not known", "workshop doesn't answer"]);
    shows(&Number::new(0, "runners free").of(4), (60, 3), &["█▀█  runners free", "█ █  of 4", "▀▀▀"]);
}

fn machine() -> [Meter<'static>; 4] {
    let disk = Meter::new("Disk", "212 GB free", 0.94).style(RED);
    [Meter::new("CPU", "45%", 0.45), Meter::new("Memory", "21/36 GB", 0.58), Meter::new("GPU", "3%", 0.03), disk]
}

#[test]
fn meters_stand_by_the_room_they_have() {
    let all = Meters::new(machine());
    assert_eq!([85, 56, 30].map(|width| all.height(width)), [2, 5, 4]);
    let wide = [
        "CPU 45%              Memory 21/36 GB      GPU 3%               Disk 212 GB free",
        "▪▪▪▪▪▫▫▫▫▫           ▪▪▪▪▪▪▫▫▫▫           ▪▫▫▫▫▫▫▫▫▫           ▪▪▪▪▪▪▪▪▪▫",
    ];
    shows(&all, (85, 2), &wide);
    let line = "CPU 45% ▪▪▫▫▫  Memory 21/36 GB ▪▪▪▫▫  GPU 3% ▪▫▫▫▫  Disk 212 GB free ▪▪▪▪▪";
    shows(&all, (96, 1), &[line]);
    shows(&all, (56, 1), &["CPU 45%  Memory 21/36 GB  GPU 3%  Disk 212 GB free"]);
    let two = [
        "CPU    45%          ▪▪▪▫▫▫▫   Memory 21/36 GB     ▪▪▪▪▫▫▫",
        "GPU    3%           ▪▫▫▫▫▫▫   Disk   212 GB free  ▪▪▪▪▪▪▪",
    ];
    shows(&all, (60, 2), &two);
    let stacked = [
        "CPU    45%          ▪▪▪▪▪▫▫▫▫▫",
        "Memory 21/36 GB     ▪▪▪▪▪▪▫▫▫▫",
        "GPU    3%           ▪▫▫▫▫▫▫▫▫▫",
        "Disk   212 GB free  ▪▪▪▪▪▪▪▪▪▫",
    ];
    shows(&all, (30, 4), &stacked);
    let chosen = Meters::new(machine()).stand(Stand::Stacked);
    assert_eq!(chosen.height(85), 4);
    shows(&chosen, (85, 4), &stacked);
}

#[test]
fn a_meter_without_a_share_has_no_bar_and_an_alarm_colours_its_bar() {
    let all = Meters::new([Meter::new("CPU", "0%", 0.0), Meter::new("GPU", "not known", None), machine()[3].clone()]);
    let cells = drawn(&all, 70, 2);
    let lines = "CPU 0%                 GPU not known          Disk 212 GB free";
    assert_eq!(cells.text().lines().next().unwrap().trim_end(), lines);
    assert_eq!(
        cells.text().lines().nth(1).unwrap().trim_end(),
        "▫▫▫▫▫▫▫▫▫▫                                    ▪▪▪▪▪▪▪▪▪▫"
    );
    assert_eq!(cells.fg_of("not known"), Some(Color::Yellow));
    assert_eq!((cells.fg_of("212"), cells.fg_of("▪")), (Some(Color::Red), Some(Color::Red)));
    assert_eq!(cells.fg_of("Disk"), Some(Color::DarkGray));
}

fn workers(style: Style) -> Slots<'static> {
    Slots::new(12, 3, [Held::new("alpha", 4, style), Held::new("their-app", 2, style), Held::new("beta", 1, style)])
}

#[test]
fn slots_show_who_holds_them_and_what_is_free() {
    let all = workers(BLUE);
    assert_eq!((all.height(85), all.height(30)), (3, 6));
    let wide = [
        "███ ███ ███ ███ ███ ███    ███   ███ ███ ▛▀▜ ▛▀▜ ▛▀▜",
        "▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀    ▀▀▀   ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀",
        "alpha           their-app  beta",
    ];
    shows(&all, (85, 3), &wide);
    let narrow = [
        "███ ███ ███ ███ ███ ███",
        "▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀",
        "alpha           their-app",
        "███   ███ ███ ▛▀▜ ▛▀▜ ▛▀▜",
        "▀▀▀   ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀",
        "beta",
    ];
    shows(&all, (30, 6), &narrow);
    shows(&all, (30, 2), &["▪▪▪▪ ▪▪ ▪ ▪▪ ▫▫▫", ""]);
    shows(&all, (10, 1), &["▪▪▪▪ ▪▪ ▪+"]);
}

#[test]
fn slots_tell_apart_what_is_not_known_and_holders_without_colour() {
    let runners = Slots::new(4, None, [Held::new("alpha", 1, NONE)]).tones(Tones::plain());
    shows(&runners, (60, 3), &["███    ▛?▜ ▛?▜ ▛?▜", "▀▀▀    ▀▀▀ ▀▀▀ ▀▀▀", "alpha"]);
    shows(&runners, (60, 1), &["▪ ???"]);
    let plain = drawn(&workers(NONE).tones(Tones::plain()), 85, 3).text();
    assert!(plain.starts_with("███ ███ ███ ███ ▓▓▓ ▓▓▓    ▒▒▒   ░░░ ░░░ ▛▀▜"), "{plain}");
}

#[test]
fn a_chart_has_a_line_where_it_is_full_and_a_scale() {
    let steps = [None, None, Some(3.0), Some(12.0), Some(0.0), Some(36.0), Some(5.0)];
    let load = Chart::new(steps).full(12.0, RED).ends("Load 5.0", "now");
    assert_eq!(load.height(20), 7);
    let lines = [
        "36                 █",
        "                   █",
        "                   █",
        "12 ▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁█▁",
        "                 █ █",
        "              ··▄█▁█▇",
        "Load 5.0          now",
    ];
    shows(&load, (21, 7), &lines);
    shows(&load, (21, 3), &["36                 █", "12 ───────────··▂▆▁▅▃", "Load 5.0          now"]);
    shows(&load, (21, 1), &["              ··▂▃▁█▂"]);
    let cells = drawn(&load, 21, 7);
    let tone = |y: u16| (cells.buf[(19, y)].fg, cells.buf[(19, y)].bg);
    assert_eq!((tone(0).0, tone(5).0), (Color::Red, Color::DarkGray));
    assert_eq!(cells.buf[(20, 5)].fg, Color::Reset, "the newest stands out");
}

#[test]
fn days_before_the_records_are_dots_and_the_failed_stand_apart() {
    let runs = [None, None, Some(0.0), Some(40.0), Some(20.0)];
    let days = |style| Chart::new(runs).part([0.0, 0.0, 0.0, 1.0, 10.0], style).spread().ends("20 Dec", "today");
    let lines = [
        "40             ███",
        "               ███",
        "               ███ ███",
        "   ··· ··· ▁▁▁ ▒▒▒ ▒▒▒",
        "   20 Dec        today",
    ];
    shows(&days(NONE).tones(Tones::plain()), (22, 5), &lines);
    let coloured = drawn(&days(RED), 22, 5);
    let foot = &coloured.buf[(15, 3)];
    assert_eq!((foot.symbol(), foot.fg, foot.bg), ("▁", Color::Red, Color::DarkGray), "one of forty still shows");
    let low = drawn(&Chart::new([Some(8.0)]).part([3.0], RED), 1, 1);
    let (glyph, style) = (low.buf[(0, 0)].symbol(), low.buf[(0, 0)].style());
    assert_eq!((glyph, style.bg), ("▃", Some(Color::Red)), "the text's own colour is over it by reversing");
    assert!(style.add_modifier.contains(Modifier::REVERSED));
    shows(&Chart::new([None, None]).ends("20 Dec", "today"), (22, 3), &["not known", "", "20 Dec           today"]);
}

fn room(style: Style) -> Parts<'static> {
    Parts::new([
        Part::new("containers", "60 GB", 60.0).style(style),
        Part::new("machines", "0 GB", 0.0),
        Part::new("images", "30 GB", 30.0).shaded(10.0).style(style),
        Part::new("volumes", "0.1 GB", 0.1).style(style),
        Part::new("caches", "not known", None).style(style),
    ])
}

#[test]
fn parts_share_a_bar_and_are_named_in_its_order() {
    let all = room(BLUE);
    assert_eq!((all.height(85), all.height(40)), (2, 3));
    let lines = [
        "██████████████████████ ███████▒▒▒▒ █",
        "■ containers 60 GB   ■ images 30 GB",
        "■ volumes 0.1 GB   ■ caches not known",
    ];
    shows(&all, (36, 3), &[lines[0], lines[1], "■ volumes 0.1 GB   +1"]);
    shows(&all, (36, 1), &["■ containers 60 GB   +3"]);
    let wide = drawn(&all, 85, 2).text();
    assert!(wide.ends_with(&format!("{}   {}{}", lines[1], lines[2], " ".repeat(10))), "{wide}");
    shows(&Parts::new([]), (20, 2), &["none", ""]);
}

fn jobs() -> Rows<'static> {
    let columns =
        [(Kind::Status, 9), (Kind::Text, 8), (Kind::Text, 3), (Kind::Slots, 2), (Kind::Amount, 1), (Kind::Time, 4)];
    let job = |mark, name, doing, held, cores: Option<&'static str>, time| {
        let cores = cores.map_or(Cell::Unknown, Cell::said);
        let slots = Cell::Slots { full: held, hollow: 0, style: BLUE };
        vec![Cell::said(mark), Cell::said(name), Cell::said(doing), slots, cores, Cell::said(time)]
    };
    let rows =
        vec![job("⠋", "alpha", "check", 3, Some("3.4"), "2m 05s"), job("●", "their-app", "vitest", 6, None, "1h 30m")];
    Rows::new(columns.map(|(kind, rank)| Column::new(kind, rank)), rows)
}

#[test]
fn columns_share_the_width_and_give_way_by_rank() {
    let all = jobs();
    let wide = [
        "⠋  alpha                check                ▪▪ ▪              3.4             2m 05s",
        "●  their-app            vitest               ▪▪ ▪▪ ▪▪            ?             1h 30m",
    ];
    shows(&all, (85, 2), &wide);
    shows(
        &all,
        (48, 2),
        &["⠋  alpha         check   ▪▪ ▪       3.4   2m 05s", "●  their-app     vitest  ▪▪ ▪▪ ▪▪     ?   1h 30m"],
    );
    let gone = |width| all.places(width).iter().map(Option::is_none).collect::<Vec<_>>();
    assert_eq!(gone(48), [false; 6]);
    assert_eq!(gone(30), [false, false, false, false, true, false]);
    assert_eq!(gone(20), [false, false, true, true, true, false]);
    shows(&all, (30, 2), &["⠋  alpha     check   3  2m 05s", "●  their-a…  vitest  6  1h 30m"]);
    shows(&all, (20, 1), &["⠋  alpha      2m 05s"]);
}

#[test]
fn slots_in_a_row_are_never_fewer_than_they_are() {
    let row = |cell| vec![Cell::said("alpha"), cell];
    let slots = |full, hollow| row(Cell::Slots { full, hollow, style: NONE });
    let columns = || [Column::new(Kind::Text, 1), Column::new(Kind::Slots, 0)];
    shows(
        &Rows::new(columns(), vec![slots(30, 2), slots(1, 2)]),
        (22, 2),
        &["alpha         30/32", "alpha         ▪▫ ▫"],
    );
    for width in 0..12 {
        Rows::new(columns(), vec![row(Cell::Unknown)]).lines(width);
    }
}

#[test]
fn a_cell_holds_a_bar_or_a_meter() {
    let row = |name, spent: Option<f64>, share| {
        let spent = spent.map_or(Cell::Unknown, |spent| Cell::Bar(spent, NONE));
        vec![Cell::said(name), spent, Cell::Meter(share, NONE)]
    };
    let columns = [Kind::Text, Kind::Bar, Kind::Meter].map(|kind| Column::new(kind, 0));
    let rows = Rows::new(
        columns,
        vec![row("Checks", Some(300.0), 0.5), row("Review", Some(1.0), 0.01), row("Waits", None, 0.0)],
    );
    let lines = [
        "Checks        ■■■■■■■■■■■■■■  ▪▪▪▪▪▫▫▫▫▫",
        "Review        ■               ▪▫▫▫▫▫▫▫▫▫",
        "Waits         not known       ▫▫▫▫▫▫▫▫▫▫",
    ];
    shows(&rows, (40, 3), &lines);
}

#[test]
fn rows_say_how_many_more_there_are_and_that_none_are_known() {
    let columns = || [Column::new(Kind::Status, 1), Column::new(Kind::Text, 1)];
    let row = |name: String| vec![Cell::said("●"), Cell::said(name)];
    let many = Rows::new(columns(), (0..9).map(|nth| row(format!("app-{nth}"))).collect::<Vec<_>>());
    assert_eq!(many.height(20), 9);
    shows(&many, (20, 3), &["●  app-0", "●  app-1", "   ↓ 7 more"]);
    shows(&Rows::new(columns(), None), (20, 1), &["not known"]);
    shows(&Rows::new(columns(), vec![]), (20, 1), &["none"]);
}

#[test]
fn a_place_without_cells_or_beyond_the_screen_is_no_trouble() {
    use tui_story::ratatui::{buffer::Buffer, layout::Rect};
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 4));
    let areas =
        [Rect::ZERO, Rect::new(0, 0, 1, 1), Rect::new(15, 2, 40, 9), Rect::new(30, 9, 9, 9), Rect::new(0, 0, 2, 4)];
    for area in areas {
        (&Number::new(4, "free").note("so")).render(area, &mut buf);
        (&Meters::new(machine())).render(area, &mut buf);
        (&workers(BLUE)).render(area, &mut buf);
        (&Chart::new([None, Some(2.0)]).full(1.0, RED).spread().ends("a", "b")).render(area, &mut buf);
        (&room(BLUE)).render(area, &mut buf);
        (&jobs()).render(area, &mut buf);
        for width in [0, 1, area.width] {
            let _ = (Meters::new([]).height(width), workers(BLUE).height(width), room(BLUE).height(width));
        }
    }
}
