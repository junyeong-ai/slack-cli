# cache/

- **Bump `schema::SCHEMA_VERSION` with any change to a table, generated column, tokenizer or JSON path.** Every table is then rebuilt. Without the bump, existing caches keep the old schema and return wrong data without an error.
- **A searchable field goes in the `*_fts` columns and in its insert, delete and update triggers.** The delete and update triggers pass the old indexed values to the FTS5 `delete` command, or searches keep matching text the rows no longer hold.
- **A user's query reaches `MATCH` only through `process_fts_query`**, because FTS5 reads raw input as query syntax. Skip the search when it returns an empty string, which FTS5 refuses.
