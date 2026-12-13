---
id: REQ-WEB-0010
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The app has a menu of the documents
The system SHALL show on every page of the web app a menu of the documents that the API lists for its token, grouped by type, each document a link to its page, with the group of the open document expanded and that document marked and brought into view when the menu is longer than its place, and SHALL say in its place when there is no token, when the server refuses it, when the project has no documents, and while the list is on its way.

#### Scenario: The menu {#S1}
- **WHEN** the tree of the API has documents of several types and one of them is open
- **THEN** the menu has a group for each type with how many documents it holds, the documents of a group in the order of their IDs, each a link to `#/node/ID`, the group of the open document expanded with that document marked, and the other groups collapsed

#### Scenario: No menu to show {#S2}
- **WHEN** the app has no token, the server answers 401, the project has no documents, or the list has not come yet
- **THEN** the menu says which of these it is, in words, and has no documents in it

#### Scenario: The open document is in view {#S3}
- **WHEN** a document far down a long menu is opened
- **THEN** the menu is scrolled so that the document is in the middle of it, and a document near the top leaves the menu where it is
