# CLAUDE.md

An original open-world game and the engine built alongside it. Block 1 (#2) is planned; there is no engine code yet. The engine is Rust, drawing with Vulkan.

## Agent skills

- Skills: `/discover`, `/plan`, `/build`, `/review`, `/explain`, `/teach`, `/retro` from grodier/agent-skills (cloud sessions in the Game engine environment install them)
- Tracker: GitHub issues (grodier/groundwork)
- Knowledge: `GLOSSARY.md` and `adr/`
- Check: `./check.sh`, which every PR also runs
- Tiers: `tier:auto`, `tier:glance`, `tier:review`

### Design

- Each borrowed library is used in one part of the engine, and its types never leave that part. Two exceptions: `glam` is used everywhere, and `egui`'s output passes from `tools` to `render`, which draws it.
- Add a trait or shared interface when a second real version exists, not before. Until then, a part offers plain functions with our own types.
- Test each part at its boundary, so the library inside can be swapped without changing the tests.
- Keep calls between parts coarse: pass whole lists once per frame.

### Writing

Write for a busy reader on a phone. Lead with the outcome. Every sentence tells the reader
something they lack; cut the rest. Plain words over jargon; name the thing, not its category.
Skip what the diff, CI or the code already shows. Comments only on public API, and only to
say why. For PRs, issues, docs and explanations, load the `plain-language` skill.
