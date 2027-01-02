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

`open` lets you fly around a saved scene in a window. `picture` draws the scene once, saves the picture and quits. `bench` draws it 300 times without a window, and prints how long the frames took. It draws at your main display's full size in pixels, at 1280x720 without a display, or at the size you give, such as `--size 1920x1080`. All three start at the scene's first viewpoint, or at the one you name with `--from`.

`change` changes an entity in a scene file, by its name or ID. This lifts a crate 5 metres and makes it blue, in a copy so the tests keep their scene:

```sh
cp crates/groundwork/tests/boxes.json boxes.json
cargo run --release -p groundwork -- change boxes.json crate --by 0,5,0 --color '#3f6fb5'
```

`add` puts a new one in, and `remove` takes one out:

```sh
cargo run --release -p groundwork -- add boxes.json box --position 3,0,-2 --name 'grey box'
cargo run --release -p groundwork -- remove boxes.json 'grey box'
```

`list` shows every entity's name and ID. Each command's `--help` has its other options.

To make drawing harder, give `open` or `bench` `--add-shapes 10000`. It adds that many boxes a metre wide, each bobbing and turning by itself. All of them are in view from the scene's first viewpoint, whichever one you start at, if the picture is 4:3 or wider.

| Control | Does |
|---|---|
| Mouse | Looks around, stopping at straight up and down |
| W A S D | Forward, left, back, right |
| E, Q | Up, down |
| Shift | 50 metres a second instead of 5 |
| Escape | Frees the mouse |
| Click | Takes the mouse back |
| Cmd+Q on a Mac, or the close button | Quits |

The box at the window's top left changes four times a second:

| Line | Says |
|---|---|
| FPS | How many frames were drawn in the last second. The screen limits it. |
| Processor, Graphics | How long each worked on the latest frame it finished, and on the slowest in the last second. Waiting for each other or the screen doesn't count, nor does fetching and handling mouse and key events. |
| Position | Where you are in metres, as x, y, z, like in the scene file |
| Facing | The compass direction, then how far up or down you look. North is -Z, and east is +X. |

The window opens with the mouse taken, so press Escape before you use the close button.

`bench` prints the median and the worst of each time:

| Time | Covers |
|---|---|
| Processor | Our work on a frame, including moving the added shapes, until the graphics chip has it |
| Graphics | The graphics chip's work, by its own clock |
| Submit to finished | From handing the frame over until we see the chip has finished |
| Whole frame | Processor plus submit to finished |

If the driver can't time the graphics chip, Graphics shows "n/a", in the window too. Without `--release`, every time is too high.
