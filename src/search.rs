//! A*, Dijkstra and BFS.
//!
//! All three do the same thing: take the best tile out of a queue, look at its neighbors, put
//! them into the queue. They only disagree about what "best" means, and that is these two rules:
//!
//! |          | what a step costs     | how far is it still? |
//! |----------|-----------------------|----------------------|
//! | BFS      | always 1              | does not ask         |
//! | Dijkstra | what the tile costs   | does not ask         |
//! | A*       | what the tile costs   | straight distance    |
//!
//! So BFS finds the route with the fewest steps, even through deep water. Dijkstra finds the
//! cheapest route. A* finds a route that is just as cheap, and wastes less time on tiles that
//! lead away from the goal.

use crate::grid::{Grid, Tile};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    AStar,
    Dijkstra,
    Bfs,
}

impl Algorithm {
    pub const ALL: [Self; 3] = [Self::AStar, Self::Dijkstra, Self::Bfs];

    pub const fn name(self) -> &'static str {
        match self {
            Self::AStar => "A*",
            Self::Dijkstra => "Dijkstra",
            Self::Bfs => "BFS",
        }
    }

    fn step_cost(self, tile: Tile) -> Option<u32> {
        match self {
            Self::Bfs => tile.cost().map(|_| 1),
            Self::Dijkstra | Self::AStar => tile.cost(),
        }
    }

    /// The straight distance never overestimates, because no tile costs less than 1. That is what
    /// makes the route of A* a cheapest one.
    fn estimate(self, grid: &Grid, tile: usize) -> u32 {
        match self {
            Self::AStar => grid.distance(tile, grid.goal()),
            Self::Bfs | Self::Dijkstra => 0,
        }
    }
}

/// A finished route from the start to the goal, both included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub tiles: Vec<usize>,
    /// What the route really costs, mud and water included.
    pub cost: u32,
}

impl Route {
    pub fn steps(&self) -> usize {
        self.tiles.len() - 1
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Found(Route),
    NoRoute,
}

/// One tile that waits for its turn. Ordered by the promised total cost, then by the distance that
/// is left, then by who came first. For BFS that is the order of a plain queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Waiting {
    total: u32,
    estimate: u32,
    ticket: u32,
    tile: usize,
}

const UNSEEN: u32 = u32::MAX;

#[derive(Clone, Debug)]
pub struct Search {
    algorithm: Algorithm,
    queue: BinaryHeap<Reverse<Waiting>>,
    tickets: u32,
    /// The cheapest known way to each tile.
    cost: Vec<u32>,
    came_from: Vec<usize>,
    /// When each tile was checked: 1 for the first. 0 means not yet.
    checked: Vec<u32>,
    count: u32,
    outcome: Option<Outcome>,
}

impl Search {
    pub fn new(algorithm: Algorithm, grid: &Grid) -> Self {
        let mut search = Self {
            algorithm,
            queue: BinaryHeap::new(),
            tickets: 0,
            cost: vec![UNSEEN; grid.area()],
            came_from: vec![usize::MAX; grid.area()],
            checked: vec![0; grid.area()],
            count: 0,
            outcome: None,
        };
        search.offer(grid, grid.start(), 0, usize::MAX);
        search
    }

    pub fn algorithm(&self) -> Algorithm {
        self.algorithm
    }

    /// How many tiles were checked so far. This is the running time of the race.
    pub fn count(&self) -> u32 {
        self.count
    }

    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    pub fn route(&self) -> Option<&Route> {
        match &self.outcome {
            Some(Outcome::Found(route)) => Some(route),
            _ => None,
        }
    }

    /// When this tile was checked, counted from 1.
    pub fn checked_at(&self, tile: usize) -> Option<u32> {
        (self.checked[tile] > 0).then_some(self.checked[tile])
    }

    /// Whether the tile was seen, but not checked yet.
    pub fn is_waiting(&self, tile: usize) -> bool {
        self.cost[tile] != UNSEEN && self.checked[tile] == 0
    }

    fn offer(&mut self, grid: &Grid, tile: usize, cost: u32, from: usize) {
        if cost >= self.cost[tile] {
            return;
        }
        self.cost[tile] = cost;
        self.came_from[tile] = from;
        let estimate = self.algorithm.estimate(grid, tile);
        self.tickets += 1;
        self.queue.push(Reverse(Waiting { total: cost + estimate, estimate, ticket: self.tickets, tile }));
    }

    /// Checks one more tile. Does nothing once the search is over.
    pub fn step(&mut self, grid: &Grid) {
        if self.outcome.is_some() {
            return;
        }
        let next = loop {
            match self.queue.pop() {
                None => {
                    self.outcome = Some(Outcome::NoRoute);
                    return;
                }
                // A tile can wait more than once, if a cheaper way to it was found later.
                Some(Reverse(waiting)) if self.checked[waiting.tile] > 0 => {}
                Some(Reverse(waiting)) => break waiting.tile,
            }
        };

        self.count += 1;
        self.checked[next] = self.count;
        if next == grid.goal() {
            self.outcome = Some(Outcome::Found(self.walk_back(grid)));
            return;
        }
        for neighbor in grid.neighbors(next) {
            if let Some(step) = self.algorithm.step_cost(grid.tile(neighbor)) {
                self.offer(grid, neighbor, self.cost[next] + step, next);
            }
        }
    }

