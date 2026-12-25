//! The displays with made-up data: a key for each, `c` for colour or none, `q` to leave.

use tui_story::crossterm::event::{self, Event, KeyCode};
use tui_story::display::*;
use tui_story::list::{self, List};
use tui_story::ratatui::Frame;
use tui_story::ratatui::layout::Rect;
use tui_story::ratatui::style::{Color, Modifier, Style};
use tui_story::ratatui::text::{Line, Span};
use tui_story::theme::Theme;

const KEYS: [(char, &str); 8] = [
    ('a', "all"),
    ('1', "num"),
    ('2', "bar"),
    ('3', "slot"),
    ('4', "chart"),
    ('5', "part"),
    ('6', "row"),
    ('7', "stage"),
];

type Draw = Box<dyn Fn(&mut Frame, Rect)>;

/// A display under a title, with the lines it asks for.
struct Shown {
    page: char,
    title: &'static str,
    height: u16,
    draw: Draw,
}

struct Gallery {
    page: char,
    has_colour: bool,
    chosen: List,
    width: u16,
}

macro_rules! shown {
    ($gallery:expr, $page:expr, $title:expr, $display:expr) => {{
        let display = $display.tones($gallery.tones());
        let height = display.height($gallery.width);
        Shown { page: $page, title: $title, height, draw: Box::new(move |f, area| f.render_widget(&display, area)) }
    }};
}

impl Gallery {
    fn tones(&self) -> Tones {
        if self.has_colour { Tones::default() } else { Tones::plain() }
    }

    fn colour(&self, colour: Color) -> Style {
        if self.has_colour { Style::new().fg(colour) } else { Style::new() }
    }

    fn numbers(&self) -> Vec<Shown> {
        let free = Number::new(4, "workers free").of(12).note("beta is next and needs 6");
        let second = Number::new(2, "runners free").of(4).note("on workshop");
        let unknown = Number::new(None, "runners free").note("workshop doesn't answer");
        vec![
            shown!(self, '1', "Free workers", free),
            shown!(self, '1', "Free runners of a second machine", second),
            shown!(self, '1', "The same, when it can't be read", unknown),
        ]
    }

    fn meters(&self) -> Vec<Shown> {
        let alarm = self.colour(Color::Red);
        let all = || {
            [
                Meter::new("CPU", "1.8 of 4 cores", 0.45),
                Meter::new("Memory", "7.6 of 8 GB", 0.95).style(alarm),
                Meter::new("Disk", "0.2 of 60 GB", 0.003),
            ]
        };
        let machine =
            [("CPU", "7%", 0.07), ("Memory", "21/36 GB", 0.58), ("GPU", "3%", 0.03), ("Disk", "9 GB free", 0.9)];
        let container = [("CPU", "100%", 1.0), ("Memory", "4.3/8 GB", 0.54), ("Disk", "212 GB free", 0.1)];
        let shared = |all: &[(&'static str, &'static str, f64)]| {
            let widths = [("CPU", 4), ("Memory", 8), ("GPU", 4), ("Disk", 11)];
            Meters::new(all.iter().map(|(name, said, share)| Meter::new(*name, *said, *share))).widths(widths)
        };
        vec![
            shown!(self, '2', "A container", Meters::new(all())),
            shown!(self, '2', "The same, one under the other", Meters::new(all()).stand(Stand::Stacked)),
            shown!(self, '2', "Two of its figures, one not known", {
                Meters::new([Meter::new("CPU", "idle", 0.0), Meter::new("GPU", "not known", None)])
            }),
            shown!(self, '2', "An allowance", Meters::new([Meter::new("Used", "$4.20 of $15", 0.28)])),
            shown!(self, '2', "A machine, in the columns of the next one", shared(&machine)),
            shown!(self, '2', "Its container, which has no GPU", shared(&container)),
        ]
    }

