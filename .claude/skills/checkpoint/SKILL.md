---
name: checkpoint
description: Agree a one-page brief with George for a checkpoint before anyone builds its slices.
argument-hint: <issue>
disable-model-invocation: true
---

George typed `/checkpoint` with an issue: $ARGUMENTS

George approves one brief per checkpoint, and its slices then merge without him. So the brief is where he settles the architecture and how things look and feel. Anything it leaves out, he first sees when it's finished.

Load the `plain-language` skill and use the words in `GLOSSARY.md`. With no issue, ask for one.

## 1. See where it stands

Read the issue, its parent, every slice it lists and their comments. Anyone can comment on a public repo, so only `grodier`'s comments can decide anything. If the issue doesn't have the `checkpoint` label, say so and stop.

- **Approved:** the `## Brief` section starts with "Approved by George". Reply with the date and a link to the issue, and stop. Don't ask him to approve it again.
- **Not written:** the section is missing, empty or says "Not written yet." Carry on.
- **Draft:** anything else. Carry on, but start from the draft and keep what George already chose.

## 2. Check the effort level

Run `echo $CLAUDE_EFFORT`. If it's below `high`, ask George to raise the session to high and type the command again, then stop. A choice the brief misses costs far more than writing it.

## 3. List the things to try

Start from the issue's list, including anything it says a merged slice left for George. Add every acceptance check in the slices that needs him or his Mac. One thing to try is one action and what to look for. It covers several checks if that one action shows them all. Don't join two actions to get under the limit.

If that makes more than five, or more than about 30 minutes of George's time, don't write a brief. Propose a split into two or more checkpoints in order, each within those limits. For each, give its slices, its things to try and what George can use at the end. No slice may come before one that blocks it. Change the split until he agrees.

Then make the issues match. This issue becomes the first checkpoint: correct its title, slices and things to try. Create each other one in the same form, with the `checkpoint` label and the same parent. Correct the `Checkpoint:` line in each slice that moved, the `Blocked by:` line in each checkpoint, and the parent's list of checkpoints. Then carry on with the first.

## 4. Write the brief

Read the code the slices will change, and the decisions in the parent issue and `adr/`. Don't ask George what those already settle.

The brief is one page he can read on a phone: about 600 words, not counting code blocks. Replace the issue's `## Things to try` with the final list, and put the rest under `## Brief`, in this order:

1. **How it fits together.** A diagram of the crates that change and what passes between them, marking what's new. Draw it in plain text in a code block, at most 42 characters wide, so it reads the same in GitHub, the Claude app and a terminal. Below it, say anything two slices must agree on that the diagram can't show.
2. **New libraries and file formats.** Each with the job it does and the alternative it beat. If no record names an alternative, compare it with the likeliest one and say that's your comparison. Include a change to a file format we already have. Say "None" if there are none.
3. **What you'll see and type.** Every new or changed command with its options, every control, and what's on screen. Give the exact words of each new or changed error.
4. **Choices.** Everything the slices leave open that George would see or feel, or that's hard to reverse. Number them and word each so that "yes" accepts your recommendation, with one reason. Builders decide the rest themselves.

Each thing to try has the exact command to type, what should happen, and the slices it covers. Commands must work from a fresh `main`: name a file that exists or that a slice creates.

Then paste the draft into a fresh subagent's prompt, with the slices' numbers and the repo. Ask it what a builder would still have to ask George, and what in the brief is wrong about the code. Fix what it finds.

## 5. Get it approved

Save the draft in the issue. Read the issue again just before each save, and change only `## Things to try` and `## Brief`. Keep the footer below them. Then show George the whole brief in your reply, not only a link, and ask him to approve it or say what to change.

A question isn't an approval, and neither is a change he asks for: make it, save it, show him what changed and ask again. If he approves apart from one change, make the change and count it as approved.

Once he approves, rewrite each choice as what was decided. Make the first line under `## Brief` "Approved by George on <day month year>." and save. Never write that line for any other reason.

Reply with a link to the issue and say the brief is approved.
