# groundwork

An original open-world game and the engine built alongside it. The [discovery map](https://github.com/grodier/groundwork/issues/1) shows where it's going and what's built.

## Run it

On a Mac with an Apple chip and macOS 26 or later, or on Ubuntu with an x86-64 processor:

```sh
./setup.sh
cargo run -p groundwork -- open
cargo run -p groundwork -- picture crates/groundwork/tests/boxes.json boxes.png
```

`open` shows the sky in a window until you close it. `picture` draws a saved scene once, saves the picture and quits.