    fn slots(&self) -> Vec<Shown> {
        let [first, second, third] = [Color::Cyan, Color::Magenta, Color::Blue].map(|colour| self.colour(colour));
        let jobs = [Held::new("alpha", 4, first), Held::new("their-app", 3, second), Held::new("beta", 1, third)];
        vec![
            shown!(self, '3', "Workers held by three jobs", Slots::new(12, 4, jobs)),
            shown!(self, '3', "Runners of another machine", Slots::new(4, 2, [Held::new("lantern", 1, first)])),
            shown!(self, '3', "The same, when it can't be read", Slots::new(4, None, [])),
        ]
    }

    fn charts(&self) -> Vec<Shown> {
        let wave = |nth: u32| f64::from(nth * 7 % 11) * 0.7 + if nth % 23 > 18 { 14.0 } else { 1.0 };
        let steps: Vec<_> = (0..90).map(|nth| (nth != 60).then(|| wave(nth))).collect();
        let full = |steps: &[Option<f64>]| Chart::new(steps.to_vec()).full(12.0, self.colour(Color::Yellow));
        let shown = full(&steps).shown(self.width);
        let load = full(&steps[steps.len() - shown..]).ends("Load 4.5   full at 12", format!("last {} min", shown / 6));
        let runs = [Some(0.0), Some(41.0), Some(63.0), Some(18.0)];
        let days = Chart::new([None; 26].into_iter().chain(runs)).spread().ends("25 Nov", "today");
        let failed = [None; 27].into_iter().chain([Some(3.0), Some(21.0), None]);
        let opened = Chart::new([5.0, 14.0, 70.0, 31.0, 9.0].map(Some)).full(12.0, self.colour(Color::Yellow));
        let opened = opened.fill().follow().ends("Load 9.0   full at 12", "last 50s");
        vec![
            shown!(self, '4', "Load, each 10 s", load),
            shown!(self, '4', "Runs a day, and the failed of them", days.part(failed, self.colour(Color::Red))),
            shown!(self, '4', "Load since a moment ago, on a scale that follows its peak", opened),
        ]
    }

    fn parts(&self) -> Vec<Shown> {
        let [first, second, third] = [Color::Cyan, Color::Magenta, Color::Blue].map(|colour| self.colour(colour));
        let room = Parts::new([
            Part::new("containers", "12.4 GB", 12.4).style(first),
            Part::new("machines", "not known", None),
            Part::new("images", "31 GB", 31.0).shaded(18.0).style(second),
            Part::new("volumes", "0.2 GB", 0.2).style(third),
        ]);
        vec![shown!(self, '5', "Room by kind, shaded what could go", room)]
    }

