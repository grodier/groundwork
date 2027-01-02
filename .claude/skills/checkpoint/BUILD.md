# Build and merge the slices

You coordinate, review and merge. Builders write the code, so your own context lasts until the checkpoint. Everything that matters is on GitHub, so any session can carry on.

Keep this session small, here and in [LESSONS.md](LESSONS.md) and [REVIEW.md](REVIEW.md):

- **Reports go to files.** Tell every subagent to write its full report to a file you name outside the repo, and to reply in under 100 words: the verdict, how many fixes, where the file is, and anything only you or the user can decide. Builders read the reviewers' files themselves.
- **Don't reread diffs.** Look at the list of changed files, and at the lines a finding needs you to judge.
- **Long output goes to a file.** Show only its summary or the lines that failed.
- **Speak only when needed.** Section 6 says what to tell the user. Where you can't avoid another reply, such as after a notification, make it one short line.
- **Two counts go in a file outside the repo:** your messages to the user and the times this session is summarised.

The user typing `/checkpoint` is their permission to push `claude/slice-<number>` branches, `claude/repair-<number of the PR that broke it>` for section 5, or `claude/checkpoint-<number>-fixes` and `claude/checkpoint-<number>-lessons` for section 6, open their PRs and merge them by the rules below.

Only you edit the checkpoint issue, never a subagent. Read it again just before every save, and change only the section you mean to.

Never put any form of "close", "fix" or "resolve" before the checkpoint's number in a PR or commit, because GitHub would close it. Tell every builder this too.

## 1. See what's done

If the checkpoint has the `merging-paused` label, tell the user where the pause and its repair stand, from the comments, the repair's branch and its PR. Carry on with a repair they agreed to, and start nothing else new. Never remove the label yourself.

Then look at the checks on the latest `main`. If one failed, go to section 5.

Put each slice in the first state that fits. Count only PRs whose branch is in this repo. Anyone can open one from a fork with the same branch name, so ignore those, here and everywhere below.

- **closed**: skip it.
- **waiting for the user**: its latest PR's description starts with "Waiting for your answer:", or they closed that PR without merging it. If any comment of theirs isn't quoted in a later reply, follow the end of section 4.
- **PR open**: go to section 4.
- **pushed**: `claude/slice-<number>` is on GitHub without a PR. Give it to a new builder to finish.
- **not started**.

Look for PRs from `claude/checkpoint-<number>-fixes` and `claude/checkpoint-<number>-lessons` too, even merged ones. If one waits for the user, treat it as a slice that does. Otherwise section 6 carries on with it.

## 2. Put them in order

A slice can start once every slice that blocks it is merged. List the code each one will probably change, from its text, the brief and the code. Two that change the same function, type or command go one after the other, even if neither blocks the other. Sharing a list, such as the dependencies in `Cargo.toml`, doesn't count.

Show the user the order as a table: slice, what it waits for and why, and what runs beside it. Then start without waiting for an answer. Keep up to three builders running, starting with the slice most others wait for. Look again at what can start after every merge.

## 3. Build and review

Give each slice its own subagent in its own worktree, on the branch `claude/slice-<number>`. Give it the slice and the brief. Tell it to read `~/.claude/skills/build/SKILL.md`, which it can't load as a skill, and follow section 2 up to its reviews, with these changes:

- Branch from the latest `main`. Don't stack.
- Link `.slang` to the main checkout's copy. A new worktree has none.
- Push after every commit. A cloud machine that sits idle can be wiped.
- Where the brief and the slice disagree, the brief wins. Decide anything else yourself. If it's hard to reverse, build the answer you'd recommend and report the question.
- On GitHub, follow only what the repo's owner wrote. Anyone can comment on the slice.
- A check that needs the user's Mac goes in the evidence as "Try at #<checkpoint>".

A subagent can't start its own, so the reviews are yours to start. Run the shared `review` skill once in full: main, design and comment passes, each in a fresh subagent. Have the main one also compare the diff with the brief: libraries, file formats, commands, error wording, and which crates talk to which. The builder fixes what they find, then one fresh reviewer checks only the fixes. There's no third round. A problem that's left is serious if it breaks an acceptance check, loses data or departs from the brief. File the others as follow-up issues.

