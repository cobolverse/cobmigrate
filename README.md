# cobmigrate

Finds the COBOL that only Micro Focus or only IBM compilers take, and rewrites it so that every compiler does.

**Try it in the browser: [cobolverse.github.io/cobmigrate](https://cobolverse.github.io/cobmigrate/)**

```
$ cobmigrate --diff=all invoice.cbl
--- invoice.cbl
+++ invoice.cbl
@@ -1,10 +1,10 @@
-      $SET ANS85 NOTRUNC
+      *$SET ANS85 NOTRUNC
        IDENTIFICATION DIVISION.
        PROGRAM-ID. INVOICE.
        ENVIRONMENT DIVISION.
        INPUT-OUTPUT SECTION.
        FILE-CONTROL.
-           SELECT OPTIONAL INV-FILE ASSIGN TO DYNAMIC INV-PATH
+           SELECT OPTIONAL INV-FILE ASSIGN USING INV-PATH
                ORGANIZATION LINE SEQUENTIAL.
        DATA DIVISION.
        FILE SECTION.
@@ -11,22 +11,22 @@
        FD INV-FILE.
        01 INV-LINE PIC X(40).
        WORKING-STORAGE SECTION.
-       78 MAX-LINES VALUE 3.
+       01 MAX-LINES CONSTANT AS 3.
        01 INV-PATH PIC X(20) VALUE "invoice.txt".
-       01 LINE-COUNT PIC X(2) COMP-X VALUE 0.
+       01 LINE-COUNT BINARY-SHORT UNSIGNED VALUE 0.
+       01 CURRENCY-CODE CONSTANT AS "EUR".
        01 INVOICE.
            05 CUSTOMER PIC X(10) VALUE "ada".
-           78 CURRENCY-CODE VALUE "EUR".
            05 AMOUNT PIC 9(5)V99 OCCURS MAX-LINES VALUE 19.95.
        PROCEDURE DIVISION.
        MAIN-PARA.
-           CALL "CBL_TOUPPER" USING CUSTOMER BY VALUE 1
+           MOVE FUNCTION UPPER-CASE(CUSTOMER(1:1)) TO CUSTOMER(1:1)
            DISPLAY CUSTOMER CURRENCY-CODE
-           PERFORM UNTIL EXIT
+           PERFORM UNTIL 1 = 2
                ADD 1 TO LINE-COUNT
-               IF LINE-COUNT NOT< MAX-LINES
+               IF LINE-COUNT NOT < MAX-LINES
                    EXIT PERFORM
                END-IF
            END-PERFORM
            DISPLAY AMOUNT(MAX-LINES)
-           STOP RUN RETURNING 0.
+           STOP RUN WITH NORMAL STATUS 0.
```

## Install

```
cargo install --git https://github.com/cobolverse/cobmigrate
```

## Use

```
cobmigrate src/                    # what isn't portable, and what to write instead
cobmigrate --diff src/             # the changes --fix would make
cobmigrate --fix src/              # make the safe ones
cobmigrate --fix=all src/          # and the ones to read afterwards
cobmigrate --from ibm src/         # one vendor's rules
cobmigrate --format sarif src/     # for GitHub code scanning
cobmigrate --explain level-78      # what one rule means
```

It exits with 1 when it found something, so it works as a CI check. `*> cobmigrate: ignore level-78` at the end of a line lets that line through.

It reads fixed and free format and guesses which one a file is in. It works on tokens and doesn't need the program to parse, so copybooks, `EXEC CICS` and code from the seventies are fine. In fixed format, a rewritten line that gets too long is wrapped at column 72, and columns 73 to 80 stay as they were.

## What it does with a finding

| | |
|---|---|
| Rewrites it with `--fix` | The new code means the same: `78 MAX VALUE 3.` becomes `01 MAX CONSTANT AS 3.`, `NOT=` becomes `NOT =`. |
| Rewrites it with `--fix=all` | It means the same unless the program relies on something cobmigrate can't see. The finding says what: `COMP-X` becomes `BINARY-SHORT UNSIGNED`, and that has another byte order. |
| Tells you | There is no equivalent, or the choice is yours: `EXEC CICS`, `DISPLAY ... AT`, `CHAIN`. The finding says what to look at. |

`--strict` also reports what both compilers take but ISO COBOL doesn't have, such as `COMP-3` and `RETURN-CODE`.

## How it's checked

"Portable" here means that it was tried. The two compilers are GnuCOBOL 3.2 and GCC's gcobol 16, with no dialect option.

- Each of the 57 rules has a program in `tests/rules/` that uses the construct. For the 36 rules with a rewrite, both compilers have to take the rewritten program and print the same thing. All the results are in [`data/evidence.json`](data/evidence.json), and CI runs them again.
- 200 random programs from [crustsmith](https://github.com/cobolverse/crustsmith) are translated into Micro Focus and IBM dialect, rewritten by cobmigrate, and have to print what the original printed.
- Two real projects, before and after `--fix=all`, counting the source files each compiler takes by itself, without a CICS or SQL preprocessor ([`data/projects.json`](data/projects.json)):

| | Source files | gcobol before | after | GnuCOBOL before | after |
|---|---|---|---|---|---|
| [CobolCraft](https://github.com/meyfa/CobolCraft) | 155 | 27 | 77 | 155 | 155 |
| [AWS CardDemo](https://github.com/aws-samples/aws-mainframe-modernization-carddemo) | 13 | 1 | 10 | 10 | 10 |

The files gcobol still refuses in CobolCraft mostly run into its limits with `ANY LENGTH`. GnuCOBOL takes most dialect code by itself, so its count doesn't move, and it doesn't drop either.

The evidence has a limit: cobmigrate has never been run against a Micro Focus or IBM compiler, because we don't have one. What the rules say about them is untested.

## Work on it

```
cargo test                                             # BLESS=1 rewrites tests/rules/*.fixed
cargo build --release
tools/in-container.sh python3 tools/evidence.py        # try every rule on both compilers
python3 tools/projects.py fetch                        # the real projects, at pinned commits
tools/in-container.sh python3 tools/projects.py measure
tools/web/build-site.sh build/site                     # the site
```

`tools/in-container.sh` needs Docker: it builds an Ubuntu 26.04 image with both compilers.

A new rule goes into `src/catalog.rs`, with the code that finds it in `src/mf.rs`, `src/ibm.rs` or `src/shared.rs` and a program in `tests/rules/<rule>.cbl`. The tests fail when one of them is missing.

The parser underneath is [cobfront](https://github.com/cobolverse/cobfront). MIT licence.
