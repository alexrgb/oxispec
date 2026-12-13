---
id: REQ-EXPORT-0005
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The browser is found or named
The system SHALL take the browser for a PDF from `--browser PATH`, else from `browser:` under `web:` in the config, else the first Chrome, Chromium or Edge in the usual places of the system, and when there is none SHALL exit with code 2 and a message that names both ways to give one, without writing a file. It SHALL NOT turn off the sandbox of the browser. When the browser does not answer, or the view does not become ready within two minutes, it SHALL stop the browser, write no file and say which.

#### Scenario: No browser {#S1}
- **WHEN** the command runs where no browser is found
- **THEN** it exits with code 2, the message names `--browser` and `web: browser:`, and no file is written

#### Scenario: The browser that is named {#S2}
- **WHEN** a program is named by `--browser`, and another by `web: browser:`, and the program does not speak to the command
- **THEN** the one of `--browser` is the one that runs, the command fails with the words that the browser did not answer, and no file is written

#### Scenario: The config names one {#S3}
- **WHEN** only `web: browser:` names a program
- **THEN** that program is the one that runs
