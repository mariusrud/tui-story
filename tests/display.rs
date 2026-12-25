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

#[test]
fn sets_with_the_same_widths_stand_in_the_same_columns_and_nothing_moves() {
    const WIDTHS: [(&str, u16); 4] = [("CPU", 4), ("Memory", 11), ("Disk", 11), ("Network", 14)];
    let set = |all: &[(&'static str, &'static str)]| {
        let all = all.iter().map(|(name, said)| Meter::new(*name, *said, (*name != "Network").then_some(0.5)));
        Meters::new(all.collect::<Vec<_>>()).widths(WIDTHS)
    };
    let long =
        set(&[("CPU", "100%"), ("Memory", "21.5/128 GB"), ("Disk", "999 GB free"), ("Network", "↓120 ↑118 MB/s")]);
    let short = set(&[("CPU", "3%"), ("Memory", "4/8 GB"), ("Disk", "9 GB free"), ("Network", "↓1 ↑0 KB/s")]);
    let some = set(&[("CPU", "3%"), ("Disk", "9 GB free")]);
    let bars = "▪▪▪▪▪▫▫▫▫▫    ▪▪▪▪▪▫▫▫▫▫            ▪▪▪▪▪▫▫▫▫▫";
    let near = "CPU 100%      Memory 21.5/128 GB    Disk 999 GB free    Network ↓120 ↑118 MB/s";
    shows(&long, (79, 2), &[near, bars]);
    shows(&short, (79, 2), &["CPU 3%        Memory 4/8 GB         Disk 9 GB free      Network ↓1 ↑0 KB/s", bars]);
    shows(
        &some,
        (79, 2),
        &["CPU 3%                              Disk 9 GB free", "▪▪▪▪▪▫▫▫▫▫                          ▪▪▪▪▪▫▫▫▫▫"],
    );
    let even = "CPU 3%                  Memory 4/8 GB           Disk 9 GB free          Network ↓1 ↑0 KB/s";
    assert_eq!(drawn(&short, 96, 2).text().lines().next().unwrap().trim_end(), even);

    let places = |set: &Meters, width, height| {
        let text = drawn(set, width, height).text();
        let at = |mark: &str| {
            let found =
                text.lines().enumerate().find_map(|(y, line)| Some((y, line[..line.find(mark)?].chars().count())));
            found.unwrap_or_else(|| panic!("no {mark} at {width}\n{text}"))
        };
        (set.height(width), ["CPU", "Mem", "Disk", "Net", "▪"].map(at))
    };
    for width in 34..110 {
        let height = long.height(width);
        assert_eq!(places(&long, width, height), places(&short, width, height), "{width}");
    }
    let first = |width| drawn(&long, width, 2).text().lines().next().unwrap().contains("Network");
    assert_eq!([69, 68].map(first), [true, false], "a cell apart will do");
    assert_eq!(places(&long, 96, 1), places(&short, 96, 1));

    let other = Meters::new([Meter::new("Fan", "3%", 0.5), Meter::new("CPU", "3%", 0.5)]).widths(WIDTHS);
    shows(
        &other,
        (79, 2),
        &["Fan 3%                                 CPU 3%", "▪▪▪▪▪▫▫▫▫▫                             ▪▪▪▪▪▫▫▫▫▫"],
    );
}

#[test]
fn a_set_that_lacks_a_meter_stands_as_the_others_do() {
    let widths = [("CPU", 4), ("Memory", 8), ("Disk", 11)];
    let cpu_and_memory = || [Meter::new("CPU", "7%", 0.5), Meter::new("Memory", "4/8 GB", 0.5)];
    for stand in [Stand::ByRoom, Stand::Stacked] {
        let of = |all: Vec<Meter<'static>>| Meters::new(all).stand(stand).widths(widths);
        let all = of(cpu_and_memory().into_iter().chain([Meter::new("Disk", "9 GB free", 0.5)]).collect());
        let some = of(cpu_and_memory().into());
        for width in 20..90 {
            let first_bar = |set: &Meters| {
                let text = drawn(set, width, set.height(width)).text();
                text.lines().enumerate().find_map(|(y, line)| Some((y, line[..line.find('▪')?].chars().count())))
            };
            assert_eq!(first_bar(&some), first_bar(&all), "{width} {stand:?}");
        }
    }
}

#[test]
fn an_amount_wider_than_stated_takes_the_free_room_and_moves_nothing() {
    let set = |cpu: &'static str| {
        let all = [Meter::new("CPU", cpu, 0.5), Meter::new("Disk", "9 GB free", 0.5)];
        Meters::new(all).widths([("CPU", 4), ("Disk", 9)])
    };
    let bars = "▪▪▪▪▪▫▫▫▫▫          ▪▪▪▪▪▫▫▫▫▫";
    shows(&set("7%"), (40, 2), &["CPU 7%              Disk 9 GB free", bars]);
    shows(&set("1.8 of 40 cores"), (40, 2), &["CPU 1.8 of 40 cores Disk 9 GB free", bars]);
    shows(&set("1.8 of 40 of them"), (40, 2), &["CPU 1.8 of 40 of t… Disk 9 GB free", bars]);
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

