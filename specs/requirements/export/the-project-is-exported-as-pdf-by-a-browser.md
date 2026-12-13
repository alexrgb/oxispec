---
id: REQ-EXPORT-0004
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The project is exported as PDF by a browser
The system SHALL, for `export --format pdf --out FILE`, serve the web app on the loopback address with a token that lives as long as the command, open its print view of what was chosen in a headless browser, wait until the view says it is ready, write the page as PDF to FILE, and stop the server and the browser. What is chosen is every node, the node of one ID, the nodes of `--type`, or the requirements of `--functionality`, and `--theme NAME` names the theme the pages are drawn in. The command SHALL refuse, before it starts a browser and with nothing written, a PDF without `--out`, with more than one ID, with `--with-trace`, a choice that selects nothing, and a theme that is neither shipped nor of the project.

#### Scenario: A PDF of the project {#S1}
- **WHEN** the command runs on a project of three nodes with a browser on the machine
- **THEN** FILE is a PDF with a page for the cover, one for the contents and one for each node, nothing is left listening, and the browser is not left running

#### Scenario: A choice it refuses {#S2}
- **WHEN** the command is given no `--out`, then two IDs, then `--with-trace`, then an ID that is not there, then `--theme` with a name no theme has
- **THEN** each fails with a message that says what to change, and no file is written
