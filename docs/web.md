# The web app

The web app is the front of oxispec in a browser. It is React and TypeScript, built with Vite, and made of a design system of tokens ([ADR-0009](../specs/adr/0009-a-web-app-served-by-oxispec.md), [ADR-0010](../specs/adr/0010-the-web-app-has-a-design-system-and-themes.md)). Today it has the design system, the components, the gallery, the server that hosts them, a menu of the documents, the page of a document, search, the structure of the project, translations of its texts and a print view.

Using oxispec does not need Node. Node is only the tool that builds the app: the built files are committed in `crates/oxispec-cli/assets/web`, and the binary will carry them.

## Opening it

```bash
oxispec web
```

starts a server for you, on this machine only, and prints an address such as `http://127.0.0.1:52144/#token=oxs_...`. Open it. The token is made when the command starts, is kept in memory only, and stops working when the command stops. It is after `#`, the part of an address that a browser does not send to a server. The app keeps it for the tab and takes it out of the address, so it is not in the history or in a link you copy.

- `--listen ADDRESS` chooses the address. Only a loopback one is accepted; the default, `127.0.0.1:0`, lets the system pick a port. To share the documentation with a team, use [`oxispec serve`](mcp.md#serving-many-clients-over-http), which hosts the same app and API and asks for the tokens of `oxispec token add`.
- It needs the module `mcp`, as the API is answered by the same tools. The requests are written to the audit log (`.oxispec/server/audit.jsonl`) as they are for `serve`.

## Printing and PDF

- **The print view** is at `#/print`. It lays the documents chosen out as one document to print: a **cover** (the name of the project, which is the name of its folder, the date and the short ID of the commit it is at, when it is in a repository), a **table of contents** with a link to each document, and then each document on a page of its own, with its title, type, status and path, its text and the links it has to documents and from them. A link to a document that is in the print is a link inside the document; any other is text. The documents are in the order of the menu.
- **What is printed** is chosen with `#/print?type=adr` (one type), `#/print?area=billing` (a functionality: a folder of requirements), `#/print?node=REQ-AUTH-0001` (one document), or with nothing for the whole project. The view has a list to change the choice. It reads the same API as the pages, so what a token may not read is not in it.
- **Save as PDF.** A button on the page of a document opens the print view of that document and the print dialog of the browser; the view has the same button. In the dialog, choose "Save as PDF" as the printer. The file is the browser's.
- **On paper** the header, the menu, the search and the controls are hidden, and each document starts a new page. The margin and the size of the text are tokens, `--print-margin` and `--print-font-size`, in the basic layer of `tokens.css`; a theme sets its own values in its `theme.css`, like any other token. The view is drawn in a light theme whatever theme is chosen; a light theme that is chosen stays.
- **When it is ready.** While the documents are read, the view says how many are in; when all are, it is marked `data-state="ready"` (`[data-app="print"][data-state="ready"]`), which is what a program that prints the page waits for.
- **`theme=NAME`** in the address (`#/print?theme=dark`) draws the view in exactly that theme, whatever its mode; without it the view is light. `oxispec export --format pdf --theme NAME` uses it.
- **A PDF from a command** is made by printing this view in a headless browser: see [export.md](export.md#pdf).
- Not in the print yet: the code and the tests of a requirement.

## Languages

- **The interface is translated**, one file of texts for each language in `web/src/i18n/locales/`. English (`en.json`) is complete; the others are `de`, `es`, `fr`, `ja`, `pl`, `ru` and `zh`, the languages the search stress test writes in. A text a language lacks is shown in English, so a translation can be added a few texts at a time.
- **The language that opens** is the first language of the browser that has a translation and that the project lists for its documents or its queries (`search.document_languages` and `search.query_languages` in `.oxispec/config.yaml`; the API gives them as `languages` in the tree). With none, English. A French reader of a project that lists only `en` and `de` sees English, and can still pick French from the list in the header.
- **The reader can change it** with the list of languages in the header. The choice is kept in the browser (`localStorage`, key `oxispec.language`) and the language of the page (`<html lang>`) follows it.
- **The documents are shown as written.** Nothing translates them, nor the names of types and statuses, the titles, the paths or the names of themes.
- **The gallery** (`#/gallery`) is a page for those who build the app and stays in English.
- **To add a language:** copy `en.json` to `web/src/i18n/locales/<code>.json`, translate the texts (keep the `{name}` places), add the language to `locales` and `languageNames` in `web/src/i18n/index.ts`. A test fails when a file has a text English has not, or changes the places for values, and when a text in English is not asked for by any code.

## The structure of the project

- **`#/structure`** (linked at the top of the menu) shows the structure the API gives: how many documents there are of each type and each status, two meters for the whole project (requirements implemented, scenarios verified) and, below, each **area**: a folder that holds requirements, with the same two meters for its own requirements, and the paths of the files of code that implement them and the files of tests that verify them. Areas with a gap come first, the least covered at the top; a full area has a plain border and one with a gap has a marked one. The numbers are those of `oxispec coverage`.
- **Without a `tests` module** nothing is known about the code, so the page shows the counts and says so. A token that may not see the structure (a token limited to some types) is told that in words, as is one the server refuses, or a server that cannot be reached.
- **The home page** gives an overview of the same: how many documents, requirements and scenarios, and the percent implemented and verified, with a link to the structure.
- The areas come from `/api/v1/structure` (field `areas`, see [mcp.md](mcp.md)); the app does no counting of its own beyond adding the areas up.

## Searching

- **A box on every page** (in the header) searches the documents with the search of the API, the one `oxispec search` uses, so the languages of the project, related words and vectors work the same. Submitting it goes to `#/search?q=WORDS`, so a search has an address you can keep or send, and the back button brings back the words.
- **The hits** are listed with the type and the status as tags, the title as a link to the page of the document, the section where the words were found, and the path with the line. The words that matched are marked in the snippet. A hit for only some of the words says so. A hit that is not a node (a plain document in the docs folder) has no link, and neither has one whose node the menu does not have.
- **Filters** by type and by status are links under the title. Each keeps the words and the other filter, and the one that is on turns itself off when clicked.
- **Nothing to show** is said in words: no words in the box, nothing found, a token the server refuses, a server that cannot be reached.
- **The marked words are elements and the rest is text.** The API puts the matched words between `**`; the app shows those as marked elements and everything else as text, so a snippet that holds HTML shows it as text. (The search no longer lets bold in a document pass as a match: `**` in a snippet marks a matched word and nothing else.)
- **The menu** scrolls to the open document when the menu is longer than its place, so a document far down the list is in view.

## Reading the documents

- **The menu** is beside every page. It is the tree the API lists for your token, grouped by type (requirements first, then decisions, change sets, test cases, plans, risks, debt, the rest by name), each group with how many documents it holds and each document a link. The group of the open document is open and its document marked; the others open when you click them. With no token, a token the server refuses, no documents, or while the list is coming, the menu says so in words.
- **A document has a page** at `#/node/ID`: its title, type and status as tags, its path, and three parts. *Text* is the file without its front matter, as formatted text (headings, lists, tables, code). *Links* are the documents it links to and those that link to it, each a link when the menu has that document. *Code and tests* are the code that implements it and the tests that verify it, with the path, the line and the function, and for a requirement each scenario with its own tests; it is there when the token may see the trace.
- **Where you are:** the path (Home, the type, the ID) and, below, the previous and the next document of its type, in the order of the menu. A document that is not there, or that the token may not read, is said not to be here, with the menu still beside it. A link to a document the token may not read is shown as text.
- **The text is not trusted.** It is shown as elements and never as a string of HTML: raw HTML in a document is shown as text, a link whose address would run script has no address, a link to another site opens with no way back to this page, and the content security policy of the server lets nothing load from elsewhere.

## What the server hosts

| Path | What | Token |
| --- | --- | --- |
| `/` and under it | The built app that the binary carries (`GET` and `HEAD` only). | no |
| `/themes/index.json`, `/themes/NAME/...` | The themes of the project, as the files are. | no |
| `/api/v1/...` | The read-only [API](mcp.md#a-json-api-for-readers). | yes |
| `/mcp` | The MCP endpoint of `serve`. | yes |

The files of the app and of the themes are not the project, so they are served to anyone who can reach the server; what the project says is behind the API. Every file is sent with a content security policy that allows this origin only, `nosniff` and no referrer. The hashed files of the app are cached for good, and the page and the themes are not, so a change shows on the next page opened.

## Themes of a project

```yaml
web:
  themes: design/themes
  browser: /usr/bin/chromium   # for `export --format pdf`; optional
```

```text
design/themes/
  ocean/
    theme.json   {"name": "Ocean", "mode": "dark"}
    theme.css    :root[data-theme="ocean"] { --surface: ...; }
```

Each folder with a `theme.json` (`mode` is `light` or `dark`; `name` is optional) and a `theme.css` is a theme. The folder name is its id: letters, digits, `-` and `_`. The server hosts the files as they are, lists the themes in `themes/index.json` each time it is asked, and the app adds them to the menu, after the shipped ones. Nothing is built, and a theme added while the server runs is there the next time the page is opened. A theme with the name of a shipped one (`light`, `dark`) replaces it. A folder that is not a theme is left out of the list and named, with the reason, under `problems`.

A theme may keep files beside its style sheet (a logo, a font): images, fonts and styles are served; other types, hidden files and links that lead out of the folder are not.

### Making and checking a theme

```bash
oxispec web theme init ocean --mode dark   # a folder with theme.json and theme.css
oxispec web theme check                    # every theme of the project, or one by name
```

`web theme init NAME` makes `NAME` in the folder `web: themes:` names (`design/themes` when the config does not say; it then prints the lines to add to the config). `theme.css` lists **every token** of the design system, each with the line that says what it is for. The semantic tokens, which are what a theme sets, are set to the values of the shipped theme of the same mode, or of `--from light|dark`, so the theme looks right at once and is changed a value at a time. The basic tokens (the palette, the scales, the print margin) are commented out with their defaults: uncomment one to change it. It refuses a bad name, a folder that exists and a `--from` that is not shipped, and writes nothing then.

`web theme check [NAME]` reads a theme, or all of them, and reports:

- as **errors**: a `theme.json` that is missing or not valid (the `mode` has to be `light` or `dark`); a `theme.css` with no rule for `:root[data-theme="NAME"]`, so the theme never applies; a token it sets or reads with `var(...)` that the design system does not have (a typo); and a pair of colours that is read against each other with too little contrast: 4.5 to 1 for text and for links, and for the status and type colours on the page, 3 to 1 for the ring of the focus;
- as **warnings**: a semantic token it leaves out (it then has the default of the design system, which is the light theme), and a colour it uses that is not written as `#rgb` or `#rrggbb`, so its contrast could not be computed.

The exit code is 1 when there is an error and 0 otherwise, and `--json` prints the same as JSON. The list of tokens and the shipped themes are read from `design/tokens.json`, which the build of the app writes into the binary, so the check and the app are made from one list.

### The package `@oxispec/design`

The design system is also an npm package, with the same version as oxispec. It is for two things: looking at a theme as it is edited, and writing a front end of your own (`app_dir`) from the same components.

```bash
oxispec web theme init ocean --mode dark --package
cd design/themes/ocean && npm install && npm run preview
```

`--package` adds to the theme folder a `package.json` (it depends on `@oxispec/design` of the version of your oxispec, and has the script `preview`) and a `.gitignore` for `node_modules`. `npm run preview` is `oxispec-design preview .`: it opens the stories of every component, in every state, drawn in this theme, and a save of `theme.css` shows at once. Nothing of this is needed to make a theme: without Node, edit the file and look at `/gallery` in the running app.

The package holds:

- `@oxispec/design/base.css`: the tokens, the two shipped themes and a few rules for the page. Import it once.
- `@oxispec/design/tokens.json`: the list of tokens, as `web theme init` reads it.
- `@oxispec/design`: the React components (`Button`, `Tag`, `Tree`, `Tabs`, `Select`, `TextField`, `Markdown`, ...), as source with their styles, so your bundler builds them with the rest of your app. They need React 19, and every colour, size and space in them is a token, so a theme changes them.

It is built from the sources of the app by `npm run build:design` in `web/` (the folder `web/dist-design`, which is not committed). The tests of the repository build it and check that every file it imports is in it. The release publishes it: the job `publish-design` (`.github/workflows/publish-design.yml`) builds it from the tag and runs `npm publish` with the same version as oxispec, and skips a version that is already on npm, so a failed release can be run again. It uses the secret `NPM_TOKEN`, or trusted publishing once that is set up for the package on npm. The first version of the package has to exist on npm before trusted publishing can be set up for it, so the owner publishes that one by hand.

## Another front end

```yaml
web:
  app_dir: design/app
```

The server hosts the files of that folder in place of the app in the binary, against the same API and the same themes. The folder has to be inside the project and have an `index.html`; the server refuses to start otherwise. A team that wants a design that tokens and hooks cannot reach writes its own front end, in any tool, and the server only hosts its files.

## Layout

```text
web/
  src/
    design/tokens.css       every token, in two layers, each with what it is for
    design/tokens.ts        reads tokens.css for the gallery and the tests
    design/themes.ts        the shipped themes, and which one to show
    themes/light|dark/      theme.css (sets the tokens) and theme.json (name, mode)
    components/             Button, Tag, TextField, Tabs, Breadcrumb, Tree, Markdown, Pager, Hit, Meter, Select:
                            a .tsx, a .css and a .stories.tsx each
    Gallery.tsx             every story and every token, at #/gallery
    App.tsx                 the shell: the theme switch and the pages there are
    session.ts              takes the token from the address
    api.ts                  a GET to the API, with the token, and the shapes of its answers
    i18n/                   the texts of each language (locales/), the choice of language, useT()
    route.ts                the address of a page: #/node/ID, #/search?q=..., #/gallery
    searchData.ts           the marked words of a snippet, the filters, where to scroll the menu
    SearchBox.tsx           the box of the search on every page
    pages/SearchPage.tsx    the hits of a search
    design/parse.ts         reads tokens.css; vite.config.ts writes design/tokens.json for the CLI
    pages/PrintView.tsx     the print view; printData.ts chooses and reads the documents
    pages/StructurePage.tsx the structure of the project; pages/Home.tsx the overview
    structureData.ts        percents, totals and the order of the areas
    menuData.ts             the menu as a tree, the neighbours of a document, the text for reading
    Menu.tsx, Layout.tsx    the menu and the page beside it
    pages/NodePage.tsx      the page of a document
    design/projectThemes.ts reads themes/index.json and links the style sheets
  scripts/check-styles.ts   the check on styles
crates/oxispec-cli/assets/web/   the built app, committed; build.rs lists it for the binary
crates/oxispec-cli/src/webhost.rs  what the server hosts: the app, the themes, app_dir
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
