# Maze Race

Draw a maze, then watch A\*, Dijkstra and BFS race through it, side by side.

**[Play it in your browser](https://www.yudiya.my.id/demos/maze-race)**

![Three copies of the same maze, one for each algorithm, after a finished race](docs/screenshot.png)

Every runner may check one tile per round, so the race is fair: whoever wins had to look at the fewest tiles, not run on the fastest thread. When it is over, the line at the top says what happened and why.

- **Draw** walls, mud (costs 4) and water (costs 9), or drag the start and the flag.
- **Keep drawing after the race.** All three routes are solved again for every tile you change.
- **Generate** a maze, caves, a swamp or an empty field. Each one can always be solved. Only the very first maze is not left to chance: it is the one of forty in which the difference is easiest to see.
- Works with a mouse, a finger or the keyboard: `Space` race or pause, `→` one round, `N` new maze, `1` to `4` tools.

## How it works

The three algorithms are one loop: take the best tile out of a queue, look at its neighbors, put them into the queue. Only two rules differ:

|          | What does a step cost? | How far is it still? |
| -------- | ---------------------- | -------------------- |
| BFS      | always 1               | does not ask         |
| Dijkstra | what the tile costs    | does not ask         |
| A\*      | what the tile costs    | the straight distance |

That explains every result. BFS finds the fewest steps, even straight through deep water. Dijkstra finds the cheapest route, but searches in all directions. A\* finds a route that is just as cheap and looks at fewer tiles, because the straight distance pulls it towards the flag. The distance never promises too much (no tile costs less than 1), and that is what keeps the route a cheapest one.

| File | What it does |
| ---- | ------------ |
| `src/search.rs` | The one search with its two rules, one tile at a time |
| `src/race.rs` | Three searches in step, the places and the final sentence |
| `src/generate.rs` | Mazes, caves and swamps from a seed |
| `src/grid.rs` | The tiles, the start and the flag |
| `src/board.rs`, `src/app.rs`, `src/theme.rs` | Drawing, input and the look |

Everything above the last line knows nothing about the screen.

## Run it

You need [Rust](https://rustup.rs).

```sh
cargo run --release              # as a desktop app
```

For the web version you also need [Trunk](https://trunkrs.dev):

```sh
rustup target add wasm32-unknown-unknown
trunk serve --release            # then open http://127.0.0.1:8080
```

## Tests

`cargo test` checks, among other things:

- 1,500 random mazes against a slow and simple solver: Dijkstra and A\* always find the cheapest route, BFS always the shortest.
- A\* never checks more tiles than Dijkstra.
- Every generated maze can be solved, and a maze has exactly one way between two places before the shortcuts are added.
- The app itself, used by a simulated mouse and keyboard on five screen sizes.

## Built with

[egui](https://github.com/emilk/egui) for the interface, compiled to WebAssembly for the browser. The typefaces are [Barlow and Barlow Condensed](https://github.com/jpt/barlow) by Jeremy Tribby, under the [Open Font License](assets/fonts/OFL.txt).
