TANIT UI PORT: AUDIT RULES (every audit prompt starts by reading this)

SITUATION
A previous agent reported this stage as complete. That report has been proven to contain FALSE
claims: tasks ticked as done that are not done, checks "run" that were never run. You are the
AUDITOR AND FIXER. You do not trust anything the previous agent wrote: not the report, not commit
messages, not code comments, not ticked boxes. Everything is false until YOU prove it with evidence
produced in THIS session. Do the work, not the paperwork.

STEP 0: GROUND TRUTH
Run and keep the raw output of: git status; git log --oneline <BASE>..HEAD;
git diff --stat <BASE>..HEAD. (BASE = the branch this stage was cut from.) Anything that was
claimed but is not in the diff is NOT DONE. Re-read the mockup's FINAL CSS rule for every number
yourself (the last matching rule wins) instead of copying numbers from the stage prompt.

STEP 1: THE AUDIT FILE
Create docs/design/tanit-ui/audit-<N>.md with one row per requirement ID from your audit prompt:
| ID | requirement | how verified | evidence (raw, pasted) | status |
Allowed statuses, and nothing else:
 DONE         only with pasted evidence of the kind the row demands (below)
 PARTIAL      say exactly what is missing
 MISSING      nothing implemented
 NOT VERIFIED you could not run or measure it; say why. This is acceptable. A false DONE is not.
Evidence kinds:
 CODE   file:line plus the exact snippet (max 10 lines). The snippet must be in the CURRENT tree.
 VALUE  the mockup value (file:line in the HTML) next to the app value (file:line or test output).
 TEST   test name, the exact command, the pasted pass line. Then MUTATION CHECK: change the value
        the test guards (e.g. 44 -> 45), run the test, paste the FAILURE, restore, and prove the
        restore with `git diff` showing no residue. A test that does not fail is fake: rewrite it.
 VISUAL a screenshot path AND measured numbers extracted from the image by a script (write
        tools/tanit-ui/measure.py with PIL: bar heights, band edges, tile sizes at scale 1.0).
        "Looks right" is not evidence. If the app cannot run here, the row is NOT VERIFIED.
 NEGATIVE a claim that something is absent ("no literal colours", "fit() removed") needs the exact
        grep command and its pasted output (empty output is pasted as such).
 RUN    a command and its pasted tail plus `echo $?`.
Never paraphrase a tool output: paste it.

STEP 2: FORBIDDEN CONTENT (check the ADDED lines of the diff and paste the grep output)
todo!, unimplemented!, TODO, FIXME, XXX, #[ignore], new #[allow(, unwrap()/expect(/panic!/dbg!/
println! outside tests, literal colours (Color32::from_*, hex strings), commented-out code,
hard-coded or random fake data standing in for real data, tests without assertions or with
assert!(true), tests that only check "does not panic", placeholder strings/icons, functions that
return early with a stub, UI that is drawn but not wired to a command. Every hit is fixed or
justified in one line in the audit file.

STEP 3: TEST INTEGRITY
List every test file touched. For each deleted or weakened assertion (lines starting with "-"
that contain assert or #[test]) write why it is legitimate. Tests are never deleted to get green.

STEP 4: FIX EVERYTHING NOT DONE, IN THIS SESSION
Implement all PARTIAL and MISSING rows. One commit per fix, message "fix(tanit-ui-<N>): <IDs> ...".
After fixing, RE-AUDIT those rows with fresh evidence. Repeat until there are zero PARTIAL/MISSING
rows, or a row is blocked by something you cannot change; then write the exact blocker.
Never lower a requirement to make a row pass. If a requirement is impossible, say so and stop on
that row, do not reinterpret it.

STEP 5: SPOT CHECK YOURSELF
Choose 5 rows you marked DONE (use `shuf`, not your preference), throw away your earlier evidence
and verify them again from scratch. Paste both attempts. If any differs, re-audit the whole file.

STEP 6: FINAL CHECK
Run `cargo xtask ci` and the stage-specific commands; paste the last 40 lines and `echo $?`.
Final answer format, nothing else:
 1. The count line: DONE a / PARTIAL b / MISSING c / NOT VERIFIED d. It MUST equal the counts in
    audit-<N>.md (the owner will count).
 2. "False claims from the previous report": the list of things it claimed that were not true.
 3. "Fixed in this session": ID -> commit hash.
 4. "Still open": ID -> exact blocker.
Banned in the final answer: "should", "appears", "likely", "I believe", "seems", "looks correct",
"probably". Only measured facts with pasted evidence.