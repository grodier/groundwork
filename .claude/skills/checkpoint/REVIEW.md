# Review the whole checkpoint

If a comment of yours on the checkpoint starts with "Reviewed as one piece", don't review again, even if slices were added since. Finish its rows without a result, as section 2 says.

## 1. Review

Find where the checkpoint began: the commit on `main` just before the first of its slices merged. Give one fresh subagent, at high effort, the range from there to `main`, the checkpoint issue, the slices and their PRs. Don't give it your own view of the work. Tell it to look hardest at anything in the range that isn't a slice, because nobody has checked that against the brief. Ask it to report on each of these, with evidence, even when it finds nothing:

1. **The features work together.** Run the real commands on Linux, in the combinations the user will try. Look at every picture they make.
2. **What was built matches the brief.** Compare it with every part of `## Brief`. List every difference, even one that looks like an improvement.
3. **Nothing is built twice or named two ways.** Read the new functions, types and tests side by side, and look for older code that already did the job.
4. **The docs match the code.** Check the README, glossary, decision records, help text, `CLAUDE.md` and the `engine` pages in `learn/`. Run each command the README gives, except `./setup.sh`.
5. **Every acceptance check has evidence.** Open it and confirm that it shows what the check says. A check without evidence must be in `## Things to try`.

Each finding names the file and line, what goes wrong and the smallest fix.

## 2. Deal with what it finds

Confirm each finding yourself, by running it or reading the code. Then, before you fix anything, comment on the checkpoint: "Reviewed as one piece, from <commit> to <commit>", even if it found nothing. Add a table with each finding and each name under `## Names to fix`, what you'll do about it, and the result. A wrong one's result is "dropped", with the reason. Fill in the others as soon as you have them, because a later session does only the rows without one.

- **A difference from the brief** is the user's to accept. Add it to the checkpoint under `## Differences from the brief`: what the brief says, what was built, why, and whether you'd keep it. Don't fix it unless it's a plain mistake.
- **A missing check**: get the evidence now, and add it to the slice's PR. If it needs the user's Mac, add it to `## Things to try` instead, joined to one that uses the same command if there is one. If that would make more than five, file it as an issue.
- **Anything else** gets fixed. Give one builder all the fixes, and the renames under `## Names to fix`, on the branch `claude/checkpoint-<number>-fixes`, for one PR. If the branch or its PR already exists, carry on with it. Have it reviewed like a fix, then merge it as [BUILD.md](BUILD.md) section 4 says, treating it as `tier:auto`. If a fix is too big for that PR, file it as an issue.