    fn rows(&self) -> Vec<Shown> {
        let bold = Style::new().add_modifier(Modifier::BOLD);
        let (dim, [good, bad, busy]) =
            (self.tones().dim, [Color::Green, Color::Red, Color::Cyan].map(|c| self.colour(c)));
        let mark = |mark: &'static str, style| Cell::said(Span::styled(mark, style));
        let name = |name: &'static str| Cell::said(Span::styled(name, bold));
        let columns = |all: &[(Kind, u8)]| all.iter().map(|(kind, rank)| Column::new(*kind, *rank)).collect::<Vec<_>>();

        let job = |app, doing, full, hollow, cores, time| {
            let status = if full > 0 { mark("⠋", busy) } else { mark("○", dim) };
            let slots = Cell::Slots { full, hollow, style: busy };
            vec![status, name(app), Cell::said(doing), slots, cores, Cell::said(time)]
        };
        let jobs = vec![
            job("alpha", "check", 4, 0, Cell::said("3.4"), "2m 05s"),
            job("their-app", "vitest", 3, 0, Cell::Unknown, "48s"),
            job("beta", "cargo test", 0, 6, Cell::Nothing, "1h 30m"),
        ];
        let kinds =
            [(Kind::Status, 9), (Kind::Text, 8), (Kind::Text, 3), (Kind::Slots, 2), (Kind::Amount, 1), (Kind::Time, 4)];
        let jobs = Rows::new(columns(&kinds), jobs).tones(self.tones());
        let (mut chosen, theme) = (self.chosen.clone(), Theme::default());
        chosen.set_len(3);
        let height = jobs.height(self.width);
        let draw = move |f: &mut Frame, area: Rect| {
            list::draw_lines(f, area, &mut chosen.clone(), jobs.lines(area.width), &theme);
        };

        let account = |status, app, share: Option<(f64, &'static str)>, read| {
            let meter =
                share.map_or(Cell::Unknown, |(share, _)| Cell::Meter(share, if share > 0.9 { bad } else { dim }));
            let used = share.map_or(Cell::Unknown, |(_, used)| Cell::said(used));
            vec![status, name(app), meter, used, Cell::said(Span::styled(read, dim))]
        };
        let accounts = vec![
            account(mark("●", good), "harbor", Some((0.28, "$4.20 of $15")), "2m ago"),
            account(mark("✕", bad), "lantern", Some((1.0, "$15 of $15")), "2m ago"),
            account(mark("?", self.tones().unknown), "workshop", None, "3d ago"),
        ];
        let kinds = [(Kind::Status, 9), (Kind::Text, 8), (Kind::Meter, 2), (Kind::Amount, 3), (Kind::Time, 1)];
        let accounts = Rows::new(columns(&kinds), accounts);

        let project =
            |status, app, check, way| vec![status, name(app), Cell::said(check), Cell::said(Span::styled(way, dim))];
        let projects = vec![
            project(mark("●", good), "alpha", "Passed 3h ago", "2 on the way"),
            project(mark("✕", bad), "beta", "Failed 2h ago", ""),
        ];
        let kinds = [(Kind::Status, 9), (Kind::Text, 8), (Kind::Text, 3), (Kind::Time, 1)];
        let projects = Rows::new(columns(&kinds), projects);

        let spent = |app, minutes, time, share| {
            vec![name(app), Cell::Bar(minutes, dim), Cell::said(time), Cell::said(Span::styled(share, dim))]
        };
        let spent = vec![
            spent("Checks", 312.0, "5h 12m", "61%"),
            spent("Review", 194.0, "3h 14m", "38%"),
            spent("Landing", 2.0, "2m", "0%"),
        ];
        let kinds = [(Kind::Text, 8), (Kind::Bar, 3), (Kind::Time, 4), (Kind::Amount, 1)];
        vec![
            Shown { page: '6', title: "Running jobs (↑↓ choose)", height, draw: Box::new(draw) },
            shown!(self, '6', "Accounts", accounts),
            shown!(self, '6', "Projects", projects),
            shown!(self, '6', "Where the time went", Rows::new(columns(&kinds), spent)),
        ]
    }

    fn stages(&self) -> Vec<Shown> {
        use Step::{Ahead, Failed, Here, Skipped, Stopped, Unknown};
        let [slow, bad] = [Color::Yellow, Color::Red].map(|colour| self.colour(colour));
        let done = Step::done;
        let ticket = [
            ("Build", "Build"),
            ("Check", "Check"),
            ("Review", "Rev."),
            ("Mend", "Mend"),
            ("Landed", "Land"),
            ("In use", "Used"),
        ];
        let tickets = vec![
            Thing::new("Print the bill", "waits for the owner 23h · 12k", [Stopped]).alarm(slow),
            Thing::new("Pay by card", "19m · 132k", [done("42m"), Skipped, done("7m"), Here]),
            Thing::new("Search by name", "1m · 88k", [done("40m"), done("9m"), Here, done("12m")]),
            Thing::new("Open the doors", "not in use yet 5m", [done("12m"), Skipped, done("5m"), done("17m"), Stopped]),
        ];
        let release = [("Check", "Check"), ("Go", "Go"), ("Out", "Out"), ("Confirmed", "Conf.")];
        let releases = vec![
            Thing::new("alpha 1.4.2", "confirmed", [done("6m"), done("2h10m"), done("40s"), done("9m")]),
            Thing::new("beta 0.9.0", "waits for a go 3h", [done("4m"), Stopped]),
            Thing::new("harbor 2.0.1", "goes out 20s", [done("5m"), Skipped, Here]),
        ];
        let run = [("Queued", "Wait"), ("Set-up", "Set"), ("Tests", "Tests"), ("Done", "Done")];
        let runs = vec![
            Thing::new("lantern · fix-login", "failed after 3m", [done("12s"), done("40s"), Failed, Ahead]).alarm(bad),
            Thing::new("lantern · main", "1m of tests", [done("9s"), Step::Done(None), Here]),
            Thing::new("workshop · main", "doesn't answer", [done("8s"), Unknown, Unknown, Unknown]),
        ];
        vec![
            shown!(self, '7', "Tickets", Stages::new(ticket, tickets)),
            shown!(self, '7', "Releases", Stages::new(release, releases)),
            shown!(self, '7', "Runs", Stages::new(run, runs)),
        ]
    }

