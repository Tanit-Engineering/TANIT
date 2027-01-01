# Skills for working on Tanit

Skills for contributors and their coding assistants: claiming work, writing and watching a pull request, and the rules for each area of the code. Each folder is one skill in the [Agent Skills](https://agentskills.io) format. `AGENTS.md` routes to them.

Coding assistants that read project skills from `.agents/skills/` find them here. `.claude/skills` is a symlink to this folder. On Windows, enable symlinks (Developer Mode, then `git config core.symlinks true`) or point the tool at this folder.

These are not built into the app. The skills for agents that model through Tanit's MCP server are in [`skills/`](../../skills/README.md).

| Skill | Loads when the agent |
|---|---|
| [`tanit-contributing`](tanit-contributing/SKILL.md) | helps someone set up a fork, choose and claim an issue, and submit a contribution for review; the rules every PR follows |
| [`tanit-file-pr`](tanit-file-pr/SKILL.md) | opens or updates a pull request: the title, the body, the template lines the checks read, screenshots for UI changes |
| [`tanit-babysit-pr`](tanit-babysit-pr/SKILL.md) | has pushed a pull request: the local check, waiting for CI and the review bot, reading results, fixing real findings |
| [`tanit-full-stop`](tanit-full-stop/SKILL.md) | is asked to take a change all the way to a pull request ready for review, with nobody watching; never merges |
| [`tanit-takeover`](tanit-takeover/SKILL.md) | finishes someone else's pull request or stalled claim and keeps their credit |
| [`tanit-modernize`](tanit-modernize/SKILL.md) | brings an old pull request up to date and decides whether to keep, rework or close it |
| [`tanit-ground-rules`](tanit-ground-rules/SKILL.md) | adds a dependency, asset or wording: independence, licences, attribution, the product name |
| [`tanit-crash-safety`](tanit-crash-safety/SKILL.md) | writes non-test Rust, handles hostile input or investigates a crash report |
| [`tanit-commands`](tanit-commands/SKILL.md) | adds a command or decides which crate code belongs in |
| [`tanit-layers`](tanit-layers/SKILL.md) | decides whether code goes in Tanit or solidcore (kernel, ops), or works on kernel or geometry code |
| [`tanit-ui`](tanit-ui/SKILL.md) | adds a dialog, panel, camera input, icon or colour |
| [`tanit-shared-controls`](tanit-shared-controls/SKILL.md) | changes selection, picking, keys or a tool's start and finish, or wants a new option: shared controls, and options in the tool's panel |
| [`tanit-ui-text`](tanit-ui-text/SKILL.md) | adds a label, message or translation |
| [`tanit-file-formats`](tanit-file-formats/SKILL.md) | changes what a design saves, or touches import and export |
| [`tanit-preferences`](tanit-preferences/SKILL.md) | adds a setting or changes a default |
| [`tanit-kernel-rules`](tanit-kernel-rules/SKILL.md) | changes geometry, solidcore or a test expectation: one implementation, no fix flags, no new refusals of valid input, test changes with a derivation |
| [`tanit-repro-first`](tanit-repro-first/SKILL.md) | fixes a bug seen only on some machines (an OS, graphics driver, display scaling, the updater): evidence from a released build, a fix scoped to that condition |
| [`tanit-tests`](tanit-tests/SKILL.md) | places or runs tests |
| [`tanit-performance`](tanit-performance/SKILL.md) | works on slow code, the window thread or the wasm build |
| [`tanit-packaging`](tanit-packaging/SKILL.md) | prepares a release or changes packages |
| [`tanit-versioning`](tanit-versioning/SKILL.md) | inspects or applies TANIT release versioning, NATO generations, or stability policies |
| [`tanit-agent-tools`](tanit-agent-tools/SKILL.md) | runs the app, drives the control channel or changes MCP tools |

`tanit-file-pr`, `tanit-babysit-pr` (with its `pr-wait` watcher), `tanit-full-stop`, `tanit-takeover` and `tanit-modernize` are adapted from [tstack](https://github.com/t3dotgg/tstack) by Theo Browne, MIT licence ([LICENSE-tstack](LICENSE-tstack)).
