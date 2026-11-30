---
name: oxispec-adopt-docs
description: "Make the documents a team already wrote (stories, test cases, ADRs, rules, questions) into OxiSpec nodes with explicit links, deciding with the person what each kind is and what each column means, and reporting what the documents get wrong. Use when a project has documents with IDs of its own and no nodes."
metadata:
  generated-by: oxispec
  content-hash: "b6c887c230b64b5d"
---

# Adopt a project's own documents

Make the documents a team already wrote (specs, user stories, test cases, ADRs, business rules, open questions) into OxiSpec nodes with explicit links, so `check`, `trace` and `coverage` work on them. You read and decide. OxiSpec does not guess: it only checks what you wrote down. The person answers the questions below and approves what is written.

Use this when a project has documents with IDs of its own (`US-CAT-001`, `TC-CAT-001`, `BR-080`, `ADR-0027`) and no front matter, or front matter with an `id` and no `type`. For specs of OpenSpec, Spec Kit or Kiro use `oxispec-import-specs`. For tables that are clean and need no judgment, the `sources:` config can read rows and headings directly (see `docs/trace.md`), but it takes links from one column only and cannot tell an ID from a word that looks like one.

## Steps

1. **Read the tool before the documents.** Run `oxispec formats list`, and read the node types, link kinds and codes in `docs/format.md` and `docs/trace.md` of the oxispec docs. Known types include `user-story`, `use-case`, `business-rule`, `open-question`, `threat`, `epic`, `statement` (a numbered sentence with no scenario), `adr`, `test-case`, `term`. Ask the person: which folder holds the documents; may you add `type:` and `links:` to the front matter of existing files; may you create small node files for items that share a file; which documents must stay plain.
2. **Start the project.** `oxispec init --preset standard` if there is no `.oxispec/config.yaml`. Run `oxispec check --json` and keep it as the baseline. A file with an `id` and no `type` is W031.
3. **List the ID families, mechanically.** Find every ID-shaped token and group by shape. For each family find where it is **defined** (a heading, the ID column of a table, front matter) and where it is only **referenced**. Mirrors (a traceability table, a coverage matrix, a register of decisions) are never a definition. Ask the person which file is authoritative for each family, and which files are mirrors.
4. **Choose a representation per kind of document.**
   - A file that is exactly one thing and has an `id` (an ADR, an epic spec) gets `type:` and `links:` in its front matter, in place.
   - Many items in one file (stories as headings, test cases as rows) become one small node file each, in a folder of its own such as `docs/_nodes/<kind>/<ID>.md`, with the type, the links, a few plain fields, a pointer to the source and the item's own sentence when it has no title.
   - Prose with no IDs (vision, runbooks, notes) stays a plain document.
   - Use the types oxispec knows. If none fits, say so to the person and propose a gap, not a forced fit.
   - A file that has an `id` and is not a node (a template, a draft) goes under `ignore:` in the config.
   Ask the person what the words in their documents mean as links: does `related` mean `relates-to`, `Traces` mean `satisfies`, `Covers` mean `verifies`, a story's "Use cases" line `refines`? Write the answers down as rules.
5. **Configure.** `ids:` only for shapes the project owns that are not an ID of oxispec's usual form, as narrow as possible (`T[0-9]{2}`, not `T.*`): a plain pattern makes any string of that shape a known reference, so a typo in it is no longer a dangling link. When every item of the shape is a node you write, use `{ pattern: 'T[0-9]{2}', node: true }`: the shape is a valid ID and a link to one with no node is still `E002`. `ignore:` for templates and drafts.
6. **Write the rules before the code.** Each rule names a structured field (a column, a front matter key, a heading) and a link kind. Free text is never read for links: a cell such as `E2-E4`, `pre-rework` or `all MVP stories` is not an ID. Keep the rules in a file the person can read.
7. **Dry run, in memory.** Build the nodes and links, and print what would be written. A link is written only when its target is defined by a document. List everything else for the owners: IDs that are used but never defined, an ID defined twice, a row with no ID, a token that is not an ID.
8. **Show the person** the counts per kind, a sample of each kind of node, the rules and the list of questions for the owners. Write only after their yes.
9. **Write.** Edits of existing files are insertions only. A second run on an untouched copy must give the same files; if you use a script, keep it in the project and say where.
10. **Verify.** Run `oxispec check --strict` and `oxispec status`. Compare the number of nodes of each family with an independent count (a `grep` of the originals). Run `oxispec coverage` and `oxispec trace ID` on a covered and an uncovered node of each type and compare with a count of your own. Make a negative control: break a `verifies` target in a copy and see E002. If you used `ids:`, also point a link at an ID of that shape that does not exist: with `node: true` it must give `E002`, with a plain pattern it does not, and then say so.
11. **Report.** The counts, what stays outside `check`, the questions for the owners with the file and line of each, the rules you applied, and what you did not verify.

## Rules

- Do not invent content: a title, a status, a sentence of a story, a link. Where a document says nothing, leave the field out.
- Never write a link to a target no document defines. Put it on the owner list instead.
- Where two documents define the same ID differently, write no node for either and ask the owner which is right.
- Do not read links out of prose, and do not guess which of two readings a table cell has. Ask.
- Do not edit a document to make `check` pass, and do not hide a file under `ignore:` when it should be a node. Report the finding.
- A status or an approval is the owners' to give. Copy a status only when it is in the document's own words.
- Touch nothing outside the folder of the documents. Do not commit or push unless asked. Do not put the name of a private project in a file you commit or in a report that leaves the machine.
- Stubs that copy a sentence from a source drift when the source changes. Tell the person to regenerate them in CI and fail on a difference (`git diff --exit-code`), and do not edit them by hand.
