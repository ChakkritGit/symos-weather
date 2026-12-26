# Weather for SymOS

[ภาษาไทย](README.th.md)

The Weather program of SymOS, and the first example of a program written with SymKit. It shows the weather now, the next
day hour by hour and the next ten days, for the places a person keeps.

![Weather in the dark look](docs/weather.png)

SymKit is written the way of Jetpack Compose and SwiftUI, in plain Rust: a function says what the window shows, line after
line, and runs again when something changed. There are no macros and no messages to pass round.

## How to read it

Start with `src/view.rs`: it is the window, from the top down. These are its five ideas.

### 1. A window is a column of parts

`column` puts parts under each other, `row` beside each other, `grid` in cells and `scroll` moves what does not fit.

```rust
column(|| {
    self.bar();
    scroll(|| {
        self.heading(&s);
        grid(168, || {
            self.hero(&s);
            for card in cards {
                self.card(card, &s, light.0);
            }
        })
        .columns(2, 5);
        self.sheet(&s);
    });
});
```

A part of the window is an ordinary function, and `for` and `if` are Rust's own.

### 2. How a part looks is said after it

```rust
text(label).font(12.5, 17, 500).max_lines(1).centered().size(w, 30).corner_radius(15).background(t.card)
```

`theme()` has the colours of the look a person has chosen, light or dark, so nothing is written twice.

### 3. A click changes the program's own fields

```rust
tile.on_click(|| self.measure = m);
```

The window is drawn again by itself. What a person types goes into a field of the program the same way:

```rust
search_bar(("Search for a place", "ค้นหาสถานที่"), &mut self.search.words)
    .on_submit(|| self.add_first())
    .popover(open, || self.results())
    .on_dismiss(|| self.search = Search::default());
```

### 4. Words come in pairs

`("Search for a place", "ค้นหาสถานที่")` is one text in English and in Thai. The system's language decides which is shown.

### 5. What no part can draw is drawn by hand

`canvas` and `draw_behind` give a place to draw in: the sun's way, the dial of the temperature and the chart.

```rust
canvas(|ui, [x, y, w, _]| sky::draw(ui.c, Sky::PartlyCloudy, false, ui.theme.dark, [x, y, w])).size(22, 22);
```

## How a project is laid out

A SymKit program is an ordinary Cargo package, so any Rust tool and editor knows its way round. One file is SymOS's own:
`symapp.json`.

```text
weather/
  Cargo.toml      name, version and what it is built from
  Cargo.lock      the exact versions of all of it
  symapp.json     its id, names, colour and permissions in SymOS
  src/
    main.rs       the program and what it remembers
    view.rs       its window
    ...           one file for each other matter
```

A small program needs no more than `Cargo.toml`, `symapp.json` and `src/main.rs`. Here:

| File | What it does |
| --- | --- |
| `src/view.rs` | The window |
| `src/drawn.rs`, `src/chart.rs`, `src/sky.rs` | What is drawn by hand: the dial, the light, the chart, the skies |
| `src/words.rs`, `src/measure.rs` | How values are written, in both languages and both systems of units |
| `src/main.rs` | The program: its places, when it asks for new weather, its menus |
| `src/fetch.rs`, `src/report.rs` | Asking for a report and reading it |
| `src/places.rs` | The places a person keeps |
| `src/demo.rs` | Invented weather for pictures and tests |
| `symapp.json` | Its id, its names, its colour, and what it may do (`network`) |

## Installing it

SymOS already has Weather, so nobody needs to install it. The package in
[Releases](https://github.com/ChakkritGit/symos-weather/releases) is there to show what a SymOS program is given to others
as: one `.symapp` file, signed by its developer. Open it in Files, or in a terminal:

```sh
symos-install --trust org.symos.weather-0.1.0.symapp
```

A copy installed this way runs in a sandbox and needs SymOS 0.2: in 0.1 the sandbox keeps it from finding the weather
service. The program inside, `bin/weather`, has no extension, as programs on Linux have none.

## Building it

It needs Rust and Linux with Wayland, and SymKit, which will be public with the SymKit SDK 1.0. Until then the dependency
in `Cargo.toml` can only be fetched by those who can read SymOS's repository.

```sh
cargo test
cargo run -- demo clear
```

`demo clear` shows invented weather and asks no server.

## Where the weather comes from

In Thailand from [Thai Weather](https://thai-weather.chakkritton.com/) (MET Norway, Air4Thai), elsewhere from
[Open-Meteo](https://open-meteo.com/). Names of places are GeoNames'.

MIT, see [LICENSE](LICENSE).
