---
id: REQ-WEB-0007
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The server hosts the themes of the project
The system SHALL host, as they are, the files of the themes in the folder that `web: themes:` names, list them in `themes/index.json` each time it is asked, leave out and report a folder that is not a theme, and serve nothing outside that folder.

#### Scenario: A theme {#S1}
- **WHEN** the folder has a theme with a `theme.json` and a `theme.css`, a folder with no `theme.json`, and then a second theme is added while the server runs
- **THEN** the list has the theme with its name and mode and the path of its style sheet, names the other folder with the reason, has the second theme on the next request, and the style sheet is the file as written, with the type of CSS

#### Scenario: Nothing outside {#S2}
- **WHEN** a client asks for a theme file by a path with `..` or its encoding, for a hidden file, for a file of a type that is not a style, an image or a font, for a link that leads out of the folder, and for the list when the config names no folder
- **THEN** each gets 404
