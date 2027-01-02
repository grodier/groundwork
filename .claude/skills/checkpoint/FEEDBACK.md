# Turn feedback into fixes

## 1. Ask them to try it

Put `## Ready to try` at the top of the checkpoint issue, in place of any earlier one. Start it with the commands that bring their Mac up to date, then a checklist:

- the first time, everything under `## Things to try`, copied in full, then the optional item below
- after that, only what a fix has changed since they last said it works, with its exact command and a few words on what's different, and anything they haven't answered yet

The optional item is "Read one file (optional, about 10 minutes)". Link to the file that most of the next checkpoint's work will build on, say in a sentence what it does, and ask which names or parts are confusing. Leave it out if there's no next checkpoint.

End the section by recommending that they type `/checkpoint <issue>` in a new session and answer there, because the old one is long and may lose details.

Reply with the same list, any question still open and the same recommendation.

If nothing but the optional item is left to try, and no question is open, keep the last list, and ask them to close the issue and type `/checkpoint <issue>` once more. Never close it yourself.

## 2. Sort what they say

First quote what they said in a comment on the checkpoint. If part of it answers an open question, quote that part in the question's row instead, and clear the row's result until you have the new one. The repo is public, so leave out names, folder paths and anything else private. Then split it into separate points, and add them to that comment as a table: what they said, what it became, and the result, which is an issue, a tick or an open question. Fill in each result as soon as you have it, because a later session finishes the rows without one.

Each point is one of:

- **works**: tick that thing to try once all of it works. "All good" ticks everything still on the list.
- **broken**: it doesn't do what the brief or a slice says.
- **change**: it does what was agreed, but they want it different. If they give a direction but no amount, choose one and say what you chose. A confusing name, or code that could be simpler, is a change.
- **later**: a new idea, anything they say can wait, or code they still wouldn't follow with better names. For that, ask for a page in `learn/` that explains it.

If a point could mean two things, ask before you tick anything or make an issue from it. If something is broken only on their Mac, ask for what a builder needs to find it. Ask everything in one message, with the answer you'd guess, and carry on with the clear points meanwhile.

## 3. Make the issues

If an open issue already covers the point, use it instead of making one. But if the point is broken or a change, use only an issue that belongs to an open checkpoint. Otherwise make a new one and link the old one. Use only issues the repo's owner opened. If one of those says `Checkpoint: #<checkpoint>` but isn't in that checkpoint's slices, add it.

- **broken** and **change**: one issue each, starting `Checkpoint: #<checkpoint>`, with their words quoted, one to three acceptance checks, `tier:auto`, and the thing to try that shows it's fixed, if there is one. If a change contradicts the brief or a decision in the parent, edit that first and mark it "(decided by the user)". Then make the issue, add it to the checkpoint's slices, and only then fill in its row. Finish one point before you start the next.
- **later**: one issue each, with no checkpoint. Name the parent in its text, but don't make it a sub-issue, or the parent could never finish.

Show them the finished table. Then follow [BUILD.md](BUILD.md) without waiting for an answer.

## 4. When the checkpoint is closed

First read your comments that quote their feedback, and add a row for any point in them that has none. Sort any feedback they've given, here or in a comment, that no comment of yours quotes. Then finish every row without a result, as sections 2 and 3 say. But give new issues no checkpoint, and don't build them. Then ask which parts of the workflow to keep, change or drop, and file each change as an issue. If a slice is still open, say so, but don't build it. Then stop.
