//! Makes new mazes. Every maze that comes out of here has a way from the start to the goal.

use crate::grid::{Grid, Tile};
use crate::race::Race;
use crate::rng::Rng;
use crate::search::Search;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Maze,
    Caves,
    Swamp,
    Empty,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Maze, Self::Caves, Self::Swamp, Self::Empty];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Maze => "Maze",
            Self::Caves => "Caves",
            Self::Swamp => "Swamp",
            Self::Empty => "Empty",
        }
    }
}

/// Even sizes are rounded up, because corridors and walls take turns.
pub fn maze(kind: Kind, width: usize, height: usize, rng: &mut Rng) -> Grid {
    let mut grid = Grid::new(width.max(7) | 1, height.max(7) | 1);
    let puddles = 2 + grid.area() / 260;
    match kind {
        Kind::Empty => {}
        Kind::Maze => {
            carve_corridors(&mut grid, rng);
            open_shortcuts(&mut grid, rng);
            for n in 0..puddles {
                puddle(&mut grid, if n % 2 == 0 { Tile::Mud } else { Tile::Water }, rng);
            }
        }
        Kind::Caves => {
            hollow_out(&mut grid, rng);
            for n in 0..puddles {
                puddle(&mut grid, if n % 2 == 0 { Tile::Water } else { Tile::Mud }, rng);
            }
            dig_to_the_goal(&mut grid);
        }
        Kind::Swamp => {
            flood(&mut grid, rng);
            dig_to_the_goal(&mut grid);
        }
    }
    grid
}

/// The maze for the start. It should show the idea at first sight, so it is the clearest one of
/// forty: BFS falls for a route through mud or water, and A* gets along with few tiles.
pub fn opening_maze(width: usize, height: usize, rng: &mut Rng) -> Grid {
    let mazes = (0..40).map(|_| maze(Kind::Maze, width, height, rng));
    mazes.min_by_key(how_alike).expect("forty mazes")
}

/// How little the three differ in this maze: whether BFS found a cheapest route too, and how many
/// percent of Dijkstra's tiles A* had to check.
fn how_alike(grid: &Grid) -> (bool, u32) {
    let mut race = Race::new(grid);
    race.run_to_the_end(grid);
    let [a_star, dijkstra, bfs] = race.lanes();
    let cost = |lane: &Search| lane.route().map(|route| route.cost);
    (cost(bfs) == cost(dijkstra), 100 * a_star.count() / dijkstra.count().max(1))
}

