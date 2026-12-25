//! The window: scoreboard on top, one lane for each runner, tools to draw with.

use crate::board::Board;
use crate::generate::{self, Kind};
use crate::grid::{Grid, Tile};
use crate::race::Race;
use crate::rng::Rng;
use crate::search::{Algorithm, Search};
use crate::theme::{self, Look};
use egui::{
    Align2, Color32, CursorIcon, Key, Painter, Pos2, Rect, Role, Sense, TextureHandle, Ui, WidgetInfo, pos2, vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nobody has moved yet.
    Ready,
    Running,
    Paused,
    /// All three are done. Changes to the maze are solved again at once.
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Paint(Tile),
    Erase,
}

impl Tool {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Paint(Tile::Wall), "Wall"),
        (Self::Paint(Tile::Mud), "Mud"),
        (Self::Paint(Tile::Water), "Water"),
        (Self::Erase, "Erase"),
    ];
}

/// What the pointer holds while it is pressed on a board.
#[derive(Clone, Copy)]
enum Hold {
    Brush(Tile),
    Start,
    Goal,
}

/// The size of a tile in points. The window decides how many of them fit.
const SIZES: [(&str, f32); 3] = [("S", 24.0), ("M", 15.0), ("L", 9.0)];
const SPEEDS: [(&str, f32); 3] = [("1x", 50.0), ("3x", 150.0), ("10x", 500.0)];

pub struct MazeRace {
    grid: Grid,
    race: Race,
    phase: Phase,
    tool: Tool,
    kind: Kind,
    size: usize,
    /// Tiles that each runner checks in a second.
    speed: f32,
    /// Time that was not enough for a whole round yet, in rounds.
    due: f32,
    /// How many tiles of its route each runner has walked.
    walked: [f32; 3],
    hold: Option<(Hold, usize)>,
    rng: Rng,
    /// Where one maze has room, once that is known.
    room: Option<egui::Vec2>,
    track: TextureHandle,
}

