---
id: REQ-SEARCH-0006
type: requirement
status: accepted
date: 2026-12-06
---
### Requirement: Search reads documents in their languages
The system SHALL read from `search:` in the config the languages the documents are written in (`document_languages`, default `en`) and which files are in which (`paths`, a glob for each language, the first match deciding, and `language:` in the frontmatter before them); SHALL match the words of a language that has a stemmer by their stems, the words of another language whole, and the text of a language written without spaces by overlapping pairs of characters; and SHALL make the index again when these settings change.

#### Scenario: Stems of the language of the file {#S1}
- **WHEN** a German document says `Rückerstattungen` and the config lists `de`
- **THEN** a search for `Rückerstattung` finds it, and the same word in an English document is not matched by its German stem

#### Scenario: Text without spaces {#S2}
- **WHEN** a Japanese document says `返金は五営業日以内に行います` and the config lists `ja`
- **THEN** a search for `営業日` finds it with the match shown in the snippet

#### Scenario: Which file is in which language {#S3}
- **WHEN** a file has `language:` in its frontmatter, another matches a glob of `paths`, and a third does neither
- **THEN** the first is read in the language it names, the second in the language of the glob, and the third in the first language listed

#### Scenario: A language that is not listed {#S4}
- **WHEN** a file names a language that `document_languages` does not list
- **THEN** its words are matched as written and its text without spaces by pairs, and a `paths` entry for a language that is not listed is refused when the config is read

#### Scenario: The settings change {#S5}
- **WHEN** `document_languages` or `paths` is edited
- **THEN** the next search makes the index again, so the words are matched as the new settings say
