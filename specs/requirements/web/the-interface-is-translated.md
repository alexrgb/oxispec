---
id: REQ-WEB-0017
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The interface is translated
The system SHALL keep the texts of the web app in one file for each language, with English complete and the others free to lack a text, which is then shown in English, open the app in the language of the browser when there is a translation and the project lists that language for its documents or its queries and in English otherwise, keep the language the reader chooses, set the language of the page, and show the documents as they are written.

#### Scenario: The language that opens {#S1}
- **WHEN** the browser asks for German, French and English in that order, and the project lists `fr` and `en`, and then lists only `de`, and then the reader has chosen Polish, and then chose a language that is not there
- **THEN** the app opens in French, in German, in Polish, and in the language of the browser as before, and the language of the page is the one shown

#### Scenario: The texts {#S2}
- **WHEN** the files of the languages are read
- **THEN** every text the app asks for is in English, no other file has a text that English has not, a text that is missing in a language is shown in English, and each text keeps the places for values that its English text has

#### Scenario: The reader changes the language {#S3}
- **WHEN** the reader picks a language in the list of languages
- **THEN** the labels, the messages and the headings of the app are in that language and the documents are as written, and the choice is kept in the browser
