# Check codes

Written by `oxispec docs reference` from the program itself. Do not edit it by hand.

A code is never reused. `E` is an error (`oxispec check` exits with 1), `W` a warning and `I` a note. What each check looks at is described in [the file format](../format.md#check-codes).

| Code | Severity | Meaning |
|---|---|---|
| E001 | error | Two nodes have the same ID |
| E002 | error | A link points to a node that does not exist |
| E003 | error | Frontmatter has `id` or `type`, but not both |
| E004 | error | `supersedes` links form a cycle |
| E005 | error | An ID is not valid |
| E006 | error | A requirement has no scenario |
| E007 | error | A requirement has no SHALL or MUST |
| E008 | error | A requirement node has no `### Requirement:` block |
| E009 | error | A link points to a scenario that does not exist |
| E010 | error | A scenario anchor is used twice in one file |
| E011 | error | A scenario anchor is not letters and digits |
| E012 | error | A change set has no status, or one that is not in the lifecycle |
| E013 | error | A change set is approved or merged but has no `approved_by` |
| E014 | error | A code annotation refers to a node that does not exist |
| E015 | error | A code annotation refers to a scenario that does not exist |
| E016 | error | A link between a spec and code is suspect: either one changed since it was confirmed |
| E017 | error | A claim cannot be read |
| E018 | error | A vocabulary block cannot be read |
| E019 | error | Claims conflict: in some context, no value satisfies them all |
| E020 | error | A state machine cannot be read |
| E021 | error | A state machine names a state it does not declare |
| E022 | error | A state machine has two transitions on one event that can both apply |
| E023 | error | A state machine breaks a property, with the path that does it |
| E024 | error | A state machine links to a node that does not exist |
| E025 | error | An architecture block cannot be read |
| E026 | error | An architecture element, environment or rule refers to something that is not right |
| E027 | error | An architecture rule is broken, with the path that breaks it |
| E028 | error | A section that the node's format profile requires is missing |
| E029 | error | A front matter field that the node's format profile requires is missing |
| E030 | error | A status is missing or not one that the node's format profile allows |
| E031 | error | The config names a format profile that does not exist or is not valid |
| E032 | error | A debt item has a status, severity or date that is not valid |
| E033 | error | A requirement is not worded the way its style asks (EARS or user story) |
| E034 | error | A scenario does not have the steps its style asks (Gherkin) |
| E035 | error | A node lacks a link the project's compliance rules ask for |
| E036 | error | A node lacks the sign-off the project's compliance rules ask for |
| E037 | error | The compliance settings in the config are not valid |
| W001 | warning | Unknown node type |
| W002 | warning | Frontmatter is not valid YAML, so the file was skipped. The finding is at the line of the error and says when a value needs quotes (a title with `: ` in it) |
| W003 | warning | A file could not be read |
| W004 | warning | Unknown link kind |
| W005 | warning | A SHOULD claim cannot hold in a context where other claims apply |
| W006 | warning | A claim never applies, because its scope can never hold |
| W007 | warning | A state cannot be reached from the initial state |
| W008 | warning | A state has no way out and is not final |
| W009 | warning | A container has no owner or no technology |
| W010 | warning | A container runs in no deployment environment |
| W011 | warning | A decision is marked superseded, but no decision in force supersedes it |
| E038 | error | A risk has a status, likelihood, impact or date that is not valid |
| E039 | error | A risk is accepted but no person is named in `approved_by` |
| E040 | error | A test plan has a status or date that is not valid |
| E041 | error | An entity block cannot be read, has no name, or shares its name with another entity |
| E042 | error | An alias is not a valid ID, is the ID of another node, or is an alias of two nodes |
| E043 | error | A run of test cases has no `run_by` |
| E044 | error | A run of test cases has a status that is not running or done |
| E045 | error | A run of test cases names an ID that is not a test case |
| E046 | error | A run of test cases gives a result that is not passed, failed or blocked |
| W012 | warning | A decision is superseded by another, but its status still says it is in force |
| W013 | warning | A debt item that is still to be paid has no owner |
| W014 | warning | A debt item is past its due date |
| W015 | warning | A debt item has not been reviewed for longer than the project allows |
| W016 | warning | A debt item does not say what it arises from |
| W017 | warning | A risk that is still live has no owner |
| W018 | warning | A live risk is past its review date |
| W019 | warning | A risk is being mitigated but no `mitigated-by` link says by what |
| W020 | warning | A test plan covers nothing |
| W021 | warning | A requirement is accepted but no approved test plan covers it |
| W022 | warning | A live risk at a high level is covered by no approved test plan |
| W023 | warning | An operation states no 401 or 403 response, though other operations do |
| W024 | warning | A node is `about` something that is not an entity |
| W025 | warning | An attribute of an entity has no field in the code that represents it |
| W026 | warning | A node is about an entity that changed since the node was confirmed |
| W027 | warning | A task of a change set names a node or scenario that does not exist |
| W028 | warning | A change set is merged but some of its tasks are still open |
| W029 | warning | The requirements of one domain are in more than one folder |
| W030 | warning | A row of a table that `sources:` reads has no ID, so it is not a node |
| W031 | warning | Frontmatter has an `id` but no `type`, so the file is not a node |
| W032 | warning | A node of a type declared under `types:` has no status or one the type does not list |
| W033 | warning | A node of a type declared under `types:` has no field that the type lists |
| W034 | warning | A test case verifies nothing |
| W035 | warning | A test case is marked `automated`, but no test in code names it |
| W036 | warning | A test case is marked `manual`, but a test in code names it |
| W037 | warning | A test case has an `automation` that is not manual, automated or planned |
| W038 | warning | A run of test cases that was done has rows that changed in a later commit |
| I001 | info | A link to another project is not checked |
| I002 | info | A claim says nothing that another claim does not already say |