impl MazeRace {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_seed(&cc.egui_ctx, seed_from_clock())
    }

    pub fn with_seed(ctx: &egui::Context, seed: u64) -> Self {
        let grid = Grid::new(7, 7);
        Self {
            race: Race::new(&grid),
            grid,
            phase: Phase::Ready,
            tool: Tool::Paint(Tile::Wall),
            kind: Kind::Maze,
            size: 1,
            speed: SPEEDS[1].1,
            due: 0.0,
            walked: [0.0; 3],
            hold: None,
            rng: Rng::new(seed),
            room: None,
            track: theme::install(ctx),
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn race(&self) -> &Race {
        &self.race
    }

    fn new_maze(&mut self, kind: Kind) {
        let Some((width, height)) = self.fitting_size() else { return };
        self.kind = kind;
        self.grid = generate::maze(kind, width, height, &mut self.rng);
        self.back_to_start();
    }

    /// How many tiles fit into the window, in odd numbers. `None` as long as nobody knows.
    fn fitting_size(&self) -> Option<(usize, usize)> {
        let room = self.room?;
        let tile = SIZES[self.size].1;
        let odd = |points: f32, least: usize| {
            let count = (points / tile).round() as usize;
            (count - usize::from(count.is_multiple_of(2))).max(least)
        };
        Some((odd(room.x, 11), odd(room.y, 9)))
    }

    fn back_to_start(&mut self) {
        self.race = Race::new(&self.grid);
        self.phase = Phase::Ready;
        self.walked = [0.0; 3];
        self.due = 0.0;
    }

    /// After a drawing. A finished race is solved again right away, so results follow the pointer.
    fn maze_changed(&mut self) {
        if self.phase == Phase::Done {
            self.race = Race::new(&self.grid);
            self.race.run_to_the_end(&self.grid);
            self.walked = [f32::MAX; 3];
        } else {
            self.back_to_start();
        }
    }

    fn press_main(&mut self) {
        self.phase = match self.phase {
            Phase::Ready | Phase::Paused => Phase::Running,
            Phase::Running => Phase::Paused,
            Phase::Done => {
                self.back_to_start();
                Phase::Running
            }
        };
    }

    fn step(&mut self) {
        if self.phase != Phase::Done {
            self.phase = if self.race.step(&self.grid) { Phase::Paused } else { Phase::Done };
        }
    }

    /// Moves the race on by the time since the last picture.
    fn advance(&mut self, seconds: f32) {
        if self.phase == Phase::Running {
            self.due += seconds * self.speed;
            while self.due >= 1.0 && self.phase == Phase::Running {
                self.due -= 1.0;
                if !self.race.step(&self.grid) {
                    self.phase = Phase::Done;
                }
            }
        }
        for (walked, lane) in self.walked.iter_mut().zip(self.race.lanes()) {
            if let Some(route) = lane.route() {
                let length = route.steps() as f32;
                *walked = (*walked + seconds * (length / 0.9).max(24.0)).min(length);
            }
        }
    }

    fn is_moving(&self) -> bool {
        self.phase == Phase::Running
            || self
                .walked
                .iter()
                .zip(self.race.lanes())
                .any(|(&walked, lane)| lane.route().is_some_and(|route| walked < route.steps() as f32))
    }

    fn shortcuts(&mut self, ui: &Ui) {
        let pressed = |key| ui.input(|input| input.key_pressed(key));
        // A focused button already answers to the space bar.
        if pressed(Key::Space) && ui.memory(|memory| memory.focused().is_none()) {
            self.press_main();
        }
        if pressed(Key::ArrowRight) && self.phase != Phase::Running {
            self.step();
        }
        if pressed(Key::N) {
            self.new_maze(self.kind);
        }
        for (key, (tool, _)) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4].into_iter().zip(Tool::ALL) {
            if pressed(key) {
                self.tool = tool;
            }
        }
    }

    fn status(&self, wide: bool) -> String {
        match self.phase {
            Phase::Ready if wide => {
                "Draw on any lane, the other two copy it. Drag the runner or the flag to move them.".to_owned()
            }
            Phase::Ready => "Draw on any lane, then press Race.".to_owned(),
            Phase::Running | Phase::Paused => format!("Each runner has checked {} tiles.", self.race.rounds()),
            Phase::Done => self.race.verdict().unwrap_or_default(),
        }
    }

    fn main_button(&mut self, ui: &Ui, rect: Rect) {
        let text = match self.phase {
            Phase::Ready => "RACE",
            Phase::Running => "PAUSE",
            Phase::Paused => "GO ON",
            Phase::Done => "AGAIN",
        };
        if theme::button(ui, rect, text, Look::Main, true).clicked() {
            self.press_main();
        }
    }

    fn step_and_reset(&mut self, ui: &Ui, step: Rect, reset: Rect) {
        let waiting = matches!(self.phase, Phase::Ready | Phase::Paused);
        if theme::button(ui, step, "Step", Look::Plain, waiting).clicked() {
            self.step();
        }
        if theme::button(ui, reset, "Reset", Look::Plain, self.phase != Phase::Ready).clicked() {
            self.back_to_start();
        }
    }

    fn tools(&mut self, ui: &Ui, places: [Rect; 4]) {
        for ((tool, name), rect) in Tool::ALL.into_iter().zip(places) {
            if theme::button(ui, rect, name, Look::Choice { chosen: self.tool == tool }, true).clicked() {
                self.tool = tool;
            }
        }
    }

    fn mazes(&mut self, ui: &Ui, places: [Rect; 4]) {
        for (kind, rect) in Kind::ALL.into_iter().zip(places) {
            if theme::button(ui, rect, kind.name(), Look::Plain, true).clicked() {
                self.new_maze(kind);
            }
        }
    }

    fn sizes(&mut self, ui: &Ui, places: [Rect; 3]) {
        for (n, ((name, _), rect)) in SIZES.into_iter().zip(places).enumerate() {
            if theme::button(ui, rect, name, Look::Choice { chosen: self.size == n }, true).clicked() && self.size != n
            {
                self.size = n;
                self.new_maze(self.kind);
            }
        }
    }

    fn speeds(&mut self, ui: &Ui, places: [Rect; 3]) {
        for ((name, speed), rect) in SPEEDS.into_iter().zip(places) {
            if theme::button(ui, rect, name, Look::Choice { chosen: self.speed == speed }, true).clicked() {
                self.speed = speed;
            }
        }
    }

    /// Landscape: scoreboard, one row of tools, three lanes next to each other.
    fn wide(&mut self, ui: &Ui, mut screen: Rect) {
        let painter = ui.painter();
        let mut top = theme::cut_top(&mut screen, 64.0);
        let mut tools = theme::cut_top(&mut screen, 46.0);
        painter.rect_filled(top.union(tools), 0.0, theme::NIGHT);

        top = top.shrink2(vec2(20.0, 12.0));
        let title = painter.text(top.left_center(), Align2::LEFT_CENTER, "MAZE RACE", theme::bold(40.0), theme::LINE);
        self.main_button(ui, theme::cut_right(&mut top, 124.0));
        theme::cut_right(&mut top, 10.0);
        let reset = theme::cut_right(&mut top, 70.0);
        theme::cut_right(&mut top, 8.0);
        let step = theme::cut_right(&mut top, 70.0);
        self.step_and_reset(ui, step, reset);
        top.min.x = title.right() + 28.0;
        top.max.x -= 24.0;
        paragraph(painter, top, &self.status(true), 15.5, theme::LINE, true);

        tools = tools.shrink2(vec2(20.0, 0.0));
        tools.max.y -= 12.0;
        let full = tools.width() >= 1040.0;
        let label = |tools: &mut Rect, text: &str| {
            if full {
                let rect = painter.text(tools.left_center(), Align2::LEFT_CENTER, text, theme::body(14.0), theme::DIM);
                theme::cut_left(tools, rect.width() + 10.0);
            }
        };
        let gap = if full { 26.0 } else { 14.0 };
        let button = if full { 66.0 } else { 58.0 };
        label(&mut tools, "Draw");
        let place = theme::cut_left(&mut tools, 4.0 * button + 12.0);
        self.tools(ui, theme::columns(place, 4.0));
        theme::cut_left(&mut tools, gap);
        label(&mut tools, "New");
        let place = theme::cut_left(&mut tools, 4.0 * button + 12.0);
        self.mazes(ui, theme::columns(place, 4.0));
        let place = theme::cut_right(&mut tools, 3.0 * 36.0 + 8.0);
        self.sizes(ui, theme::columns(place, 4.0));
        if full {
            theme::cut_right(&mut tools, 10.0);
            let rect = painter.text(tools.right_center(), Align2::RIGHT_CENTER, "Size", theme::body(14.0), theme::DIM);
            theme::cut_right(&mut tools, rect.width());
        }
        theme::cut_right(&mut tools, gap);
        let place = theme::cut_right(&mut tools, 3.0 * 42.0 + 8.0);
        self.speeds(ui, theme::columns(place, 4.0));
        if full {
            theme::cut_right(&mut tools, 10.0);
            painter.text(tools.right_center(), Align2::RIGHT_CENTER, "Speed", theme::body(14.0), theme::DIM);
        }

        theme::paint_track(painter, screen, &self.track);
        let low = screen.height() < 420.0;
        let (head, foot) = if low { (44.0, 34.0) } else { (104.0, 116.0) };
        let lanes = theme::columns::<3>(screen, 0.0);
        let area = lanes[0].shrink2(vec2(24.0, 0.0));
        self.make_room(vec2(area.width(), area.height() - head - foot));
        for (n, lane) in lanes.into_iter().enumerate() {
            if n > 0 {
                painter.vline(lane.left(), lane.y_range(), (5.0, theme::LINE));
            }
            let mut inner = lane.shrink2(vec2(24.0, 0.0));
            let head = theme::cut_top(&mut inner, head);
            let foot = theme::cut_bottom(&mut inner, foot);
            let name = if low {
                self.small_results(painter, foot, n);
                self.small_head(painter, head, n)
            } else {
                self.results(painter, foot, n);
                self.head(painter, head, n)
            };
            self.board(ui, inner, n);
            let height = if low { 26.0 } else { 36.0 };
            self.bib(painter, pos2(name.right() + height * 1.15, name.center().y), height, n);
        }
    }

    /// Portrait: the lanes lie on top of each other and the tools are in reach of the thumb.
    fn tall(&mut self, ui: &Ui, mut screen: Rect) {
        let painter = ui.painter();
        let mut top = theme::cut_top(&mut screen, 96.0);
        painter.rect_filled(top, 0.0, theme::NIGHT);
        top = top.shrink2(vec2(12.0, 0.0));
        let status = theme::cut_bottom(&mut top, 42.0);
        top = top.shrink2(vec2(0.0, 7.0));
        painter.text(top.left_center(), Align2::LEFT_CENTER, "MAZE RACE", theme::bold(28.0), theme::LINE);
        self.main_button(ui, theme::cut_right(&mut top, 92.0));
        theme::cut_right(&mut top, 8.0);
        self.speeds(ui, theme::columns(theme::cut_right(&mut top, 124.0), 4.0));
        paragraph(painter, status, &self.status(false), 14.0, theme::LINE, false);

        let bottom = theme::cut_bottom(&mut screen, 100.0);
        painter.rect_filled(bottom, 0.0, theme::NIGHT);
        let [first, second] = theme::rows(bottom.shrink2(vec2(12.0, 8.0)), 6.0);
        self.tools(ui, theme::columns(first, 6.0));
        self.mazes(ui, theme::columns(second, 6.0));

        theme::paint_track(painter, screen, &self.track);
        let lanes = theme::rows::<3>(screen, 0.0);
        const HEAD: f32 = 32.0;
        self.make_room(vec2(lanes[0].width() - 24.0, lanes[0].height() - HEAD - 10.0));
        for (n, lane) in lanes.into_iter().enumerate() {
            if n > 0 {
                painter.hline(lane.x_range(), lane.top(), (4.0, theme::LINE));
            }
            let mut inner = lane.shrink2(vec2(12.0, 0.0));
            let head = theme::cut_top(&mut inner, HEAD);
            theme::cut_bottom(&mut inner, 10.0);
            let name = self.small_head(painter, head, n);
            self.small_results(painter, head, n);
            self.board(ui, inner, n);
            self.bib(painter, pos2(name.right() + 30.0, head.center().y), 25.0, n);
        }
    }

    /// The first maze waits until the size of the window is known.
    fn make_room(&mut self, room: egui::Vec2) {
        let first = self.room.replace(room).is_none();
        if first && let Some((width, height)) = self.fitting_size() {
            self.grid = generate::opening_maze(width, height, &mut self.rng);
            self.back_to_start();
        }
    }

    fn head(&self, painter: &Painter, mut rect: Rect, lane: usize) -> Rect {
        let algorithm = Algorithm::ALL[lane];
        let number = painter.text(
            rect.left_center() + vec2(0.0, -1.0),
            Align2::LEFT_CENTER,
            (lane + 1).to_string(),
            theme::bold(92.0),
            theme::LINE,
        );
        rect.min.x = number.right() + 16.0;
        let at = pos2(rect.left(), rect.top() + 34.0);
        let name = painter.text(at, Align2::LEFT_CENTER, algorithm.name(), theme::bold(38.0), theme::LINE);
        let text = match algorithm {
            Algorithm::AStar => "Heads for the goal, and still finds a cheapest route",
            Algorithm::Dijkstra => "Cheapest tiles first, in every direction",
            Algorithm::Bfs => "Fewest steps first, blind to mud and water",
        };
        paragraph(painter, rect.with_min_y(rect.top() + 54.0), text, 15.0, theme::LINE, false);
        name
    }

    fn small_head(&self, painter: &Painter, rect: Rect, lane: usize) -> Rect {
        let text = format!("{}  {}", lane + 1, Algorithm::ALL[lane].name());
        painter.text(rect.left_center(), Align2::LEFT_CENTER, text, theme::bold(23.0), theme::LINE)
    }

    fn small_results(&self, painter: &Painter, rect: Rect, lane: usize) {
        let search = &self.race.lanes()[lane];
        let mut text = format!("{} checked", search.count());
        if let Some(route) = search.route() {
            text = format!("{text}   cost {}   {} steps", route.cost, route.steps());
        } else if search.outcome().is_some() {
            text = format!("{text}   no route");
        }
        painter.text(rect.right_center(), Align2::RIGHT_CENTER, text, theme::body(14.5), theme::LINE);
    }

    fn results(&self, painter: &Painter, rect: Rect, lane: usize) {
        let search = &self.race.lanes()[lane];
        let most = self.race.lanes().iter().map(Search::count).max().unwrap_or(0).max(1);
        let bar = Rect::from_min_size(rect.min + vec2(0.0, 16.0), vec2(rect.width(), 7.0));
        painter.rect_filled(bar, 0.0, theme::LINE.gamma_multiply(0.28));
        let share = search.count() as f32 / most as f32;
        painter.rect_filled(bar.with_max_x(bar.left() + bar.width() * share), 0.0, theme::LINE);

        let route = search.route();
        let number = |value: Option<usize>| value.map_or_else(|| "-".to_owned(), |value| value.to_string());
        let stats = [
            (search.count().to_string(), "tiles checked"),
            (number(route.map(|route| route.cost as usize)), "route cost"),
            (number(route.map(|route| route.steps())), "steps"),
        ];
        for (rect, (value, label)) in theme::columns::<3>(rect.with_min_y(bar.bottom()), 12.0).into_iter().zip(stats) {
            painter.text(rect.min + vec2(0.0, 32.0), Align2::LEFT_CENTER, value, theme::bold(40.0), theme::LINE);
            painter.text(rect.min + vec2(0.0, 64.0), Align2::LEFT_CENTER, label, theme::body(14.0), theme::LINE);
        }
    }

    fn bib(&self, painter: &Painter, center: Pos2, height: f32, lane: usize) {
        if let Some(place) = self.race.place(lane) {
            theme::paint_bib(painter, center, height, ["1ST", "2ND", "3RD"][place - 1]);
        }
    }

    fn board(&mut self, ui: &Ui, area: Rect, lane: usize) {
        let board = Board::fit(area, &self.grid, ui.pixels_per_point());
        let id = ui.scope_id().with(("board", lane));
        let response = ui.interact(board.rect, id, Sense::click_and_drag());
        response.widget_info(|| {
            WidgetInfo::labeled(Role::Canvas, true, format!("Maze of {}", Algorithm::ALL[lane].name()))
        });

        // A quick flick can move and let go within one frame, so the release counts as well.
        let held = response.is_pointer_button_down_on();
        if (held || ui.input(|input| input.pointer.any_released()))
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.draw(&board, pos);
            if !held {
                self.hold = None;
            }
        }
        if let Some(pos) = response.hover_pos() {
            let movable = self.marker_at(&board, pos).is_some();
            ui.set_cursor_icon(if movable { CursorIcon::Grab } else { CursorIcon::Crosshair });
        }
        board.paint(ui.painter(), &self.grid, &self.race.lanes()[lane], self.walked[lane]);
    }

    fn marker_at(&self, board: &Board, pos: Pos2) -> Option<Hold> {
        let reach = board.marker_radius() + 5.0;
        let near = |tile| board.center(tile, &self.grid).distance(pos) <= reach;
        if near(self.grid.goal()) {
            Some(Hold::Goal)
        } else if near(self.grid.start()) {
            Some(Hold::Start)
        } else {
            None
        }
    }

    fn draw(&mut self, board: &Board, pos: Pos2) {
        let here = board.tile_at(pos, &self.grid);
        let (hold, last) = self.hold.unwrap_or_else(|| {
            let brush = match self.tool {
                // Drawing on something that is already there takes it away.
                Tool::Paint(kind) if self.grid.tile(here) != kind => kind,
                Tool::Paint(_) | Tool::Erase => Tile::Floor,
            };
            (self.marker_at(board, pos).unwrap_or(Hold::Brush(brush)), here)
        });
        self.hold = Some((hold, here));
        let changed = match hold {
            Hold::Start => self.grid.move_start(here),
            Hold::Goal => self.grid.move_goal(here),
            Hold::Brush(kind) => {
                let mut changed = false;
                for tile in line(&self.grid, last, here) {
                    changed |= self.grid.set(tile, kind);
                }
                changed
            }
        };
        if changed {
            self.maze_changed();
        }
    }
}

