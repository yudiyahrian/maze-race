//! The maze: a rectangle of tiles with one start and one goal.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tile {
    #[default]
    Floor,
    Mud,
    Water,
    Wall,
}

impl Tile {
    /// What it costs to step onto this tile. `None` means nobody can.
    pub const fn cost(self) -> Option<u32> {
        match self {
            Self::Floor => Some(1),
            Self::Mud => Some(4),
            Self::Water => Some(9),
            Self::Wall => None,
        }
    }
}

/// Tiles are numbered from the top left, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    width: usize,
    height: usize,
    tiles: Vec<Tile>,
    start: usize,
    goal: usize,
}

impl Grid {
    /// An empty field. The start is at the bottom left and the goal at the top right.
    pub fn new(width: usize, height: usize) -> Self {
        assert!(width >= 5 && height >= 5, "a maze needs at least 5 x 5 tiles");
        Self {
            width,
            height,
            tiles: vec![Tile::Floor; width * height],
            start: (height - 2) * width + 1,
            goal: width + width - 2,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// How many tiles there are.
    pub fn area(&self) -> usize {
        self.tiles.len()
    }

    pub fn index(&self, x: usize, y: usize) -> usize {
        debug_assert!(x < self.width && y < self.height);
        y * self.width + x
    }

    /// Column and row of a tile.
    pub fn position(&self, tile: usize) -> (usize, usize) {
        (tile % self.width, tile / self.width)
    }

    pub fn tile(&self, tile: usize) -> Tile {
        self.tiles[tile]
    }

    pub fn start(&self) -> usize {
        self.start
    }

    pub fn goal(&self) -> usize {
        self.goal
    }

    /// Changes a tile. The start and the goal always stay floor. Returns whether anything changed.
    pub fn set(&mut self, tile: usize, kind: Tile) -> bool {
        if tile == self.start || tile == self.goal || self.tiles[tile] == kind {
            return false;
        }
        self.tiles[tile] = kind;
        true
    }

    pub fn move_start(&mut self, to: usize) -> bool {
        if to == self.start || to == self.goal {
            return false;
        }
        self.start = to;
        self.tiles[to] = Tile::Floor;
        true
    }

    pub fn move_goal(&mut self, to: usize) -> bool {
        if to == self.start || to == self.goal {
            return false;
        }
        self.goal = to;
        self.tiles[to] = Tile::Floor;
        true
    }

    /// The tiles above, right, below and left, as far as they exist.
    pub fn neighbors(&self, tile: usize) -> impl Iterator<Item = usize> + use<> {
        let (x, y) = self.position(tile);
        let (width, height) = (self.width, self.height);
        [
            (y > 0).then(|| tile - width),
            (x + 1 < width).then(|| tile + 1),
            (y + 1 < height).then(|| tile + width),
            (x > 0).then(|| tile - 1),
        ]
        .into_iter()
        .flatten()
    }

    /// Steps between two tiles if there were no walls.
    pub fn distance(&self, a: usize, b: usize) -> u32 {
        let ((ax, ay), (bx, by)) = (self.position(a), self.position(b));
        (ax.abs_diff(bx) + ay.abs_diff(by)) as u32
    }
}
