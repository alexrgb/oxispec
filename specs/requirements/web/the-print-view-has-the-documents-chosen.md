---
id: REQ-WEB-0018
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The print view has the documents chosen
The system SHALL show at `#/print` the documents chosen, as one document to print: all of the project, or those of one type with `type=`, of one functionality (a folder of requirements) with `area=`, or one document with `node=`, in the order of the menu, with a cover that has the name of the project, the date and the revision when there is one, a table of contents that links to each document, and then each document with its title, type, status, path, text, and the links it has to documents and from them, where a link to a document that is in the print is a link inside the document and any other is text. It SHALL say when the documents are being read, when nothing matches, and when the token is refused or the server cannot be reached, and SHALL mark the view as ready when every document is in it.

#### Scenario: The choice {#S1}
- **WHEN** the print view is asked for the whole project, for a type, for a functionality and for one document, and for a document that is not there
- **THEN** it has all documents, those of the type, the requirements of the folder and that one document, each in the order of the menu, and the last has nothing and says so

#### Scenario: The document {#S2}
- **WHEN** the print view of two documents that link to each other and to a third is ready
- **THEN** it has a cover with the name, the date and the revision, a table of contents with a link to each document, each document on its own with its text without the front matter, a link from one to the other as a link inside the document, the link to the third as text, and it is marked ready

#### Scenario: Not ready {#S3}
- **WHEN** the documents are being read, the token is refused, or the server cannot be reached
- **THEN** the page says which in words, with no cover, and is not marked ready
