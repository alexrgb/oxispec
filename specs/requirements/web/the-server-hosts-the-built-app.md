---
id: REQ-WEB-0006
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The server hosts the built app
The system SHALL host the files of the built web app that the binary carries, at `/` and under it, from `oxispec web` and from `oxispec serve`, with no token, to `GET` and `HEAD` only, with the type of each file, headers that forbid it to load or to be loaded from anywhere else, and long caching only for files whose names carry their hash.

#### Scenario: The files {#S1}
- **WHEN** a client asks for `/`, for the script and the style sheet that the page names, for a path no file has, and the same from a server started with `oxispec serve`
- **THEN** the first three are answered with the file and its type, the page not cached and the hashed files cached for good, the path with no file gets 404, and `oxispec serve` hosts the same

#### Scenario: Headers and methods {#S2}
- **WHEN** a client sends `HEAD`, a `POST`, a `DELETE`, and a request addressed to a name that is not a loopback one
- **THEN** `HEAD` gets the headers and no body, the others get 405 with `Allow: GET, HEAD` or 403, and every file has a content security policy that allows only this origin, `nosniff` and no referrer
