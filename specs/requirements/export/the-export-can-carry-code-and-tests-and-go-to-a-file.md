---
id: REQ-EXPORT-0003
type: requirement
status: accepted
date: 2026-12-12
---
### Requirement: The export can carry code and tests and go to a file
The system SHALL add to each exported node, with `--with-trace`, the code that implements it and the tests that verify it, and SHALL write the document to the file named by `--out`, and to standard output when there is none.

#### Scenario: With the trace {#S1}
- **WHEN** `export --with-trace` is run in a project with a test and a piece of code that carry annotations for a requirement
- **THEN** that requirement has `code` and `tests` lists with the path and line of each, and without `--with-trace` no node has them

#### Scenario: A file {#S2}
- **WHEN** `export --out FILE` is run, and then `export` with no file
- **THEN** the first writes the document to the file, creating its folder, and prints nothing but the path, and the second prints the same document on standard output
