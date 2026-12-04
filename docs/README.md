# docs

Navigation aids. Code and tests are the source of truth; fix the page if it disagrees.

| Page | Use it to |
| --- | --- |
| [codebase-map.md](codebase-map.md) | find the owner of a module and the test that guards it |
| [ci.md](ci.md) | see what CI runs (jobs, blocking or not), the same commands locally, and what CI does not cover |
| [publishing.md](publishing.md) | publish `rustcanvas` and `rustcanvas-cli` to crates.io (order, commands, what cannot be undone) |
| [testing-guide.md](testing-guide.md) | run, drive and test apps headless and on devices without getting stuck |

Other references: [../CLAUDE.md](../CLAUDE.md) (rules), [../README.md](../README.md) (goal, design, roadmap), [../skills/rustcanvas/SKILL.md](../skills/rustcanvas/SKILL.md) (the agent skill: writing apps, scaffolding).

## Finding things fast
- All tests: `cargo test`. One app: `cargo test -p todo`. One test: `cargo test -p todo <name>`.
- Agent commands: `rustcanvas/src/agent.rs` (`HELP`). Widget list: `grep -n "pub fn" rustcanvas/src/ui.rs`.
- Action ids are strings like `Filter:Active`; find an app's ids in its `action_id`.
