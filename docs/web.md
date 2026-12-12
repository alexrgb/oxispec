# The web app

The web app is the front of oxispec in a browser. It is React and TypeScript, built with Vite, and made of a design system of tokens ([ADR-0009](../specs/adr/0009-a-web-app-served-by-oxispec.md), [ADR-0010](../specs/adr/0010-the-web-app-has-a-design-system-and-themes.md)). Today it has the design system, the components and the gallery. The server that hosts it, the menu and the pages of nodes come in the next steps of those decisions.

Using oxispec does not need Node. Node is only the tool that builds the app: the built files are committed in `crates/oxispec-cli/assets/web`, and the binary will carry them.

## Layout

```text
web/
  src/
    design/tokens.css       every token, in two layers, each with what it is for
    design/tokens.ts        reads tokens.css for the gallery and the tests
    design/themes.ts        the shipped themes, and which one to show
    themes/light|dark/      theme.css (sets the tokens) and theme.json (name, mode)
    components/             Button, Tag, TextField, Tabs, Breadcrumb, Tree:
                            a .tsx, a .css and a .stories.tsx each
    Gallery.tsx             every story and every token, at #/gallery
    App.tsx                 the shell: the theme switch and the pages there are
  scripts/check-styles.ts   the check on styles
crates/oxispec-cli/assets/web/   the built app, committed
```

## Tokens

`tokens.css` names every colour, size, space, radius, border, shadow, type and motion value. There are two layers:

- the **basic layer**: a palette and scales (`--palette-gray-900`, `--space-3`, `--font-size-2`);
- the **semantic layer**: names for what a value is used for (`--surface`, `--text-muted`, `--accent`, `--status-accepted`).

A component uses tokens and no value of its own. `npm run check:styles` fails, with the file, the line and the value, on a colour, a length, a font, a weight, a time or a shadow written in the style of a component. The file of tokens and the files of themes are where values live, and are not checked.

## Themes

A theme is a folder with two files:

- `theme.css` sets tokens under `:root[data-theme="NAME"]`. A theme sets every token of the semantic layer;
- `theme.json` has the `name` and the `mode` (`light` or `dark`).

The light and the dark theme ship with the app. The app shows the one of the system setting until the reader chooses, and keeps the choice in the browser (`localStorage`, key `oxispec.theme`). Themes of a project and a command to make one come in later steps.

## Components and the gallery

Each component has a hook, `data-ui="button"`, and where they apply `data-variant` and `data-state`, so a theme can reach a part without relying on how the app is built. Each has a story, a small file that shows it in each state.

- **`#/gallery`** in the app shows every story and a table of every token with its value, a swatch and what it is for. It needs nothing but the app, so whoever writes a theme can look at it against every component.
- **`npm run stories`** opens the same stories in [Ladle](https://ladle.dev), for those who work on the components. The stories use the Storybook story format, so the tool can change.

## Working on it

```bash
cd web
npm ci
npm run dev       # the app, with reload
npm run check     # types, the check on styles, tests
npm run build     # writes crates/oxispec-cli/assets/web
```

A build gives the same files, byte for byte, from the same sources and lock file. CI builds again and fails when the committed files differ, so commit the result of `npm run build` with the change to the sources.
