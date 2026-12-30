# groundwork

An original open-world game and the engine built alongside it. The [discovery map](https://github.com/grodier/groundwork/issues/1) shows where it's going and what's built.

## Run it

On a Mac with an Apple chip and macOS 26 or later, or on Ubuntu:

```sh
./setup.sh
cargo run -p groundwork -- open
cargo run -p groundwork -- picture sky.png
```

`open` shows the sky in a window until you close it. `picture` draws once, saves the file and quits.
