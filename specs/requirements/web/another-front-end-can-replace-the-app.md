---
id: REQ-WEB-0008
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: Another front end can replace the app
The system SHALL host, in place of the app in the binary, the built front end in the folder that `web: app_dir:` names, against the same API and themes, and SHALL refuse to start when that folder has no `index.html` or is not a folder inside the project.

#### Scenario: Another app {#S1}
- **WHEN** `app_dir` names a folder with an `index.html` and a script, and the server is started
- **THEN** `/` and the script are the files of that folder, the app of the binary is not served, and the API and the themes answer as before

#### Scenario: A folder that will not do {#S2}
- **WHEN** `app_dir` names a folder with no `index.html`, or a path that leaves the project, and a client asks the other front end for a path with `..` or for a link that leads out of its folder
- **THEN** the server does not start and says what is wrong with the config, and the requests get 404
