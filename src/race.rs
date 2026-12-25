//! Three runners, one maze. In every round each runner may check one tile.

use crate::grid::Grid;
use crate::search::{Algorithm, Search};

#[derive(Clone, Debug)]
pub struct Race {
    lanes: [Search; 3],
    rounds: u32,
}

impl Race {
    pub fn new(grid: &Grid) -> Self {
        Self { lanes: Algorithm::ALL.map(|algorithm| Search::new(algorithm, grid)), rounds: 0 }
    }

    pub fn lanes(&self) -> &[Search; 3] {
        &self.lanes
    }

    pub fn rounds(&self) -> u32 {
        self.rounds
    }

    pub fn is_over(&self) -> bool {
        self.lanes.iter().all(|lane| lane.outcome().is_some())
    }

    /// Plays one round. Returns whether the race goes on.
    pub fn step(&mut self, grid: &Grid) -> bool {
        if self.is_over() {
            return false;
        }
        self.rounds += 1;
        for lane in &mut self.lanes {
            lane.step(grid);
        }
        !self.is_over()
    }

    pub fn run_to_the_end(&mut self, grid: &Grid) {
        while self.step(grid) {}
    }

    /// 1 for the runner that reached the goal first. Runners that arrive in the same round share a
    /// place. `None` as long as the runner is on its way, and for good if there is no route.
    pub fn place(&self, lane: usize) -> Option<usize> {
        self.lanes[lane].route()?;
        let faster = |other: &&Search| other.route().is_some() && other.count() < self.lanes[lane].count();
        Some(1 + self.lanes.iter().filter(faster).count())
    }

    /// The result in one or two sentences, once the race is over.
    pub fn verdict(&self) -> Option<String> {
        if !self.is_over() {
            return None;
        }
        let [a_star, dijkstra, bfs] = &self.lanes;
        let (Some(best), Some(shortest)) = (dijkstra.route(), bfs.route()) else {
            return Some(format!("There is no way to the goal. It took {} tiles to be sure.", dijkstra.count()));
        };
        let speed = if a_star.count() < dijkstra.count() {
            let share = 100 * a_star.count() / dijkstra.count().max(1);
            format!("A* checked {share}% of the tiles Dijkstra needed.")
        } else {
            "A* had no advantage this time.".to_owned()
        };
        let route = if shortest.cost > best.cost {
            format!("BFS ignores mud and water, so its route costs {} instead of {}.", shortest.cost, best.cost)
        } else {
            format!("All three found a cheapest route: {}.", best.cost)
        };
        Some(format!("{speed} {route}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{self, Kind};
    use crate::grid::Tile;
    use crate::rng::Rng;

    #[test]
    fn places_follow_the_number_of_checked_tiles() {
        for seed in 0..60 {
            let grid = generate::maze(Kind::ALL[seed as usize % 3], 25, 17, &mut Rng::new(seed));
            let mut race = Race::new(&grid);
            race.run_to_the_end(&grid);
            let counts: Vec<_> = race.lanes().iter().map(Search::count).collect();
            assert_eq!(race.rounds(), *counts.iter().max().unwrap());
            for lane in 0..3 {
                let expected = 1 + counts.iter().filter(|&&count| count < counts[lane]).count();
                assert_eq!(race.place(lane), Some(expected));
            }
        }
    }

    #[test]
    fn a_closed_maze_ends_without_a_winner() {
        let mut grid = Grid::new(9, 9);
        for y in 0..9 {
            grid.set(grid.index(4, y), Tile::Wall);
        }
        let mut race = Race::new(&grid);
        race.run_to_the_end(&grid);
        assert!((0..3).all(|lane| race.place(lane).is_none()));
        assert_eq!(race.lanes()[0].count(), 36, "every tile on this side of the wall");
        assert!(race.verdict().unwrap().starts_with("There is no way"));
    }
}
