# Glossary

What our words mean. Use them in issues, code and commands.

| Word | Meaning | Not | In code |
|---|---|---|---|
| World | The whole place the game happens in, and everything in it | scene | the `world` crate |
| Scene | A saved area and everything in it, held in one file. A film scene is a cutscene | place, level, map | `Scene` in `world` |
| Entity | Anything that exists in a scene, with an ID that never changes and a name anyone can edit. The word doesn't mean we use an entity component system | thing, object, actor | `Entity` in `world` |
| Appearance | What an entity looks like: a shape or a model | form | `Appearance` in `world` |
| Shape | A built-in appearance, such as a box, pillar or cone | model | `Appearance::Box` in `world` |
| Model | An appearance made in a tool such as Blender and loaded from a file | shape | `Appearance::Model` in `world` |
| Viewpoint | A named position and direction to look from | camera | `Viewpoint` in `world` |
| Camera | A position to draw a scene from and the way it faces | viewpoint | `Camera` in `render` |
| Picture | An image of a scene drawn without opening a window | screenshot | `Picture` in `render` |
| Engine | All the parts that show, change and run a world, whichever game it is | game, app | the crates in `crates/` |
| App | The part of the engine that stays running: it holds the window and runs the main loop until you quit | engine, window | the `app` crate |
| Main loop | What the app repeats until you quit, once for each frame | game loop | `run_main_loop` in `app` |
