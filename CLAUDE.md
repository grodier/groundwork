# CLAUDE.md

An original open-world game and the engine built alongside it, written in Rust and drawing with Vulkan. Plans and progress are in the tracker, not here.

Change scenes with `groundwork`, run as `cargo run --release -p groundwork -- …`, and never edit the file. `groundwork --help` lists its commands.

## Agent skills

- Skills: `/discover`, `/shape`, `/build`, `/review`, `/explain`, `/teach`, `/retro` from grodier/agent-skills (cloud sessions in the Game engine environment install them). `/checkpoint` and `/learn` live in this repo
- Tracker: GitHub issues (grodier/groundwork)
- Knowledge: `GLOSSARY.md` and `adr/`
- Check: `./check.sh`, which every PR also runs
- Tiers: `/checkpoint` merges a `tier:auto` slice itself. Any other slice waits for the user. `tier:glance` isn't used here

### Design

- Each borrowed library is used in one crate, and its types never leave that crate. Three exceptions: `glam` is used everywhere, `egui`'s output passes from `tools` to `render`, which draws it, and `crate-rules`, which checks the other crates, may share `serde_json` with `world`.
- Add a trait or shared interface when a second real version exists, not before. Until then, a crate offers plain functions with our own types.
- Test each crate at its boundary, so the library inside can be swapped without changing the tests.
- Keep calls between crates coarse: pass whole lists once per frame.

### Teaching

George is learning Rust and knows Go and JavaScript well. `/checkpoint` collects the new Rust ideas in its slices as possible lessons. For any other PR, explain them in the session. Never explain them in code comments.

### Writing

Write for a busy reader on a phone. Lead with the outcome. Every sentence tells the reader
something they lack; cut the rest. Plain words over jargon; name the thing, not its category.
Skip what the diff, CI or the code already shows. Code should be clear without comments.
Public API may have comments that say why. Anywhere else, a comment is the last resort: first
try a better name, a refactor or a simpler solution. If none works, write one that starts
`why: `. For PRs, issues, docs and explanations, load the `plain-language` skill.

Never put Claude session links in commits, PRs or issues: the repo is public.
