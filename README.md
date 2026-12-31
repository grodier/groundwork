# groundwork

An original open-world game and the engine built alongside it. The [discovery map](https://github.com/grodier/groundwork/issues/1) shows where it's going and what's built.

## Run it

On a Mac with an Apple chip and macOS 26 or later, or on Ubuntu with an x86-64 processor:

```sh
./setup.sh
cargo run --release -p groundwork -- open crates/groundwork/tests/boxes.json
cargo run --release -p groundwork -- picture crates/groundwork/tests/boxes.json boxes.png
```

`open` lets you fly around a saved scene in a window. `picture` draws the scene once, saves the picture and quits. Both start at the scene's first viewpoint, or at the one you name with `--from`.

| Control | Does |
|---|---|
| Mouse | Looks around |
| W A S D | Forward, left, back, right |
| E, Q | Up, down |
| Shift | 50 metres a second instead of 5 |
| Escape | Frees the mouse |
| Click | Takes the mouse back |
| Cmd+Q, or the close button | Quits |

The window's top left shows how long the processor worked on the latest frame, and the worst in the last second. Waiting for the graphics chip or the screen doesn't count, nor does fetching mouse and key events from the system.

The window opens with the mouse taken, so press Escape before you use the close button.
