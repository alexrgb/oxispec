# @oxispec/design

The design system of the [OxiSpec](https://github.com/alexrgb/oxispec) web app, as a package.
It has the same version as `oxispec`.

- `@oxispec/design/base.css`: the tokens and the two shipped themes (`light`, `dark`), and a few
  rules for the page. Import it once.
- `@oxispec/design/tokens.json`: every token, with its default value and what it is for. A theme
  starts from this list (`oxispec web theme init NAME` writes it as a `theme.css`).
- `@oxispec/design`: the React components (`Button`, `Tag`, `Tree`, `Tabs`, ...). They are
  shipped as source (TypeScript and CSS), so your bundler builds them with the rest of your app.
  They need React 19. Use them to write a front end of your own for `app_dir`.
- `oxispec-design preview [THEME_DIR]`: opens the stories of every component in a theme, and
  shows an edit of `theme.css` at once. `THEME_DIR` has `theme.json` and `theme.css`.

A theme folder made with `oxispec web theme init NAME --package` has a `package.json` that
depends on this package and a `preview` script, so `npm install` and `npm run preview` is all it
takes.

Licensed under either of MIT or Apache-2.0, at your option.
