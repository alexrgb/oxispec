---
id: REQ-WEB-0015
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The app shows the structure of the project
The system SHALL show at `#/structure` the structure of the project that the API gives: how many documents of each type and status it has, how much of its requirements is implemented and of its scenarios verified, and each area with its counts as a meter, its requirements implemented and its scenarios verified, and the files of code and of tests that stand behind it, and SHALL say in words when the token may not see the structure, is refused, or the server cannot be reached.

#### Scenario: The structure {#S1}
- **WHEN** the structure has counts and two areas, one of them with a requirement nothing implements
- **THEN** the page has the counts by type and by status, the totals of implemented requirements and verified scenarios as meters, a row for each area with its counts, a meter that is not full for the area with the gap, and the paths of its code and its tests

#### Scenario: Counts only, or nothing {#S2}
- **WHEN** the structure has no areas because the project has no `tests` module, or the token may not see the structure (404), or is refused (401), or the server fails
- **THEN** the first shows the counts and says that nothing is known about the code, and each of the others says which it is in words, with no counts
