# Decision log

Short decisions, one line each, as `YYYYMMDD: Decision. Why.` Larger decisions get their own record in this folder.

- 20261016: Add the summary reading rules as a continuation of the instructions' last list, not under their own heading. A separate heading made Qwen3.5 4B write only next steps for long, noisy meetings (#161).
- 20261202: Ban code comments, with a ratcheted check, and move decision comments into per-area notes. Comments excused workarounds and went stale without failing a check (see 20261202-no-code-comments.md).
- 20261206: Lint the frontend with Oxlint, not ESLint. `typescript-eslint` blocked the update to TypeScript 7, and Oxlint has the same rules without the `typescript` package (#260).
