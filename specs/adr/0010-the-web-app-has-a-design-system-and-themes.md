---
id: ADR-0010
type: adr
status: proposed
date: 2026-12-12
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

Components are small and each has one job: buttons, fields, tags, a tree, tabs, a dialog, a breadcrumb, a list of hits with the matched words marked, a view of markdown. Each has a stable hook for styling beyond tokens (`data-ui="button"`, with `data-variant` and `data-state` where they apply), so a theme can reach a part without relying on how the app is built. A page of the app that shows every component in every state (a gallery) is a way to look at a theme, and a test that nothing is unstyled.

### Themes

A theme is a CSS file that sets tokens and may add rules for the hooks, and a few lines saying its name and whether it is light or dark.

- **Ships with the app:** a light theme and a dark one. The app follows the system setting until the reader chooses, and keeps the choice in the browser.
- **Belongs to a project:** files in a folder of the project, named in the config (`web: themes:`). The server serves them as they are; the app lists them in the menu. Nothing is built, and a change shows on the next page opened.
- **One more level:** `oxispec web` and `oxispec serve` can host another built front end in place of the one in the binary (`web: app_dir:`), against the same API. A team that wants a design the hooks cannot reach writes one, in any tool, and the server only hosts its files.

### What is public

The names of tokens, the hooks, the shape of a theme and the API are public, and follow the rules in `docs/versioning.md`: a token or a hook is not removed or renamed in a patch, and a change to them is in the changelog.

### Not decided here

A way for a project to add its own React components to the app (plugins). The themes and the replaceable app cover what has been asked; this waits for a request that they do not.

## Steps

ADR-0009 lists five. This changes how the second is made, and leaves the others as they are.

2. The app, in this order, each its own pull request:
   1. The tooling (Vite, TypeScript, the check on styles), the tokens, the two themes and the first components, with the gallery.
   2. The server side: `oxispec web`, hosting of the built files and of project themes, `app_dir`.
   3. The menu and the page of a node, built from the components.

## Consequences

- A change of look is a file of values. A team can do it without Node, without a release, and without reading the app.
- The tokens and the hooks are one more surface to keep stable, and to document.
- Writing the components on tokens alone is slower than reaching for a kit, and the first components take more work. In return, no later page can drift from the look.
- The app needs a check on styles in CI, and a gallery to keep up to date.
- A theme can break the app, for example by hiding a button. A theme is the project's own file, as is its config; the app does not defend against it.
- A project that replaces the app takes on following the API when it changes, within the compatibility the version promises.
