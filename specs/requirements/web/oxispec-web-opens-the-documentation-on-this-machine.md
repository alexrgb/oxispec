---
id: REQ-WEB-0005
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: `oxispec web` opens the documentation on this machine
The system SHALL serve the web app and the API, with `oxispec web`, on the loopback address only, with one token that is made when the command starts, is held in memory, is written nowhere, and stops with the command, and SHALL print the address that opens the app with that token in the part after `#`.

#### Scenario: The address {#S1}
- **WHEN** `oxispec web` is started, and the address it prints is opened
- **THEN** the API answers a request with the token of that address, answers 401 to one with no token or another token, and the token is in no file of the project, nor in the audit log

#### Scenario: Only this machine {#S2}
- **WHEN** `oxispec web` is started with an address that is not a loopback one
- **THEN** it exits with code 2 and says that it listens on this machine only and that `oxispec serve` shares with a team
