---
id: REQ-SEARCH-0007
type: requirement
status: accepted
date: 2026-12-06
---
### Requirement: Search reads the related words an agent wrote
The system SHALL keep, apart from the documents, the translations, synonyms and word forms that an agent writes for a section in each language the project lists in `document_languages` and `query_languages`, each with the hash of the text it was written for; SHALL list the sections whose words are missing or old and keep new words only for a section that exists with the text it was listed with; SHALL match a query against these words, with less weight than the text, in the analyzer of their language; and SHALL go on using old words.

#### Scenario: A query in another language finds the section {#S1}
- **WHEN** a German section has English words written for it and the English query is one of them
- **THEN** the section is found, below a section whose own text has the words, and the words are not shown as its text

#### Scenario: What is listed {#S2}
- **WHEN** the sections are listed
- **THEN** each section is named once for each configured language, as `missing`, `old` or `current`, with its headings, line, hash and text

#### Scenario: Old words {#S3}
- **WHEN** the text of a section changes after its words were written
- **THEN** the section is listed as `old` and a search still finds it by the old words

#### Scenario: Words that are refused {#S4}
- **WHEN** words are given for a language the project does not list, for a file that is not searched, for a section that does not exist, or with a hash that is not the one of the section now
- **THEN** none of the words of that call is kept, and the message says what to list again

#### Scenario: A language people search in {#S5}
- **WHEN** `query_languages` lists a language that no document is written in, and words were written in it
- **THEN** a query in it is reduced to stems with that language's stemmer and finds the words

#### Scenario: The words change {#S6}
- **WHEN** a words file is added or edited
- **THEN** only the document it is for is indexed again at the next search