    fn walk_back(&self, grid: &Grid) -> Route {
        let mut tiles = vec![grid.goal()];
        let mut at = grid.goal();
        while at != grid.start() {
            at = self.came_from[at];
            tiles.push(at);
        }
        tiles.reverse();
        let cost = tiles[1..].iter().filter_map(|&tile| grid.tile(tile).cost()).sum();
        Route { tiles, cost }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{self, Kind};
    use crate::rng::Rng;

    fn solve(algorithm: Algorithm, grid: &Grid) -> Search {
        let mut search = Search::new(algorithm, grid);
        while search.outcome().is_none() {
            search.step(grid);
        }
        search
    }

    /// Slow and simple, so there is little to get wrong: repeat until nothing gets cheaper.
    fn cheapest(grid: &Grid, cost_of: impl Fn(Tile) -> Option<u32>) -> Option<u32> {
        let mut cost = vec![None; grid.area()];
        cost[grid.start()] = Some(0);
        loop {
            let mut changed = false;
            for tile in 0..grid.area() {
                let Some(step) = cost_of(grid.tile(tile)) else { continue };
                let best = grid.neighbors(tile).filter_map(|from| cost[from]).min().map(|c: u32| c + step);
                if best.is_some() && (cost[tile].is_none() || best < cost[tile]) {
                    cost[tile] = best;
                    changed = true;
                }
            }
            if !changed {
                return cost[grid.goal()];
            }
        }
    }

    fn random_field(rng: &mut Rng) -> Grid {
        let mut grid = Grid::new(5 + rng.below(14), 5 + rng.below(12));
        let walls = 10 + rng.below(35);
        for tile in 0..grid.area() {
            let kind = match rng.below(100) {
                n if n < walls => Tile::Wall,
                n if n < walls + 15 => Tile::Mud,
                n if n < walls + 25 => Tile::Water,
                _ => Tile::Floor,
            };
            grid.set(tile, kind);
        }
        grid
    }

    fn assert_walkable(grid: &Grid, route: &Route) {
        assert_eq!(route.tiles.first(), Some(&grid.start()));
        assert_eq!(route.tiles.last(), Some(&grid.goal()));
        for pair in route.tiles.windows(2) {
            assert_eq!(grid.distance(pair[0], pair[1]), 1, "the route jumps");
            assert_ne!(grid.tile(pair[1]), Tile::Wall, "the route goes through a wall");
        }
    }

    #[test]
    fn every_route_is_as_good_as_promised() {
        let mut rng = Rng::new(1);
        let (mut solved, mut blocked) = (0, 0);
        for _ in 0..1500 {
            let grid = random_field(&mut rng);
            let cheapest_cost = cheapest(&grid, Tile::cost);
            let fewest_steps = cheapest(&grid, |tile| tile.cost().map(|_| 1));
            let [a_star, dijkstra, bfs] = Algorithm::ALL.map(|algorithm| solve(algorithm, &grid));

            for search in [&a_star, &dijkstra, &bfs] {
                assert_eq!(search.route().is_some(), cheapest_cost.is_some());
                if let Some(route) = search.route() {
                    assert_walkable(&grid, route);
                }
            }
            assert_eq!(a_star.route().map(|r| r.cost), cheapest_cost, "A* missed the cheapest route");
            assert_eq!(dijkstra.route().map(|r| r.cost), cheapest_cost, "Dijkstra missed the cheapest route");
            assert_eq!(bfs.route().map(|r| r.steps() as u32), fewest_steps, "BFS missed the shortest route");
            if cheapest_cost.is_some() { solved += 1 } else { blocked += 1 }
        }
        assert!(solved > 300 && blocked > 300, "the test fields are one-sided: {solved} solved, {blocked} blocked");
    }

    #[test]
    fn a_star_never_checks_more_than_dijkstra() {
        for seed in 0..300 {
            let kind = Kind::ALL[seed as usize % Kind::ALL.len()];
            let grid = generate::maze(kind, 31, 21, &mut Rng::new(seed));
            let (a_star, dijkstra) = (solve(Algorithm::AStar, &grid), solve(Algorithm::Dijkstra, &grid));
            assert!(a_star.count() <= dijkstra.count(), "{kind:?} {seed}: {} > {}", a_star.count(), dijkstra.count());
        }
    }

    #[test]
    fn bfs_checks_tiles_ring_by_ring() {
        let grid = random_field(&mut Rng::new(9));
        let search = solve(Algorithm::Bfs, &grid);
        let mut by_time: Vec<_> =
            (0..grid.area()).filter_map(|t| Some((search.checked_at(t)?, search.cost[t]))).collect();
        by_time.sort_unstable();
        assert!(by_time.windows(2).all(|pair| pair[0].1 <= pair[1].1));
    }

    #[test]
    fn bfs_wades_through_water_and_the_others_walk_around() {
        // A pool in the middle. The way around it has more steps, but costs less.
        let mut grid = Grid::new(7, 7);
        for tile in 0..grid.area() {
            let (x, y) = grid.position(tile);
            if (1..6).contains(&x) && (1..6).contains(&y) {
                grid.set(tile, Tile::Water);
            }
        }
        grid.move_start(grid.index(0, 3));
        grid.move_goal(grid.index(6, 3));
        let [a_star, dijkstra, bfs] = Algorithm::ALL.map(|algorithm| solve(algorithm, &grid).route().unwrap().clone());
        assert_eq!((bfs.steps(), bfs.cost), (6, 46));
        assert_eq!((dijkstra.steps(), dijkstra.cost), (12, 12));
        assert_eq!((a_star.steps(), a_star.cost), (12, 12));
    }
}
