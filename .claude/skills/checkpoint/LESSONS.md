# Prepare the lessons

## 1. Before the final review: what would stop a newcomer

Skip this if the checkpoint already has `## Possible lessons`.

For each merged slice, give a fresh subagent the diff and the code around it, but not the PR's description or comments. Tell it:

> Read this as someone who writes Go and JavaScript every day, and knows no Rust, no graphics programming and nothing about this diff. List every place you'd stop and ask a question. Write each as the question you'd ask, with the file and line. Cover four kinds:
>
> - **why it's built this way:** which crate or type owns what, why it's split there, and what happens in what order
> - **names and words:** a name that doesn't say what it is, or a word you don't know
> - **outside ideas:** graphics, operating system and library terms
> - **Rust:** syntax or habits that Go and JavaScript don't have
>
> Don't answer the questions, and don't leave one out because it seems basic. Mark the ones where a better name would remove the question, and suggest the name.

Have one more subagent sort all the lists together, by these rules, and write both sections to a file. Then add both to the checkpoint in one save:

- **A better name removes the question:** add the old name, the new one and the file to `## Names to fix`. Skip a name that a library or the brief chose.
- **A page in `learn/` or the glossary already answers it:** leave it out.
- **The rest** are possible lessons. Group the questions that share an answer under one broader question. Add at most eight groups for each slice to `## Possible lessons`, one line each: the question and the slices it came from. Choose the ones that most other questions depend on.

## 2. After the final review: up to three pages

Write your picks down first, so that a later session finishes the same pages. If the checkpoint has no `## Lessons`, add it with one line for each page, at most three: its question, with no link yet. Write "None" if nothing is worth a page. If it's already there, never pick again, even if slices were added since. Finish the lines without a link, starting from what's on the branch, in its PR or already merged.

Start with a lesson the checkpoint asks for. Then put how the engine fits together first, what the user needs in order to judge the things to try next, and Rust last. Prefer an idea that several slices use.

Make each page by reading and following [the learn skill](../learn/SKILL.md), with these changes:

- Don't ask the user anything.
- Make all the pages on one branch, `claude/checkpoint-<number>-lessons`. Push after each page, and open one PR once section 3's lesson is on it too.
- If another open PR changes `learn/`, don't stop. After you merge `main` into the branch, run `contents.py` again.
- After the newcomer step, have a fresh subagent check every page against the code and sources it links to. Fix what it finds, then merge the PR like a `tier:auto` slice.
- Publish once it's merged. Instead of replying, add the link from `learn/README.md` to each line under `## Lessons`, and put the lines in the order of the contents page. If publishing failed, link to the PR and tell the user at the end.

## 3. A guided Rust lesson

Skip this if `## A Rust change to try (optional)` on the checkpoint has a link. If the section is missing, add it first, saying what the change is for. If it has no link, finish that lesson, as in section 2. Add the link once it's published.

On section 2's branch, add a page that guides the user through a useful change in about 20 minutes, with one Rust idea from the pages or the slices. It offers no choices, and nothing may depend on it. Follow [the example](../../../learn/add-a-frames-option.html), whose parts replace the learn skill's page order:

1. **Where we're going:** real output from the end, and the Rust idea.
2. **Small steps:** each has one edit, the exact code, a command and its exact output, even a compiler error. Then what to notice, in a sentence, and the likeliest mistake with its fix. Explain more only by link.
3. **Then try it alone:** a small change with the same idea, its answer hidden until tapped.

Do it all yourself first in a throwaway worktree, and never push the change. Instead of the newcomer step, a fresh subagent follows the lesson from a clean `main`, doing only what it says. Fix what trips it.
