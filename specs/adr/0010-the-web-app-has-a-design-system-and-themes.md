---
id: ADR-0010
type: adr
status: accepted
date: 2026-12-12
approved_by: alexrgb
approved_on: 2026-12-12
links:
  amends: [ADR-0009]
---
# ADR-0010: The web app has a design system and themes

## Context

ADR-0009 decides that a React app, built once and carried by the `oxispec` binary, reads the specifications through a JSON API (step 1, done). It says what the reader gets. It does not say how the app looks, or who may change how it looks.

Two things are asked of it:

- **Its look must be easy to change.** A team puts its own colours, type and logo on it. A project may want a quite different design, such as a denser one for a long list, or a plain one for print. Doing that must not mean forking the app or installing Node.
- **The work is split cleanly.** The Rust server hosts files and gives the dynamic part: the API, the access rules, the search. The React app is the front only: how things are shown and how a reader moves about. Nothing the reader may or may not see is decided in the browser.

## Options

1. **A fixed design.** Simplest. Any change is a change to the app and a new release.
2. **A UI kit** (Material, Chakra and the like). A look for free, but its own theming, its own size, and a dependency on how it changes. A project's design has to be fitted to the kit.
3. **A design system of our own, made of tokens.** Every colour, size, space and type of the app is a named value (a CSS custom property). The components use only those values. A theme is a file that sets them.

## Decision

Option 3. The app is built on a small design system, and a theme is data, not code.

### Two sides, one contract

- **The server** hosts the built files, the JSON API (`/api/v1/`) and the themes. It renders no pages and has no rule about the interface.
- **The app** asks the API for everything it shows. It holds no copy of the access rules, no search of its own, and no knowledge of how a project is laid out. A reader's state (the theme, the language, the open menu) lives in the browser.
- **The API is the contract.** An app that speaks it works against any oxispec of a compatible version. The version is in the path.

### Tokens

One file of tokens names every value the look is made of: colours (surface, text, border, accent, and the colours of statuses and of node types), type (families, sizes, weights, line heights), space, radius, borders, shadows and motion. Components use these names and no value of their own; a check on the styles fails the build on a colour, a size or a shadow that is written in a component. Tokens are in layers: a few basic values (a palette, a scale) and, above them, names for what they are used for (`--surface`, `--text-muted`, `--status-accepted`). A theme usually needs only the second layer.

### Components

Components are small and each has one job: buttons, fields, tags, a tree, tabs, a dialog, a breadcrumb, a list of hits with the matched words marked, a view of markdown. Each has a stable hook for styling beyond tokens (`data-ui="button"`, with `data-variant` and `data-state` where they apply), so a theme can reach a part without relying on how the app is built. Every component has a story, a small file that shows it in each of its states. The stories are shown in two places: in the app itself, on a page that needs no tooling (`/gallery`), so that whoever writes a theme can look at it against every component; and by a preview tool for those who work on the components (Ladle, which reads the same story format as Storybook, so the choice can be changed later).

### Themes

A theme is a CSS file that sets tokens and may add rules for the hooks, and a few lines saying its name and whether it is light or dark. The same tokens drive the print view of a page, so a theme can set how a printed page looks too.

- **Ships with the app:** a light theme and a dark one. The app follows the system setting until the reader chooses, and keeps the choice in the browser.
- **Belongs to a project:** files in a folder of the project, named in the config (`web: themes:`). The server serves them as they are; the app lists them in the menu. Nothing is built, and a change shows on the next page opened.
- **One more level:** `oxispec web` and `oxispec serve` can host another built front end in place of the one in the binary (`web: app_dir:`), against the same API. A team that wants a design the hooks cannot reach writes one, in any tool, and the server only hosts its files.

### The design system as a package

A project can take the design system and make a theme of its own with a preview of it.

- **The package.** The tokens, the styles of the components, the stories and the preview setup are published as one npm package, with the same version as oxispec. It holds the file of every token with its default value and what it is for, so a theme starts from the full list and not from a guess. The React components are in it too, for a team that writes its own front end for `app_dir`.
- **A new theme.** `oxispec web theme init NAME` makes a folder in the project: `theme.css` with every token listed, `theme.json` with the name and the mode, and, if asked for, a `package.json` that depends on the design system and has a script that opens the preview with this theme. Without Node, the theme is edited as a file and looked at on `/gallery` in the running app. With Node, the preview shows every component in every state against the theme as it is edited.
- **A theme is checked.** `oxispec web theme check` reports a token that does not exist, a token the app needs and the theme leaves out when it is not based on a shipped theme, and a pair of colours whose contrast is too low to read.
- **The app picks it up.** The theme goes in the folder the config names, and appears in the menu of the app. Nothing is copied into the binary.

### What is public

The names of tokens, the hooks, the shape of a theme and the API are public, and follow the rules in `docs/versioning.md`: a token or a hook is not removed or renamed in a patch, and a change to them is in the changelog.

### Not decided here

A way for a project to add its own React components to the app (plugins). The themes and the replaceable app cover what has been asked; this waits for a request that they do not.

## Steps

ADR-0009 lists five. This changes how the second is made, and leaves the others as they are.

2. The app, in this order, each its own pull request:
   1. The tooling (Vite, TypeScript, the check on styles), the tokens, the two themes, the first components with their stories, and `/gallery`.
   2. The server side: `oxispec web`, hosting of the built files and of project themes, `app_dir`.
   3. The menu and the page of a node, built from the components.
   4. The package of the design system, `web theme init` and `web theme check`. Built in two pull requests: first the commands, which read the list of tokens that the build of the app writes (`design/tokens.json`); then the package, which publishes the files, the components and a preview (built: `npm run build:design`, the command `oxispec-design preview`, and `web theme init --package`; the owner publishes it).

## Consequences

- A change of look is a file of values. A team can do it without Node, without a release, and without reading the app.
- The tokens and the hooks are one more surface to keep stable, and to document.
- Writing the components on tokens alone is slower than reaching for a kit, and the first components take more work. In return, no later page can drift from the look.
- The app needs a check on styles in CI, and a gallery to keep up to date.
- A theme can break the app, for example by hiding a button. A theme is the project's own file, as is its config; the app does not defend against it.
- A project that replaces the app takes on following the API when it changes, within the compatibility the version promises.
- The package is one more thing to publish, with its own advisories to watch. It needs an npm scope, and publishing is the owner's to set up.
- A theme made with the package depends on the names of tokens, so renaming one is a breaking change for every project that has a theme.
