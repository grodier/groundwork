# groundwork

An original open-world game and the engine built alongside it. The [discovery map](https://github.com/grodier/groundwork/issues/1) shows where it's going and what's built.

## Run it

On a Mac with an Apple chip and macOS 26 or later, or on Ubuntu with an x86-64 processor:

```sh
./setup.sh
cargo run --release -p groundwork -- open crates/groundwork/tests/boxes.json
cargo run --release -p groundwork -- picture crates/groundwork/tests/boxes.json boxes.png
cargo run --release -p groundwork -- bench crates/groundwork/tests/boxes.json
```

`open` lets you fly around a saved scene in a window. `picture` draws the scene once, saves the picture and quits. `bench` draws it 300 times without a window, at your main display's full size in pixels, and prints how long the frames took. All three start at the scene's first viewpoint, or at the one you name with `--from`.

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

`bench` prints the median and the worst of each time:

| Time | Covers |
|---|---|
| Processor | Our work on a frame, until the graphics chip has it |
| Graphics | The graphics chip's work, by its own clock |
| Submit to finished | From handing the frame over until we see the chip has finished |
| Whole frame | Processor plus submit to finished |

If the driver can't time the graphics chip, Graphics shows "n/a". Without `--release`, every time is too high.