#[test]
fn what_is_not_a_finite_amount_of_nothing_or_more_is_not_known() {
    let part = |name, size: f64| Part::new(name, "x", size);
    shows(&Parts::new([part("a", 5.0), part("b", -5.0)]), (20, 2), &["████████████████████", "■ a x   ■ b x"]);
    let odd = Parts::new([part("a", f64::NAN), part("b", 90.0), part("c", 1.0), part("d", f64::INFINITY)]);
    assert!(drawn(&odd, 40, 2).text().starts_with(&["█".repeat(38), "█".into()].join(" ")));

    let steps = [f64::NAN, -5.0, 0.0, f64::INFINITY, 10.0].map(Some);
    shows(&Chart::new(steps), (5, 2), &["    █", "··▁·█"]);

    for share in [f64::NAN, f64::INFINITY, -1.0] {
        let meter = Meters::new([Meter::new("CPU", "?", share)]);
        assert!(!drawn(&meter, 20, 2).text().contains(['▪', '▫']), "{share}");
    }
    let row = |name, amount, share| vec![Cell::said(name), Cell::Bar(amount, NONE), Cell::Meter(share, NONE)];
    let columns = [Kind::Text, Kind::Bar, Kind::Meter].map(|kind| Column::new(kind, 0));
    let rows = vec![row("alpha", f64::INFINITY, f64::NAN), row("beta", 2.0, 0.0)];
    let lines = ["alpha         not known   not known", "beta          ■■■■■■■■■■  ▫▫▫▫▫▫▫▫▫▫"];
    shows(&Rows::new(columns, rows), (36, 2), &lines);
}

#[test]
fn a_figure_is_whole_or_not_there() {
    shows(&Number::new(1500, "tickets"), (3, 1), &["…"]);
    shows(&Number::new(4, "free").of(1500), (8, 1), &["4 of…"]);
    shows(&Meters::new([Meter::new("CPU", "1.8 of 40", 0.5)]), (11, 1), &["CPU 1.8 of…"]);
    let row = |kind, cell| Rows::new([Column::new(kind, 0)], vec![vec![cell]]);
    shows(&row(Kind::Slots, Cell::Slots { full: 12, hollow: 12, style: NONE }), (4, 1), &["…"]);
    shows(&row(Kind::Amount, Cell::said("$15.20")), (4, 1), &["   …"]);
    shows(&Chart::new([Some(0.04)]), (20, 2), &["0.04               █", "                   █"]);
}

#[test]
fn what_has_no_room_is_counted() {
    let nine = Parts::new((0..9).map(|nth| Part::new(format!("p{nth}"), "x", 1.0)));
    assert_eq!(nine.height(6), 9);
    shows(&nine, (6, 2), &["■ p0 x", "+8"]);
    shows(&nine, (6, 1), &["+9"]);

    let disk = Meter::new("Disk", "1 GB free", 0.99).style(RED);
    let all = || [Meter::new("CPU", "45%", 0.4), Meter::new("Memory", "21/36 GB", 0.5), disk.clone()];
    shows(&Meters::new(all()), (27, 1), &["CPU 45%  Disk 1 GB free  +1"]);
    shows(&Meters::new(all()), (20, 1), &["Disk 1 GB free  +2"]);
    let long = "x".repeat(5000);
    drawn(&Meters::new((0..8).map(|_| Meter::new(&*long, &*long, 0.5))), 40, 1);
}

#[test]
fn every_holder_is_drawn_though_the_size_is_smaller() {
    let all = Slots::new(4, 1, [Held::new("alpha", 4, NONE), Held::new("beta", 3, NONE)]);
    shows(&all, (60, 3), &["███ ███ ███ ███ ▓▓▓ ▓▓▓ ▓▓▓", "▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀ ▀▀▀", "alpha           beta"]);
    shows(&all, (60, 1), &["▪▪▪▪ ■■■"]);
}

