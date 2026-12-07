---
id: REQ-SEARCH-0008
type: requirement
status: accepted
date: 2026-12-06
---
### Requirement: Search finds sections by meaning with vectors from the operator's command
The system SHALL make vectors of the sections only when `oxispec index --vectors` is run, with a command named in the user's own settings and never in the project; SHALL say before it sends anything how many sections it will send; SHALL, in a project that has vectors made by the command now set, make the vector of the query and merge the files nearest to it with the results by words by reciprocal rank fusion, marking those found only by their vector; SHALL make again only the vectors of sections whose text changed or whose model name differs; and SHALL fall back to the results by words, with a warning, when the command fails.

#### Scenario: Vectors are made on request {#S1}
- **WHEN** a project has an embedding command in the user's settings and a search is run before `index --vectors`
- **THEN** nothing is sent to the command except the query when vectors exist, no vectors are written, and `index --vectors --dry-run` only says how many sections would be sent

#### Scenario: A section found by meaning {#S2}
- **WHEN** vectors exist and a query shares no word with a section whose vector is near the query's
- **THEN** that section is returned after the sections that have the words, marked as found by meaning, and `--type` and `--status` still apply to it

#### Scenario: What is made again {#S3}
- **WHEN** a section changes, a section is deleted, or the model name changes
- **THEN** only the changed section is sent again, the vector of the deleted one is dropped, and a new model name makes every vector again

#### Scenario: The command is the user's {#S4}
- **WHEN** the project's own config has an `embedding` key, or the user's settings name a command with no program
- **THEN** the first is not read as a command, and the second is refused with the file named

#### Scenario: A command that fails {#S5}
- **WHEN** the command cannot run, ends with an error, or answers with too few or malformed lines
- **THEN** `index --vectors` stops and says why, keeps the vectors already made, and a search warns and returns the results by words
