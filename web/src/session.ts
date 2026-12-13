import type { Store } from "./design/themes";

export const TOKEN_KEY = "oxispec.token";

/** Where the page is, as far as the token goes: `location` has these. */
export interface Place {
  hash: string;
  pathname: string;
  search: string;
}

// spec: REQ-WEB-0009
/**
 * The token of this visit. `oxispec web` prints an address with the token after `#`, a part a
 * browser does not send to a server. It is kept for this tab and taken out of the address, so it
 * is not in the history, a bookmark or a copied link. With none in the address, the one kept.
 */
export function takeToken(place: Place, store: Store, replace: (url: string) => void): string | null {
  const given = /^#token=([\w-]+)$/.exec(place.hash)?.[1];
  if (given) {
    store.setItem(TOKEN_KEY, given);
    replace(place.pathname + place.search);
    return given;
  }
  return store.getItem(TOKEN_KEY);
}
