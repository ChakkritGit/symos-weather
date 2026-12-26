# Weather for SymOS

[ภาษาไทย](README.th.md)

The Weather program of SymOS, and the first example of a program written with SymKit. It shows the weather now, the next
day hour by hour and the next ten days, for the places a person keeps.

![Weather in the dark look](docs/weather.png)

SymKit is written the way of Jetpack Compose and SwiftUI, in plain Rust: a function says what the window shows, line after
line, and runs again when something changed.

## How to read it

Start with `src/screens/home.rs`: it is the window, from the top down.

### 1. A window is a column of parts

```rust
column(|| {
    self.title_bar();
    scroll(|| {
        self.name(&s);
        self.tabs();
        self.cards(&s);
        self.sheet(&s);
    });
});
```

A part of the window is an ordinary function, and `for` and `if` are Rust's own.

### 2. How a part looks is said after it

```rust
row(|| {
    text(place.name()).large_title().fit();
    text(("today", "วันนี้")).large_title().secondary();
});
```

`large_title`, `headline`, `caption` and the like give words their size, weight and spacing. `.fit()` makes them smaller
when there is no room. More can follow: `.headline().font_size(20).color(theme().accent)`.

### 3. A click changes the program's own fields

```rust
tab(&name, i == self.shown)
    .context_menu(|| self.place_menu(i))
    .on_click(|| self.show(i));
```

The window is drawn again by itself. What a person types goes into a field of the program the same way:

```rust
search_bar(("Search for a place", "ค้นหาสถานที่"), &mut self.search.words)
    .on_submit(|| self.add_first())
    .popover(open, || self.results());
```

### 4. A part of your own is a function that gives back a `Node`

```rust
/// A name on a pill, one of a few of which one is shown
pub fn tab(name: &str, shown: bool) -> Node {
    let t = theme();
    let tab = text(name).caption().medium().padding_horizontal(14).corner_radius(16);
    if shown { tab.background(t.card) } else { tab.border(1, t.strong).hoverable() }
}
```

It takes what it needs, and whoever calls it can go on: `tab("Bangkok", true).padding_top(8)`.

### 5. Drawings are files

```rust
icon(svg!("wind"));      // assets/icons/wind.svg
icon(Icons::Search);     // one of the system's own
```

A name without a file is an error when the program is built, and the files become part of the program.

### 6. Words come in pairs

`("Search for a place", "ค้นหาสถานที่")` is one text in English and in Thai. The system's language decides which is shown.

## How a project is laid out

```text
weather/
  symapp.json          its id, names, colour and permissions in SymOS
  Cargo.toml           name, version and what it is built from
  assets/icons/        its line icons, and the skies in both looks
  src/
    main.rs            the program: its places, when it asks for new weather, its menus
    screens/home.rs    the window
    components/        parts of the window: cards, the chart, the days, the dials
    data/              fetching and reading reports, the places, units and words
```

It is an ordinary Cargo package, so any Rust tool and editor knows its way round; `symapp.json` is the one file of
SymOS's own. A small program needs no more than `Cargo.toml`, `symapp.json` and `src/main.rs`.

## Installing it

SymOS already has Weather, so nobody needs to install it. The package in
[Releases](https://github.com/ChakkritGit/symos-weather/releases) is there to show what a SymOS program is given to others
as: one `.symapp` file, signed by its developer. Open it in Files, or in a terminal:

```sh
symos-install --trust org.symos.weather-0.1.3.symapp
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

In Thailand from [Thai Weather](https://thai-weather.chakkritton.com/) (MET Norway, Air4Thai), with the daily humidity and
pressure from Open-Meteo; elsewhere from
[Open-Meteo](https://open-meteo.com/). Names of places are GeoNames'.

MIT, see [LICENSE](LICENSE).
