# Post-Work Findings

> Living record of anomalies found during post-work review, one per line as `- Title: … Summary: … Status: Needs Review|Confirmed|Dismissed`. This is not a to-do list.

- Title: Stored undo history is not schema-checked on load. Summary: The native reader checks section objects against the catalog and checks that the history applies to the loaded document, but not the history operations themselves, so a hand-edited file could bring an object that breaks its schema, or has an unregistered kind, into a document through undo, and a later save could then write a file that fails to reopen. Status: Needs Review
