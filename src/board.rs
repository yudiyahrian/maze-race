//! Draws one maze, and finds the tile under the pointer.

use crate::grid::{Grid, Tile};
use crate::search::Search;
use crate::theme;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

#[derive(Clone, Copy, Debug)]
pub struct Board {
    pub rect: Rect,
    /// The side of a tile in points.
    tile: f32,
}

impl Board {
    /// The biggest board that fits into the area, with tiles that end on whole pixels.
    pub fn fit(area: Rect, grid: &Grid, pixels_per_point: f32) -> Self {
        let (columns, rows) = (grid.width() as f32, grid.height() as f32);
        let exact = (area.width() / columns).min(area.height() / rows);
        let tile = ((exact * pixels_per_point).floor() / pixels_per_point).max(2.0);
        let size = vec2(columns * tile, rows * tile);
        let snap = |v: f32| (v * pixels_per_point).round() / pixels_per_point;
        let min = area.center() - size / 2.0;
        Self { rect: Rect::from_min_size(pos2(snap(min.x), snap(min.y)), size), tile }
    }

    pub fn tile_at(&self, pos: Pos2, grid: &Grid) -> usize {
        let place = (pos - self.rect.min) / self.tile;
        let x = place.x.clamp(0.0, grid.width() as f32 - 1.0) as usize;
        let y = place.y.clamp(0.0, grid.height() as f32 - 1.0) as usize;
        grid.index(x, y)
    }

    pub fn center(&self, tile: usize, grid: &Grid) -> Pos2 {
        let (x, y) = grid.position(tile);
        self.rect.min + vec2(x as f32 + 0.5, y as f32 + 0.5) * self.tile
    }

    /// How big the start and the goal are drawn. On small boards they reach over their tile.
    pub fn marker_radius(&self) -> f32 {
        (self.tile * 0.62).max(6.5)
    }

    /// `walked` is how many tiles of the route are already drawn.
    pub fn paint(&self, painter: &Painter, grid: &Grid, search: &Search, walked: f32) {
        let color = theme::runner(search.algorithm());
        painter.rect_stroke(self.rect, 0.0, Stroke::new(3.0, theme::LINE), StrokeKind::Outside);

        let mut tiles = Mesh::default();
        tiles.reserve_vertices(4 * grid.area());
        tiles.reserve_triangles(2 * grid.area());
        for tile in 0..grid.area() {
            let (x, y) = grid.position(tile);
            let min = self.rect.min + vec2(x as f32, y as f32) * self.tile;
            tiles.add_colored_rect(
                Rect::from_min_size(min, egui::Vec2::splat(self.tile)),
                tint(grid, search, tile, color),
            );
        }
        painter.add(Shape::mesh(tiles));
        self.paint_ground(painter, grid);
        if let Some(route) = search.route() {
            self.paint_route(painter, grid, &route.tiles, walked, color);
        }
        self.paint_goal(painter, grid);
        let runner = match search.route() {
            Some(route) => route.tiles[(walked as usize).min(route.tiles.len() - 1)],
            None => grid.start(),
        };
        if runner != grid.goal() {
            let center = self.center(runner, grid);
            painter.circle(center, self.marker_radius(), color, Stroke::new(2.0, Color32::WHITE));
        }
    }

    /// Dots for mud and waves for water, so that both can be told apart under any color.
    fn paint_ground(&self, painter: &Painter, grid: &Grid) {
        if self.tile < 6.0 {
            return;
        }
        let unit = self.tile / 10.0;
        for tile in 0..grid.area() {
            let center = self.center(tile, grid);
            match grid.tile(tile) {
                Tile::Mud => {
                    for (x, y) in [(-2.4, -1.8), (1.8, -2.6), (-0.6, 2.2)] {
                        painter.circle_filled(center + vec2(x, y) * unit, unit, theme::MUD_DOTS);
                    }
                }
                Tile::Water => {
                    for y in [-1.8, 1.8] {
                        let wave = [(-3.2, 0.8), (-1.1, -0.8), (1.1, 0.8), (3.2, -0.8)];
                        let points = wave.map(|(x, lift)| center + vec2(x, y + lift) * unit).to_vec();
                        painter.add(Shape::line(points, Stroke::new((unit * 0.9).max(0.8), theme::WAVES)));
                    }
                }
                Tile::Floor | Tile::Wall => {}
            }
        }
    }

    fn paint_route(&self, painter: &Painter, grid: &Grid, route: &[usize], walked: f32, color: Color32) {
        let whole = (walked as usize).min(route.len() - 1);
        let mut points: Vec<Pos2> = route[..=whole].iter().map(|&tile| self.center(tile, grid)).collect();
        if let Some(&next) = route.get(whole + 1) {
            let from = self.center(route[whole], grid);
            points.push(from + (self.center(next, grid) - from) * walked.fract());
        }
        if points.len() > 1 {
            painter.add(Shape::line(points.clone(), Stroke::new((self.tile * 0.62).max(4.5), Color32::WHITE)));
            painter.add(Shape::line(points, Stroke::new((self.tile * 0.34).max(2.5), color)));
        }
    }

    /// A chequered flag, as seen from above.
    fn paint_goal(&self, painter: &Painter, grid: &Grid) {
        let center = self.center(grid.goal(), grid);
        let half = self.marker_radius();
        let flag = Rect::from_center_size(center, egui::Vec2::splat(2.0 * half));
        painter.rect_filled(flag.expand(2.0), 0.0, theme::WALL);
        painter.rect_filled(flag, 0.0, Color32::WHITE);
        let square = flag.width() / 4.0;
        for y in 0..4 {
            for x in (y % 2..4).step_by(2) {
                let min = flag.min + vec2(x as f32, y as f32) * square;
                painter.rect_filled(Rect::from_min_size(min, egui::Vec2::splat(square)), 0.0, theme::WALL);
            }
        }
    }
}

/// Tiles take on the color of the runner: pale where the search began, strong where it is now.
fn tint(grid: &Grid, search: &Search, tile: usize, runner: Color32) -> Color32 {
    let ground = match grid.tile(tile) {
        Tile::Wall => return theme::WALL,
        Tile::Floor => theme::FLOOR,
        Tile::Mud => theme::MUD,
        Tile::Water => theme::WATER,
    };
    if let Some(when) = search.checked_at(tile) {
        let age = when as f32 / search.count().max(1) as f32;
        ground.lerp_to_gamma(runner, 0.16 + 0.42 * age)
    } else if search.is_waiting(tile) && search.count() > 0 {
        ground.lerp_to_gamma(runner, 0.8)
    } else {
        ground
    }
}
