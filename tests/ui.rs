//! Uses the app like a person does: with a mouse, a finger or the keyboard.

use egui::{Key, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use maze_race::app::{MazeRace, Phase};
use maze_race::grid::Tile;

const DESKTOP: Vec2 = vec2(1280.0, 800.0);
const PHONE: Vec2 = vec2(390.0, 760.0);

fn open(size: Vec2) -> Harness<'static, MazeRace> {
    let mut harness =
        Harness::builder().with_size(size).with_max_steps(20).build_eframe(|cc| MazeRace::with_seed(&cc.egui_ctx, 7));
    harness.run_steps(2);
    harness
}

fn finish(harness: &mut Harness<'_, MazeRace>) {
    for _ in 0..4000 {
        harness.step();
        if harness.state().phase() == Phase::Done {
            return;
        }
    }
    panic!("the race never ends");
}

#[test]
fn a_whole_race_on_every_screen() {
    for size in [DESKTOP, PHONE, vec2(320.0, 540.0), vec2(844.0, 390.0), vec2(1920.0, 1080.0)] {
        let mut harness = open(size);
        assert_eq!(harness.state().phase(), Phase::Ready);
        assert!(harness.state().grid().area() >= 99, "a tiny maze at {size:?}");
        harness.get_by_label("RACE").click();
        harness.run_steps(3);
        assert_eq!(harness.state().phase(), Phase::Running);
        finish(&mut harness);
        assert_eq!(harness.state().race().place(0), Some(1), "A* should win at {size:?}");
        harness.get_by_label("AGAIN").click();
        harness.run_steps(2);
        assert_eq!(harness.state().phase(), Phase::Running);
    }
}

#[test]
fn a_wall_appears_where_the_pointer_goes() {
    let mut harness = open(DESKTOP);
    harness.get_by_label("Empty").click();
    harness.run_steps(2);
    let board = harness.get_by_label("Maze of Dijkstra").rect();
    harness.drag_at(board.center_top() + vec2(0.0, 5.0));
    harness.run_steps(1);
    harness.drop_at(board.center_bottom() - vec2(0.0, 5.0));
    harness.run_steps(2);

    let grid = harness.state().grid();
    let walls: Vec<_> = (0..grid.area()).filter(|&tile| grid.tile(tile) == Tile::Wall).collect();
    assert_eq!(walls.len(), grid.height(), "one unbroken wall from top to bottom");

    harness.get_by_label("RACE").click();
    finish(&mut harness);
    assert_eq!(harness.state().race().place(0), None, "the wall closes the field");
}

#[test]
fn a_finished_race_follows_the_pointer() {
    let mut harness = open(DESKTOP);
    harness.get_by_label("Empty").click();
    harness.run_steps(2);
    harness.get_by_label("RACE").click();
    finish(&mut harness);
    let before = harness.state().race().lanes()[0].route().unwrap().cost;

    let board = harness.get_by_label("Maze of A*").rect();
    let flag = harness.state().grid().goal();
    harness.drag_at(board.right_top() + vec2(-22.0, 22.0));
    harness.run_steps(1);
    harness.drop_at(board.center());
    harness.run_steps(2);
    assert_ne!(harness.state().grid().goal(), flag, "the flag moves with the pointer");
    assert_eq!(harness.state().phase(), Phase::Done, "and the race stays solved");
    let after = harness.state().race().lanes()[0].route().unwrap().cost;
    assert!(after < before, "the flag is closer now: {after} < {before}");
}

#[test]
fn the_keyboard_works_too() {
    let mut harness = open(DESKTOP);
    let first = harness.state().grid().clone();
    harness.key_press(Key::N);
    harness.run_steps(2);
    assert_ne!(harness.state().grid(), &first, "N makes a new maze");
    harness.key_press(Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(harness.state().race().rounds(), 1, "the right arrow plays one round");
    harness.key_press(Key::Space);
    harness.run_steps(3);
    assert_eq!(harness.state().phase(), Phase::Running);
    harness.key_press(Key::Space);
    harness.run_steps(2);
    assert_eq!(harness.state().phase(), Phase::Paused);
}
