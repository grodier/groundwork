---
name: learn
description: Answer a question about this repo with a saved page that George can reread on a phone.
argument-hint: <question>
disable-model-invocation: true
---

George typed `/learn` with a question: $ARGUMENTS

Leave George one page that answers it, listed on the contents page, and reply with the link. Load the `plain-language` skill and use the words in `GLOSSARY.md`. With no question, ask for one.

## 1. Check it can start

- If an open PR changes files in `learn/`, stop and ask George to merge it first. Otherwise your contents page would drop its page.
- Fetch main and work on a new branch from it.
- Pick the kind:
  - **slice**: what one slice or PR did. It's history, so never replace one.
  - **engine**: everything else. If one in `learn/` already answers the question, ask George whether to update it. An update replaces that file, with a new date and commit.
- Pick the commit the page describes. It goes in every link and in the footer, and it comes from main so that links outlive branches:
  - an engine page describes the latest commit on main;
  - a slice page describes the commit on main where that slice was merged;
  - for the test program, use the latest commit on `prototype/language`.

## 2. Find the answer

Decide what George needs to know before the code makes sense. "How do shaders work together?" needs three things, in this order: what a shader is, how Vulkan and the graphics chip use them, and where ours are. "What does this check do?" may need only the code. Always end at our code, even if it's one file.

- **For the idea**, research it now rather than from memory. Start with official documentation, then look at how good teachers explain it: the problem it solves, the example they use, the mistake they warn about. Use what works in your own words and link the source. If a site is blocked, look for another copy, such as the docs' source on GitHub.
- **For our code**, read it yourself, at the commit you picked.

Every fact links to exact lines, an issue, a PR or a source you opened. Say when something is a guess, and say when no record explains it. Make clear what is true of the idea anywhere and what is a choice we made.

## 3. Write the page

Copy [page.html](page.html) to `learn/<a-few-words>.html` and replace everything in capitals. `KIND` is `engine` or `slice`. Write `<` and `&` in quoted code as `&lt;` and `&amp;`, or Rust types vanish. Keep its look and this order:

1. The answer, in a sentence or two.
2. A diagram, in the form picked below, drawn as SVG in the page.
3. The details: the idea first if the code needs it, then our code, with links to exact lines. A step about the idea has no code, so delete its `<pre>` and link to its source. What doesn't fit beside the diagram goes in sections below it.
4. One question, with its answer hidden until tapped.
5. The footer: when it was written, which commit it describes and which files it covers.

Pick the form that shows what is hardest to see from words alone. Use a second only if another part of the answer needs it.

- **Step by step**, for things that happen in order and need a sentence each. Give each part of the diagram the number of its step in `data-step`. The script hides the other steps, so all of them show if it doesn't run.
- **One picture**, for how parts fit together or compare.
- **Animation**, when the movement is the point: a value changing over time, two things running side by side, a shape being transformed. Keep it short, with a button to play and pause. It starts paused, on a frame that makes sense by itself, so it still explains something if scripts don't run.
- **Something to change**, such as a slider, when the idea is how one value affects another. It starts on a useful value.

Without steps, delete the step list, the Back and Next controls, the `data-step` attributes and the template's last script. An animation or slider brings its own script. Hide its controls until that script runs, as the steps do.

An engine page also has its place in the reading order on the contents page, lowest first. Look at the places of the other pages, and put it after every page the reader needs first: halfway between its neighbours, or 10 after the last. Pages in a `group` are listed together, where the lowest one goes, so reuse a group only if every page in it still comes after what it needs. `why_here` says in a few words why the page comes there, without relying on the one above it. A slice page has none of the three, because history is listed newest first.

The JSON block with the ID `learn` holds `group`, `place` and `why_here`, and repeats the footer for scripts to read. Use full 40-character commit IDs and list the files under the commit they were read at.

The page is one file. It loads nothing but the font.

## 4. Check it

- Open every link and check it says what the page says.
- Then have a fresh subagent read the page as a newcomer. Don't repeat this after your edits. Give it only a copy of the page, outside the repo, and tell it:

  > Read only <file>. You write Go and JavaScript every day, and know no Rust or graphics programming. You've never seen this project. List up to 15 things you still don't understand, the ones that matter most first. Above all, ask "why does this exist?" about every part the page names. Quote the words behind each question, and don't answer them.

  Answer each question in the page, link to the page that answers it, or drop it if the page's own question doesn't need it, and give the reason in the PR. Check each new fact as you did the others.
- Run `python3 .claude/skills/learn/contents.py learn`. It rebuilds the contents page, or names a page with missing details.
- Look at the page in a browser, 390 pixels wide, in light and in dark. Go through every step, play every animation, move every control and open the answer. Load it once with scripts off too. Nothing may stick out past the edge except code that scrolls in its own box.

## 5. Publish it

Update the artifact linked in `learn/README.md`; don't make a new one. List its files first, then send `index.html` and every page in `learn/` that it lacks or holds a different copy of. An earlier run may have failed to publish.

If the artifact can't be updated, carry on and tell George.

## 6. Open the PR

Open one small PR with only the page and the contents page. Then reply with the answer in one sentence, the link from `learn/README.md`, the page's name on it, and the PR. If publishing failed, link to the PR alone. Name any site George should allow because it was blocked.