#[test]
fn a_spread_chart_ends_at_the_right_edge_with_even_gaps_or_none() {
    let chart = Chart::new([Some(1.0); 5]).spread().ends("a", "e");
    shows(&chart, (14, 2), &["██ ██ ██ ██ ██", "a            e"]);
    shows(&chart, (12, 2), &["█  █  █  █ █", "a          e"]);
    shows(&chart, (8, 2), &["   █████", "   a   e"]);
    for width in 11..60 {
        let line = drawn(&chart, width, 1).text();
        let mut gaps: Vec<usize> = line.trim().split('█').map(str::len).filter(|gap| *gap > 0).collect();
        gaps.sort_unstable();
        assert!(line.trim_end_matches('\n').ends_with('█'), "{width}: {line}");
        assert!(gaps.is_empty() || gaps.len() == 4 && gaps[3] - gaps[0] < 2, "{width}: {line}");
    }
}

#[test]
fn a_chart_that_is_cut_says_nothing_of_the_step_that_went() {
    let steps = |count: u32| (0..count).map(|nth| Some(f64::from(nth)));
    let chart = |count| Chart::new(steps(count)).ends("oldest", "today");
    let ends = |count| drawn(&chart(count), 20, 4).text().lines().last().unwrap().trim_end().to_string();
    assert_eq!(chart(30).shown(20), 17);
    assert_eq!(ends(30), "               today");
    assert_eq!(ends(17), "oldest         today");
}

#[test]
fn the_part_of_a_step_can_be_unknown() {
    let runs = Chart::new([Some(40.0), Some(5.0), Some(40.0), Some(0.0)]).part([Some(20.0), None], NONE);
    shows(&runs, (4, 3), &["█ █", "▒?█", "▒▃?▁"]);
    shows(&Chart::new([Some(8.0)]).part([None], NONE), (1, 1), &["?"]);
}

#[test]
fn nothing_and_not_known_are_said_alike_by_all() {
    shows(&Meters::new([]), (9, 1), &["none"]);
    shows(&Slots::new(0, 0, []), (9, 1), &["none"]);
    shows(&Chart::new([]), (9, 1), &["none"]);
    shows(&Parts::new([]), (3, 1), &["-"]);
    shows(&Parts::unknown(), (9, 2), &["not known", ""]);
    shows(&Chart::new([None]), (3, 1), &["?"]);
    shows(&Rows::new([], None), (3, 1), &["?"]);
    shows(&Number::new(None, "runners free"), (12, 1), &["? runners f…"]);
}

#[test]
fn one_line_of_a_chart_marks_what_is_beyond_full_without_colour() {
    shows(&Chart::new([Some(3.0), Some(30.0)]).full(12.0, NONE), (2, 1), &["▂▲"]);
}

#[test]
fn a_chart_is_full_from_its_first_step_and_shows_each_as_wide_as_the_others() {
    let columns = |width, count| Chart::columns(width, count).collect::<Vec<_>>();
    assert_eq!(columns(6, 2), [0, 0, 0, 1, 1, 1]);
    assert_eq!((columns(3, 0), columns(0, 3), columns(3, 90)), (vec![], vec![], vec![0, 1, 2]));
    for (width, count) in (1..90).flat_map(|width| (1..=usize::from(width)).map(move |count| (width, count))) {
        let columns = columns(width, count);
        assert!(columns.is_sorted() && columns[0] == 0 && *columns.last().unwrap() == count - 1, "{width} {count}");
        let wide = |step| columns.iter().filter(|&&is| is == step).count();
        assert!((0..count).all(|step| wide(step).abs_diff(wide(0)) <= 1), "{width} {count}: {columns:?}");
    }

    let chart = |count: u32| Chart::new((1..=count).map(|nth| Some(f64::from(nth)))).fill().ends("a", "z");
    shows(&chart(1), (10, 2), &["██████████", "a        z"]);
    shows(&chart(3), (11, 4), &["3       ███", "     ██████", "  █████████", "  a       z"]);
    assert_eq!(
        drawn(&chart(40), 10, 1).text(),
        drawn(&Chart::new((31..=40).map(|nth| Some(f64::from(nth)))), 10, 1).text()
    );
}

#[test]
fn a_scale_that_follows_grows_in_wide_steps() {
    let tops = [0.0, 2.0, 2.1, 4.0, 4.1, 7.0, 9.0, 13.0, 90.0].map(Chart::top);
    assert_eq!(tops, [2, 2, 3, 4, 6, 8, 12, 16, 96]);
    let load = |peak: f64| Chart::new([Some(12.0), Some(peak)]).full(12.0, RED);
    let top = |chart: Chart| drawn(&chart, 20, 6).text().split_whitespace().next().unwrap().to_string();
    assert_eq!([30.0, 48.0, 49.0, 900.0].map(|peak| top(load(peak).follow())), ["36", "48", "72", "1152"]);
    assert_eq!(top(load(900.0)), "48");
    let far = ["1152               ▁", "                   █", "                   █", "  12 ▁▁▁▁▁▁▁▁▁▁▁▁▁▂█"];
    shows(&load(900.0).follow(), (20, 4), &far);
}