/// Walks around at random and digs, and goes back whenever it is stuck. There is exactly one way
/// between any two places of the result.
fn carve_corridors(grid: &mut Grid, rng: &mut Rng) {
    for tile in 0..grid.area() {
        grid.set(tile, Tile::Wall);
    }
    let first = grid.start();
    let mut dug = vec![false; grid.area()];
    dug[first] = true;
    let mut path = vec![first];
    while let Some(&here) = path.last() {
        let (x, y) = grid.position(here);
        let mut options = [(0, 0); 4];
        let mut count = 0;
        for (dx, dy) in [(0isize, -2isize), (2, 0), (0, 2), (-2, 0)] {
            let (Some(to_x), Some(to_y)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else { continue };
            if to_x < grid.width() && to_y < grid.height() && !dug[grid.index(to_x, to_y)] {
                options[count] = (to_x, to_y);
                count += 1;
            }
        }
        if count == 0 {
            path.pop();
            continue;
        }
        let (to_x, to_y) = options[rng.below(count)];
        let next = grid.index(to_x, to_y);
        grid.set(grid.index(usize::midpoint(x, to_x), usize::midpoint(y, to_y)), Tile::Floor);
        grid.set(next, Tile::Floor);
        dug[next] = true;
        path.push(next);
    }
}

/// Knocks out some walls between two corridors. Without this there would be only one way to the
/// goal, and nothing to choose from.
fn open_shortcuts(grid: &mut Grid, rng: &mut Rng) {
    for _ in 0..grid.area() / 14 {
        let (x, y) = (1 + rng.below(grid.width() - 2), 1 + rng.below(grid.height() - 2));
        let open = |x, y| grid.tile(grid.index(x, y)) != Tile::Wall;
        let across = open(x - 1, y) && open(x + 1, y) && !open(x, y - 1) && !open(x, y + 1);
        let along = open(x, y - 1) && open(x, y + 1) && !open(x - 1, y) && !open(x + 1, y);
        if across || along {
            grid.set(grid.index(x, y), Tile::Floor);
        }
    }
}

/// Starts with noise and lets every tile follow the majority around it, a few times.
fn hollow_out(grid: &mut Grid, rng: &mut Rng) {
    let (width, height) = (grid.width(), grid.height());
    let mut solid: Vec<bool> = (0..grid.area()).map(|_| rng.chance(43)).collect();
    for _ in 0..4 {
        solid = (0..grid.area())
            .map(|tile| {
                let (x, y) = grid.position(tile);
                let mut walls = 0;
                for near_y in y as isize - 1..=y as isize + 1 {
                    for near_x in x as isize - 1..=x as isize + 1 {
                        let inside = (0..width as isize).contains(&near_x) && (0..height as isize).contains(&near_y);
                        walls += usize::from(!inside || solid[near_y as usize * width + near_x as usize]);
                    }
                }
                walls >= 5
            })
            .collect();
    }
    for (tile, solid) in solid.into_iter().enumerate() {
        if solid {
            grid.set(tile, Tile::Wall);
        }
    }
}

/// Soft hills of random height: the lowest places are water, the next ones mud.
fn flood(grid: &mut Grid, rng: &mut Rng) {
    const SPACING: usize = 5;
    let columns = grid.width() / SPACING + 2;
    let rows = grid.height() / SPACING + 2;
    let heights: Vec<f32> = (0..columns * rows).map(|_| rng.below(1000) as f32 / 1000.0).collect();
    for tile in 0..grid.area() {
        let (x, y) = grid.position(tile);
        let (column, row) = (x / SPACING, y / SPACING);
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        let (u, v) = (smooth((x % SPACING) as f32 / SPACING as f32), smooth((y % SPACING) as f32 / SPACING as f32));
        let corner = |dx: usize, dy: usize| heights[(row + dy) * columns + column + dx];
        let top = corner(0, 0) * (1.0 - u) + corner(1, 0) * u;
        let bottom = corner(0, 1) * (1.0 - u) + corner(1, 1) * u;
        let height = top * (1.0 - v) + bottom * v;
        let kind = if rng.chance(9) {
            Tile::Wall
        } else if height < 0.36 {
            Tile::Water
        } else if height < 0.52 {
            Tile::Mud
        } else {
            Tile::Floor
        };
        grid.set(tile, kind);
    }
}

fn puddle(grid: &mut Grid, kind: Tile, rng: &mut Rng) {
    let center = rng.below(grid.area());
    let radius = 2 + rng.below(3) as u32;
    for tile in 0..grid.area() {
        if grid.tile(tile) == Tile::Floor && grid.distance(tile, center) <= radius {
            grid.set(tile, kind);
        }
    }
}

/// If the goal cannot be reached, digs a tunnel from it to the nearest place that can.
fn dig_to_the_goal(grid: &mut Grid) {
    let mut reached = vec![false; grid.area()];
    reached[grid.start()] = true;
    let mut todo = vec![grid.start()];
    while let Some(tile) = todo.pop() {
        for next in grid.neighbors(tile) {
            if !reached[next] && grid.tile(next) != Tile::Wall {
                reached[next] = true;
                todo.push(next);
            }
        }
    }
    let nearest = (0..grid.area()).filter(|&t| reached[t]).min_by_key(|&t| grid.distance(t, grid.goal()));
    let (to_x, to_y) = grid.position(nearest.unwrap_or(grid.start()));
    let (mut x, mut y) = grid.position(grid.goal());
    while (x, y) != (to_x, to_y) {
        if x == to_x {
            y = if y < to_y { y + 1 } else { y - 1 };
        } else {
            x = if x < to_x { x + 1 } else { x - 1 };
        }
        let tile = grid.index(x, y);
        if grid.tile(tile) == Tile::Wall {
            grid.set(tile, Tile::Floor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corridors_form_a_perfect_maze() {
        for seed in 0..40 {
            let mut grid = Grid::new(21, 15);
            carve_corridors(&mut grid, &mut Rng::new(seed));
            let open: Vec<_> = (0..grid.area()).filter(|&t| grid.tile(t) != Tile::Wall).collect();
            let doors: usize =
                open.iter().map(|&t| grid.neighbors(t).filter(|&n| grid.tile(n) != Tile::Wall).count()).sum();
            // Connected and without a single loop: one link less than there are tiles.
            assert_eq!(doors / 2, open.len() - 1, "seed {seed}");
            assert_eq!(open.len(), 2 * (10 * 7) - 1, "every room is dug, seed {seed}");
        }
    }

    #[test]
    fn every_maze_can_be_solved() {
        let sizes = [(7, 7), (9, 31), (31, 9), (31, 39), (64, 40)];
        for seed in 0..400 {
            let (width, height) = sizes[seed as usize % sizes.len()];
            for kind in Kind::ALL {
                let grid = maze(kind, width, height, &mut Rng::new(seed));
                let mut race = Race::new(&grid);
                race.run_to_the_end(&grid);
                assert!(race.place(0).is_some(), "{kind:?} {width} x {height}, seed {seed}");
            }
        }
    }

    #[test]
    fn the_opening_maze_shows_the_difference() {
        for (width, height) in [(11, 15), (23, 9), (21, 19), (35, 27)] {
            for seed in 0..100 {
                let (bfs_was_lucky, share) = how_alike(&opening_maze(width, height, &mut Rng::new(seed)));
                assert!(!bfs_was_lucky, "{width} x {height}, seed {seed}");
                assert!(share < 90, "A* checked {share}% of the tiles, {width} x {height}, seed {seed}");
            }
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_maze() {
        for kind in Kind::ALL {
            assert_eq!(maze(kind, 31, 21, &mut Rng::new(5)), maze(kind, 31, 21, &mut Rng::new(5)));
        }
        assert_ne!(maze(Kind::Maze, 31, 21, &mut Rng::new(5)), maze(Kind::Maze, 31, 21, &mut Rng::new(6)));
    }
}