    fn draw(&mut self, f: &mut Frame) {
        let area = f.area();
        // Two beside each other where a window is wide and low.
        let columns = if area.width >= 120 { 2 } else { 1 };
        self.width = (area.width / columns).saturating_sub(4);
        let all =
            [self.numbers(), self.meters(), self.slots(), self.charts(), self.parts(), self.rows(), self.stages()];
        let is_all = self.page == 'a';
        let all = all.into_iter().flat_map(|page| page.into_iter().take(if is_all { 2 } else { usize::MAX }));
        let shown: Vec<Shown> = all.filter(|one| is_all || one.page == self.page).collect();
        let (mut column, mut y) = (0, 0);
        let bottom = area.height.saturating_sub(1);
        for Shown { title, height, draw, .. } in shown {
            if y > 0 && y + 1 + height > bottom && column + 1 < columns {
                (column, y) = (column + 1, 0);
            }
            if y + 1 >= bottom {
                break;
            }
            let x = 2 + column * (area.width / columns);
            let rule = "─".repeat(usize::from(self.width).saturating_sub(title.chars().count() + 1));
            let title = Line::from(vec![
                Span::styled(title, self.tones().text),
                Span::styled(format!(" {rule}"), self.tones().faint),
            ]);
            f.render_widget(title, Rect::new(x, y, self.width, 1));
            let height = height.min(bottom - y - 1);
            draw(f, Rect::new(x, y + 1, self.width, height));
            y += height + 2;
        }
        let keys = KEYS.iter().flat_map(|(key, what)| {
            let style = if *key == self.page { Modifier::BOLD | Modifier::UNDERLINED } else { Modifier::BOLD };
            [Span::styled(key.to_string(), style), Span::raw(format!(" {what} "))]
        });
        let more = [Span::styled("c", Modifier::BOLD), Span::raw(" hue")];
        let keys = Line::from_iter(keys.chain(more));
        f.render_widget(keys, Rect::new(area.x, bottom, area.width, 1).intersection(area));
    }
}

fn main() -> std::io::Result<()> {
    let mut gallery = Gallery { page: 'a', has_colour: true, chosen: List::new(3), width: 0 };
    tui_story::ratatui::run(|terminal| {
        loop {
            terminal.draw(|f| gallery.draw(f))?;
            let Event::Key(key) = event::read()? else { continue };
            let at = gallery.chosen.selected().unwrap_or(0);
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Char('c') => gallery.has_colour = !gallery.has_colour,
                KeyCode::Down | KeyCode::Char('j') => gallery.chosen.select(at + 1),
                KeyCode::Up | KeyCode::Char('k') => gallery.chosen.select(at.saturating_sub(1)),
                KeyCode::Char(page) if KEYS.iter().any(|(key, _)| *key == page) => gallery.page = page,
                _ => {}
            }
        }
    })
}
