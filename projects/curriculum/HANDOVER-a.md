# Batch A handover

- Goal: build eval topics p01 p02 p03 p04 m01-m07 (docs/14-eval-topics.md), one Sonnet builder per topic, then commit on eval-a.
- Done: p01 (pass, visual 3, lowered from 4), p02 (pass, visual 3, lowered from 4), p03 (pass, visual 3).
- p04: recorded pass=false, not run. Two builders were blocked.
- Remaining: m01 m02 m03 m04 m05 m06 m07. m01 builder was blocked and wrote nothing.
- Blocker: from p04 on, the Claude Code worktree guard refuses subagent Bash commands that name projects/eval/ ("runs a string through eval"). Even a plain `mkdir -p .../projects/eval/m01` is refused. This is a harness false positive on the path word "eval", not a Prayog issue. p01-p03 ran before it started. The fix needs the user: adjust the guard or permissions, or rename the eval folder. Agents were told not to route around it.
- Rerun p04 when unblocked (its result.json is a placeholder).
- Traps: scene_save only writes web/src/scenes/<name>.json, so copy it into the project folder and delete the web/src copy. The contact sheet shows content left-shifted in column 1.
