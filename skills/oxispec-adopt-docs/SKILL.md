---
name: oxispec-adopt-docs
description: "Make the documents a team already wrote (stories, test cases, ADRs, rules, questions) into OxiSpec nodes with explicit links, deciding with the person what each kind is and what each column means, and reporting what the documents get wrong. Use when a project has documents with IDs of its own and no nodes."
metadata:
  generated-by: oxispec
  content-hash: "48c32a6f508dfcbb"
---

# Adopt a project's own documents

Make the documents a team already wrote (specs, user stories, test cases, ADRs, business rules, open questions) into OxiSpec nodes with explicit links, so `check`, `trace` and `coverage` work on them. You read and decide. OxiSpec does not guess: it only checks what you wrote down. The person answers the questions below and approves what is written.

Use this when a project has documents with IDs of its own (`US-CAT-001`, `TC-CAT-001`, `BR-080`, `ADR-0027`) and no front matter, or front matter with an `id` and no `type`. For specs of OpenSpec, Spec Kit or Kiro use `oxispec-import-specs`. For tables that are clean and need no judgment, the `sources:` config can read rows and headings directly (see `trace.md`), but it takes links from one column only and cannot tell an ID from a word that looks like one.

## Before you start

- Work on the documents' own folder and the files below. Make copies with `cp -R` for every experiment (a negative control, a try of `ignore:`).
- The edits you make in place are uncommitted changes. Never run `git checkout`, `git stash`, `git clean` or `git reset` in the work tree, and do not commit or push unless asked.
- Copy text whole. Never truncate a title, a status or a sentence.

## Steps

