---
id: REQ-FORMAT-0010
type: requirement
status: accepted
date: 2026-11-30
links:
  decided-by:
    - ADR-0006
---
### Requirement: Files can be left out, and an id without a type is a warning
The system SHALL not read a markdown file that matches a glob of `ignore:` in the config, and SHALL report a file that has an `id` and no `type` as the warning W031 that says to add a `type` or list the file under `ignore:`.

#### Scenario: A template that is listed {#S1}
- **WHEN** `ignore: ['docs/_templates/**']` is in the config and a file there has front matter that is not a node
- **THEN** the file is not read and no finding is reported for it

#### Scenario: An id without a type {#S2}
- **WHEN** a file has an `id` and no `type`
- **THEN** it is not a node and W031 is reported, which says to add `type:` or to use `ignore:`

#### Scenario: The type of the other IDs of the family {#S3}
- **WHEN** a file has `id: US-A-0003` and no `type`, and the other nodes whose ID starts with `US-` are all `user-story`
- **THEN** W031 names that type; when there are no such nodes, or their types differ, it names none

#### Scenario: An ignored file at an earlier revision {#S4}
- **WHEN** a file that `ignore:` lists is committed and `diff` or `ci` compares the unchanged project with that commit
- **THEN** no node is reported as removed and no finding as fixed, since the revision is read with the `ignore:` the project has now

#### Scenario: A folder that is listed {#S5}
- **WHEN** `ignore:` lists a folder, as `docs/templates` or `templates/`
- **THEN** no markdown file under it is read, as a line of `.gitignore` would leave it out

#### Scenario: A glob that cannot be read {#S6}
- **WHEN** an entry of `ignore:` is not a glob, as `docs/[x`
- **THEN** the command stops and names the entry, and the other entries are not dropped silently