impl eframe::App for MazeRace {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

impl MazeRace {
    pub fn show(&mut self, ui: &mut Ui) {
        self.shortcuts(ui);
        self.advance(ui.input(|input| input.stable_dt).min(0.1));
        let screen = ui.max_rect();
        if screen.width() >= 700.0 || screen.width() > screen.height() {
            self.wide(ui, screen);
        } else {
            self.tall(ui, screen);
        }
        if self.is_moving() {
            ui.request_repaint();
        }
    }
}

/// Text that wraps inside a box: centered in it from top to bottom, or starting at the top. It gets
/// a little smaller if it does not fit.
fn paragraph(painter: &Painter, rect: Rect, text: &str, size: f32, color: Color32, middle: bool) {
    let layout = |size| painter.layout(text.to_owned(), theme::body(size), color, rect.width());
    let mut galley = layout(size);
    for less in [1.0, 2.0, 3.0] {
        if galley.size().y > rect.height() {
            galley = layout(size - less);
        }
    }
    let top = if middle { (rect.center().y - galley.size().y / 2.0).max(rect.top() - 6.0) } else { rect.top() };
    painter.galley(pos2(rect.left(), top), galley, color);
}

/// All tiles between two tiles. A fast pointer skips some, and this fills them in.
fn line(grid: &Grid, from: usize, to: usize) -> impl Iterator<Item = usize> + use<> {
    let ((x0, y0), (x1, y1)) = (grid.position(from), grid.position(to));
    let width = grid.width();
    let steps = x0.abs_diff(x1).max(y0.abs_diff(y1)).max(1);
    let between = move |a: usize, b: usize, n: usize| {
        (a as f32 + (b as f32 - a as f32) * n as f32 / steps as f32).round() as usize
    };
    (0..=steps).map(move |n| between(y0, y1, n) * width + between(x0, x1, n))
}

fn seed_from_clock() -> u64 {
    #[cfg(target_arch = "wasm32")]
    return eframe::web_sys::js_sys::Date::now() as u64;
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |time| time.as_millis() as u64)
}