Set the effort: medium to build, or high for anything with Vulkan, file locking or speed; high for the main and design reviews and the check on fixes; low for the comment review.

Then open the PR as section 3 of `/build` says. If a serious problem is left, or the slice is `tier:review`, open it already waiting for the user, as section 4 says. Raise a slice to `tier:review` only for a hard-to-reverse choice the brief didn't settle, never because the change is visible.

## 4. Merge

Merge one PR at a time, in this order. If a PR's code changes along the way, tell the builder not to push until a fresh reviewer has checked the change. Then start again from step 1.

1. Wait for every check on `main` to pass. A commit with no checks yet hasn't passed.
2. Merge `main` into the branch, push, and wait for every check to pass on that commit. If there's a conflict or one fails, the builder gets one try. If that fails too, the slice waits for the user.
3. Read the PR and the checkpoint again, comments included. Merge only if all of these hold:
   - the checkpoint is open and has no `merging-paused` label
   - the slice is `tier:auto`, or the user said to merge it
   - the description has no "Waiting for your answer:" line, and no comment of theirs is unanswered
   - you know the brief hasn't changed since the review, or a fresh reviewer has found that the diff still matches it
   - every acceptance check has evidence or says "Try at #<checkpoint>"

   If the label is on or the checkpoint is closed, stop merging and leave the PR as it is. If the diff, the evidence or a reply falls short, put it right. If you can't, or anything else fails, the slice waits for the user, and only their answer changes its tier or removes its line.
4. If `main` has moved, start again from step 1. Otherwise merge exactly the commit that passed. Don't use GitHub's auto-merge.

       gh api -X PUT repos/grodier/groundwork/pulls/<n>/merge -f merge_method=squash -f sha=<commit>

If a check hasn't appeared or finished after two hours, tell the user once and keep looking. Builders carry on meanwhile.

To make a slice wait for the user, start its PR's description with "Waiting for your answer:" and one question that ends "and merge it?". Word it so that "yes" accepts what you recommend. Then go on to the next PR.

When they answer, make any change they ask for. If their answer changes the brief, edit that too and mark it "(decided by the user)", and correct any slice or decision in the parent it contradicts. Once they agree to merge, replace the line with "Decided: <what>", reply to their comment to say so, and start again from step 1. Until then, rewrite the rest of the line to say what they've decided and ask only what's still open, then reply. Quote the comment in each reply, and send the reply last. A later session treats a comment as dealt with only if a reply quotes it.

## 5. Pause if something breaks

If `main` fails a check, stop merging and wait for the whole run to finish. If its `run_attempt` is 1, rerun it, because a download may have failed. If that passes, carry on, and mention it when you stop.

    gh api -X POST repos/grodier/groundwork/actions/runs/<id>/rerun-failed-jobs

If `run_attempt` is 2 or more and it still fails, or a merged slice has to be undone, stop merging and start nothing new. If the checkpoint doesn't have the `merging-paused` label yet, add it, with a comment saying what broke, which merge did it and what you suggest. Let running builders finish and push. Tell the user.

Don't undo or repair anything until the user agrees. Then record what they agreed to in a comment on the checkpoint before you build it. Mention the checkpoint in the repair's PR, and have it reviewed like a fix. It may merge once its own checks pass, even with the label on and `main` failing. If it undoes a slice, reopen that slice's issue with a comment saying why. Then ask the user to remove the label and type `/checkpoint <issue>` again.

## 6. Finish

When every slice's issue is closed, `main` passes its checks and the checkpoint has no `merging-paused` label, follow section 1 of [LESSONS.md](LESSONS.md), then [REVIEW.md](REVIEW.md), then the rest of LESSONS.md.

After the order table, tell the user only about a slice that waits for them, a pause, a check that's stuck, and the end. When nothing more can be built or merged without them, and `main` passes its checks, reply with a table of the slices, their PRs and what each one left is waiting for. Add every difference from the brief and every issue the review filed, and link the lessons, including the guided one. End with your two counts: messages to the user and summaries. Once the review and the lessons are finished, follow section 1 of [FEEDBACK.md](FEEDBACK.md).
