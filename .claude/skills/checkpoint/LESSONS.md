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
- Make all the pages on one branch, `claude/checkpoint-<number>-lessons`. Push after each page, and open one PR after the last.
- If another open PR changes `learn/`, don't stop. After you merge `main` into the branch, run `contents.py` again.
- After the newcomer step, have a fresh subagent check every page against the code and sources it links to. Fix what it finds, then merge the PR like a `tier:auto` slice.
- Publish once it's merged. Instead of replying, add the link from `learn/README.md` to each line under `## Lessons`, and put the lines in the order of the contents page. If publishing failed, link to the PR and tell the user at the end.

## 3. One Rust change to write

Skip this if the checkpoint already has `## A Rust change to try (optional)`.

Offer one change the user could write themselves in about 20 minutes, using one Rust idea from the pages or the slices. It must be useful, but nothing may depend on it. Put it on the checkpoint under `## A Rust change to try (optional)`:

- what to change and why it's useful
- the file and function, and the existing code to copy the idea from
- how to tell it worked: the command to run, and what it prints before and after

Make the change yourself first in a throwaway worktree to check that it works and is small. Don't push it, and don't show it unless the user asks.