1. **Read the tool before the documents.** Read the node types, the link kinds and the check codes in `format.md`, and the sections on IDs, sources and coverage in `trace.md`, from the oxispec documentation (the repository's `docs/` folder). Ask the person: which folder holds the documents; may you add `type:` and `links:` to the front matter of existing files; may you create small node files for items that share a file; how a list written as `US-LRN-001, 003` (the prefix left out) is read; whether a coverage matrix or a story's "use cases" line may give links the other document does not state.
2. **Start the project.** If there is no `.oxispec/config.yaml`, run `oxispec init --preset standard --agents none --docs-dir <the folder of the documents>`. It writes `.oxispec/` and makes no folders inside a documents folder that already has files. Then `oxispec formats list` shows the profile each type can use. Run `oxispec check --json` and keep it as the baseline. A file with an `id` and no `type` is W031.
3. **List the ID families, mechanically.** Count a token as a **definition** only in the first cell of a table row, in a heading or in front matter; every other place is a **reference**. Words such as `SHA-256` or `If-Match` look like IDs and are not: look at the shapes before you trust them. For each family find where it is defined, whether it is a valid ID (letters and digits in segments joined by hyphens, at least two segments; `T06` is not, see step 5), and whether an ID is defined twice. Mirrors (a traceability table, a coverage matrix, a register of decisions) are never a definition. Ask the person which file is authoritative for each family and which files are mirrors.
4. **Choose a representation per kind of document.**
   - A file that is exactly one thing and has an `id` (an ADR, an epic spec) gets `type:` and `links:` in its front matter, in place.
   - Many items in one file (stories as headings, test cases as rows) become one small node file each, in a folder of its own such as `docs/_nodes/<kind>/<ID>.md`. A stub has the front matter (`id`, `type`, a `title` when the item has one, a `source` pointing at the document, a few plain fields from other cells, `links:`), a `# ID: title` line, a section under the heading of the type's profile with the item's own sentence (`## Rule`, `## Question`), and a `Source:` link to the line of the document.
   - A table of items with no ID of their own (a glossary) stays plain. Never build an ID from a title.
   - Prose with no IDs (vision, runbooks, notes) stays a plain document.
   - Use the types oxispec knows (`oxispec formats list`, and `format.md`). If none fits, do not force a fit: ask the person whether to declare a type of the project's own under `types:` in the config (`profiles.md`), with the statuses the documents use, and report it.
   - A file with an `id` that is not a node (a template, a draft) goes under `ignore:` in the config. So does a note that no type fits, and then it is reported as a gap. That is the only use of `ignore:` for a document with content. After any `ignore:`, compare the node counts in `oxispec status` with step 3.
   Ask the person what the words in their documents mean as links: does `related` mean `relates-to`, `Traces` mean `satisfies`, `Covers` mean `verifies`, a story's "Use cases" line `refines`, `Mitigations` `mitigated-by`? What do entries of another kind in such a cell (questions, epics, test cases) mean? Write the answers down as rules.
5. **Configure.** `ids:` is a map from a name to a pattern. Use it only for shapes the project owns that are not an ID of oxispec's usual form, as narrow as possible (`T[0-9]{2}`, not `T.*`). A plain pattern makes any string of that shape a known reference, so a typo in it is no longer a dangling link. When every item of the shape is a node you write, give the entry the longer form, `T: { pattern: 'T[0-9]{2}', node: true }`: the shape is a valid ID and a link to one with no node is still `E002`. `external:` names the keys of a tracker (`KAN-[0-9]+`, with an optional `url:`); a link to one is not checked and you write none unless the person asks. `ignore:` lists templates and drafts as globs.
6. **Write the rules before the code**, in a file the person can read (`RULES.md`). One line per rule: the field (a column, a front matter key, a heading), the link kind, and where it applies, for example "test-case tables, column Covers, IDs written in full: `verifies`". Free text is never read for links: a cell such as `E2-E4`, `pre-rework` or `all MVP stories` is not an ID. A cell that lists IDs is read for the IDs written in full. A number or suffix that stands for an omitted prefix (`003`, `/161`, `001a/b`) is a reading: ask the person, and if you cannot, do not link it and put it on the list.
7. **Dry run, in memory.** Build the nodes and links and print what would be written; the script needs a mode that writes nothing. A link is written only when its target is defined by a document. List everything else for the owners: IDs that are used but never defined, an ID defined twice, a row with no ID, a token that is not an ID. Two definitions of one ID are the same when their words are the same after the markup and the table layout are removed; say what you compared. Same: one node, and the second place goes on the list. Different: no node for either, and ask the owner which is right.
8. **Show the person.** Start with the list of what you withheld, since that is what the owners decide; then the counts per kind, a sample of each kind of node, and the rules. Write only after their yes.
9. **Write.** Edits of existing files are insertions only. Keep the script and the rules in the project, outside the documents folder if the person prefers, and say where. A second run on an untouched copy must give the same files. Tell the person to regenerate the stubs in CI and fail on a difference (`git diff --exit-code docs/_nodes`), and not to edit a stub by hand, because it copies a sentence of its source and drifts when the source changes.
10. **Verify.** Run `oxispec check --strict` and `oxispec status`. Compare the number of nodes of each family with an independent count: count unique IDs, not rows (a table may repeat an ID). Run `oxispec coverage` and `oxispec trace ID` on a covered and an uncovered node of each type that `coverage` counts (`requirement`, `user-story`, `use-case`, `business-rule`, `statement`) and compare with a count of your own. Make a negative control in a copy: break a `verifies` target and see `E002`. If you used `ids:`, point a link at an ID of that shape that does not exist: with `node: true` it must give `E002`, with a plain pattern it does not, and then say so.
11. **Report**, in this order: the result (counts of nodes and links per kind, `check --strict`, coverage); what you withheld, with the file and line of each (a script can print this list); the answers you assumed where you could not ask; what you did not verify. Do not put the name of a private project in a file you commit or in a report that leaves the machine.

## Rules

- Do not invent content: a title, a status, a sentence of a story, an ID, a link. Where a document says nothing, leave the field out.
- Copy a status in the document's own words and do not change its case. `coverage --status` ignores case, and when nothing has the status asked for it warns with the statuses in use; tell the person which statuses the documents use.
- Never write a link to a target no document defines. Put it on the owner list instead.
- Where two documents define the same ID differently, write no node for either and ask the owner which is right. The tool does not catch writing only one of them; only this rule does.
- Do not read links out of prose, and do not guess which of two readings a table cell has. Ask.
- Do not edit a document to make `check` pass, and do not hide a file under `ignore:` when it should be a node. Report the finding.
- A status or an approval is the owners' to give.
- Touch nothing outside the project, and inside it nothing except the documents, the config, `.oxispec/` and the folder of your scripts and rules.
