# Glossary

What our words mean. Use them in issues, code and commands.

| Word | Meaning | Not | In code |
|---|---|---|---|
| Scene | A saved area and everything in it, held in one file. A film scene is a cutscene | place, level, map | `Scene` in `world` |
| Entity | Anything that exists in a scene, with an ID that never changes and a name anyone can edit. The word doesn't mean we use an entity component system | thing, object, actor | `Entity` in `world` |
| Shape | A built-in form an entity can have, such as a box, pillar or cone | model | `Form::Box` in `world` |
| Model | A form made in a tool such as Blender and loaded from a file | shape | `Form::Model` in `world` |
| Viewpoint | A named position and direction to look from | camera | `Viewpoint` in `world` |
| Picture | An image of a scene drawn without opening a window | screenshot | `Picture` in `render` |
