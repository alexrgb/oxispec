---
id: REQ-SEARCH-0005
type: requirement
status: accepted
date: 2026-12-06
---
### Requirement: Search reads every document by section
The system SHALL index every markdown document below the documents folder that `ignore:` does not leave out, whether it is a node or not, one entry for each heading section; SHALL return one result for each file, its best section, with the file, the headings that lead to the section and the line it starts at, and the ID and type of the node when the file is one; and SHALL return a document that is not a node only when no type or status is asked for.

#### Scenario: Sections {#S1}
- **WHEN** a document has headings, a fenced block with a `#` line, and a section longer than a few thousand characters
- **THEN** it is cut at the headings but not inside the fence, and the long section is cut at blank lines

#### Scenario: A document that is not a node {#S2}
- **WHEN** a markdown file with no frontmatter below the documents folder holds the words asked for, and another outside the folder does too
- **THEN** only the first is found, with no ID and no type, its file, headings and line, and asking for a type finds no such document

#### Scenario: The section of a node {#S3}
- **WHEN** two sections of one node hold the words
- **THEN** there is one result, with the better section, the headings that lead to it and its line counted from the top of the file

#### Scenario: Documents that change {#S4}
- **WHEN** a document is left out by `ignore:`, edited, or deleted
- **THEN** the first is never found, and an edit or a deletion is followed by the next search
