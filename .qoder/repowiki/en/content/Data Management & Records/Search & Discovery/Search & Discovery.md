# Search & Discovery

<cite>
**Referenced Files in This Document**
- [search.rs](file://rust/crates/server/src/query/runner/search.rs)
- [query_builder.rs](file://rust/crates/front-core/src/query_builder.rs)
- [front-search.rs](file://rust/crates/front-core/src/search.rs)
- [filter-sql.rs](file://rust/crates/server/src/query/filter/sql.rs)
- [tsvector.rs](file://rust/crates/server/src/workspace_migrations/tsvector.rs)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Troubleshooting Guide
9. Conclusion

## Introduction
Nudge’s search and discovery system is built around PostgreSQL full-text search using `tsvector` columns and the `@@ to_tsquery(...)` operator. Clients request searches through a GraphQL client, while the server compiles object metadata into efficient SQL that:

- Aggregates searchable text into `tsvector` columns for each record.
- Applies advanced filters, visibility enforcement, and ordering.
- Supports cursor-based pagination across combined results from multiple objects.
- Returns ranking signals (`tsRankCD`, `tsRank`) along with label and image information.

This document explains the end-to-end pipeline, indexing strategy, filtering system, query building, pagination, visibility rules, performance behavior, and practical usage patterns.

## Project Structure
Search-related code spans both the Rust server and the front-end core client:

- Server-side runner for searches: [search.rs](file://rust/crates/server/src/query/runner/search.rs)
- Front-end GraphQL query builder: [query_builder.rs](file://rust/crates/front-core/src/query_builder.rs)
- Front-end search connection model and client helper: [front-search.rs](file://rust/crates/front-core/src/search.rs)
- Filter SQL translation for PostgreSQL operators: [filter-sql.rs](file://rust/crates/server/src/query/filter/sql.rs)
- `tsvector` column expression computation for indexable fields: [tsvector.rs](file://rust/crates/server/src/workspace_migrations/tsvector.rs)

```mermaid
graph TB
    subgraph "Client Layer"
        FE_UI["Record UI components"]
        FE_SEARCH["Front-core search client"]
        FE_BUILDER["GraphQL query builder"]
    end

    subgraph "Server Layer"
        API_HANDLER["Search entry point"]
        RUNNER["Search runner<br/>aggregation + cursor pagination"]
        FILTERS["Filter SQL generation"]
        RLS["Row-level security / visibility"]
        DB["PostgreSQL"]
        VEC["tsvector columns<br/>ranked by ts_rank(tsvector,...)"]
    end

    FE_UI --> FE_SEARCH
    FE_SEARCH --> FE_BUILDER
    FE_BUILDER --> API_HANDLER
    API_HANDLER --> RUNNER
    RUNNER --> FILTERS
    RUNNER --> RLS
    RUNNER --> DB
    DB --> VEC
```

**Diagram sources**
- [front-search.rs:1-100](file://rust/crates/front-core/src/search.rs#L1-L100)
- [query_builder.rs:1-200](file://rust/crates/front-core/src/query_builder.rs#L1-L200)
- [query_builder.rs:201-437](file://rust/crates/front-core/src/query_builder.rs#L201-L437)
- [search.rs:1-200](file://rust/crates/server/src/query/runner/search.rs#L1-L200)
- [search.rs:201-500](file://rust/crates/server/src/query/runner/search.rs#L201-L500)

**Section sources**
- [search.rs:1-200](file://rust/crates/server/src/query/runner/search.rs#L1-L200)
- [front-search.rs:1-100](file://rust/crates/front-core/src/search.rs#L1-L100)
- [query_builder.rs:1-200](file://rust/crates/front-core/src/query_builder.rs#L1-L200)
- [query_builder.rs:201-437](file://rust/crates/front-core/src/query_builder.rs#L201-L437)

## Core Components
This section describes how search data flows from input to response.

### Client search model
The front-end expects a paginated search connection shape with edges containing nodes and cursors. Each search node includes:

- Record identifier and object name.
- Label string formed from configured label fields.
- Optional image URL.
- Ranking scores returned by the server.
- Cursor used for continuation.

**Relevant implementation**
- Connection shape and deserialization: [front-search.rs:12-60](file://rust/crates/front-core/src/search.rs#L12-L60)
- Search client function: [front-search.rs:61-100](file://rust/crates/front-core/src/search.rs#L61-L100)

### Query construction on the client
The client builds a GraphQL query against an upstream server endpoint. The builder constructs variables for:

- `searchInput`
- `limit`
- optional `after`
- optional included object names
- optional excluded object names
- optional filter input

The search connection returns `recordId`, `objectNameSingular`, `objectLabelSingular`, `label`, `imageUrl`, `tsRankCD`, `tsRank`.

**Relevant implementation**
- `SearchQueryArgs`: [query_builder.rs:153-200](file://rust/crates/front-core/src/query_builder.rs#L153-L200)
- `search_query(...)`: [query_builder.rs:201-290](file://rust/crates/front-core/src/query_builder.rs#L201-L290)
- Tests demonstrating expected query shape: [query_builder.rs:340-420](file://rust/crates/front-core/src/query_builder.rs#L340-L420)

### Server-side search entry
At the server, the search runner validates limits, decodes cursors, selects eligible objects, applies read permissions, executes per-object queries concurrently, aggregates results, sorts them by relevance, truncates to requested limit, and produces a connection response.

Key behaviors visible in the implementation:

- Maximum page size is enforced.
- Object selection supports inclusion and exclusion lists, channel visibility constraints, searchability flags, and object activity status.
- Permissible objects are further filtered by read permissions.
- Results from each object are merged and then sorted by `tsRankCD`, then `tsRank`, then object priority.
- Continuation cursors encode last ranking values and the last record ID per object.

**Relevant implementation**
- Arguments and response structures: [search.rs:30-90](file://rust/crates/server/src/query/runner/search.rs#L30-L90)
- Main `search(...)` function: [search.rs:120-320](file://rust/crates/server/src/query/runner/search.rs#L120-L320)
- Cursor format encoding: [search.rs:250-320](file://rust/crates/server/src/query/runner/search.rs#L250-L320)

**Section sources**
- [front-search.rs:12-100](file://rust/crates/front-core/src/search.rs#L12-L100)
- [query_builder.rs:153-290](file://rust/crates/front-core/src/query_builder.rs#L153-L290)
- [search.rs:30-320](file://rust/crates/server/src/query/runner/search.rs#L30-L320)

## Architecture Overview
The search architecture layers responsibility clearly between the client and server.

```mermaid
sequenceDiagram
    participant UI as "UI component"
    participant FrontClient as "Front-core search client"
    participant Builder as "GraphQL query builder"
    participant API as "Upstream search resolver"
    participant Runner as "Search runner"
    participant Filters as "Filter SQL translator"
    participant Visibility as "RLS / visibility"
    participant DB as "PostgreSQL"

    UI->>FrontClient: Request search(text, options)
    FrontClient->>Builder: Build search query
    Builder-->>FrontClient: GraphQL document
    FrontClient->>API: Execute Search(connection query)
    API->>Runner: search(args)
    Runner->>Visibility: Row access filter
    Runner->>Filters: Compile filter clauses
    Runner->>DB: SELECT ... WHERE vector @@ query ORDER BY rank LIMIT
    DB-->>Runner: Rows with rank values
    Runner->>Runner: Merge + sort across objects
    Runner-->>API: Connection {edges, pageInfo}
    API-->>FrontClient: SearchConnection
    FrontClient-->>UI: Paginated search results
```

**Diagram sources**
- [front-search.rs:61-100](file://rust/crates/front-core/src/search.rs#L61-L100)
- [query_builder.rs:201-290](file://rust/crates/front-core/src/query_builder.rs#L201-L290)
- [search.rs:120-320](file://rust/crates/server/src/query/runner/search.rs#L120-L320)
- [search.rs:321-500](file://rust/crates/server/src/query/runner/search.rs#L321-L500)
- [filter-sql.rs:1-400](file://rust/crates/server/src/query/filter/sql.rs#L1-L400)

**Section sources**
- [search.rs:120-500](file://rust/crates/server/src/query/runner/search.rs#L120-L500)
- [filter-sql.rs:1-400](file://rust/crates/server/src/query/filter/sql.rs#L1-L400)

## Detailed Component Analysis

### PostgreSQL Full-Text Search with `tsvector`
Nudge computes searchable content into a `tsvector` column per record. The expression is generated from configured searchable fields and their positions, allowing controlled weighting through ordering and field combination.

Important aspects:

- Searchable base field types include text-like fields and composite fields such as emails, phones, addresses, links, rich text, full names, and UUIDs converted to strings.
- Composite subfields have explicit rules: for example, rich text uses its markdown subfield; phone records include normalized representations of calling codes and numbers.
- Generated expressions normalize unaccented text, convert empty/nulls safely to empty strings, join values, and wrap everything with `to_tsvector('simple', ...)`.
- The server uses `@@ to_tsquery('simple', public.unaccent_immutable(searchTerms))` and also an `OR` variant for alternate tokenization strategies during ranking.

```mermaid
flowchart TD
    Start["Field metadata selected"] --> CheckComposite["Is composite field?"]
    CheckComposite -->|Yes| ExtractProperties["Extract searchable subfields<br/>by type and position"]
    CheckComposite -->|No| UseField["Use target column"]
    ExtractProperties --> Normalize["Normalize text:<br/>unaccent, regex cleanup, joins"]
    UseField --> Normalize
    Normalize --> Concatenate["Concatenate with spaces"]
    Concatenate --> Vector["to_tsvector('simple', joined_text)"]
```

**Diagram sources**
- [tsvector.rs:1-200](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L200)

**Section sources**
- [tsvector.rs:1-200](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L200)

### Search Field Definitions and Indexing Strategy
- A searchable table should expose a `searchVector` column holding the generated `tsvector`.
- Fields added to the table and mapped through object metadata determine what text contributes to the vector.
- Weighting is not implemented as per-field numeric boosters; instead, the relative contribution comes from field order, subfield inclusion, and concatenation semantics when building the vector.
- Sorting by `tsRankCD` then `tsRank` provides two complementary relevance signals because they use slightly different search term constructions or token joining.

For reference:

- The constant used for the vector column name is defined in the runner.
- The select list computes `tsRankCD` and `tsRank` when returning ranked search rows.
- CJK handling falls back to `ILIKE` when necessary because full-text tokenization may underperform for certain languages.

**Section sources**
- [search.rs:321-500](file://rust/crates/server/src/query/runner/search.rs#L321-L500)
- [tsvector.rs:1-200](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L200)

### Advanced Filtering System
Nudge translates structured filter inputs into PostgreSQL WHERE clauses. Operators include equality, inequality, comparisons, null checks, presence checks, array containment, prefix/suffix matching, substring matching, case-insensitive matching, and a special search operator combining full-text and ILIKE behavior.

Key characteristics:

- Date-time equality uses inclusive start and exclusive end boundaries with a small interval to align ranges.
- UUID fields may receive explicit casts.
- Search fields can use a hybrid operator that prefers PostgreSQL full-text search via `to_tsquery` and adds an ILIKE fallback.
- Filters accept boolean combinations implicitly through how the runner composes compiled clauses.
- Filters are validated before being executed.

```mermaid
flowchart TD
    Input["Structured filter input"] --> Compile["Compile runner filter"]
    Compile --> Translate["Translate to SQL fragments"]
    Translate --> Conditions["Equality, range,<br/>null, LIKE, ILIKE, array operators"]
    Conditions --> Join["Join clauses with AND/OR"]
    Join --> Where["Final WHERE clause"]
```

**Diagram sources**
- [filter-sql.rs:1-400](file://rust/crates/server/src/query/filter/sql.rs#L1-L400)
- [search.rs:501-700](file://rust/crates/server/src/query/runner/search.rs#L501-L700)

**Section sources**
- [filter-sql.rs:1-400](file://rust/crates/server/src/query/filter/sql.rs#L1-L400)
- [search.rs:501-700](file://rust/crates/server/src/query/runner/search.rs#L501-L700)

### Visibility Enforcement in Searches
Every search applies row-access restrictions so users only see accessible records. The runner:

1. Validates that an object is readable.
2. Adds row-level security or custom visibility filters as WHERE conditions.
3. Excludes soft-deleted records where a `deletedAt` column exists.
4. Skips permission-denied object searches rather than failing the whole global search.

This ensures search results honor the user’s permissions at query time.

```mermaid
flowchart TD
    SelectObjects["Select active, searchable, included/excluded objects"] --> CheckPermissions["Check role read permission"]
    CheckPermissions --> ValidObjects["Valid object list"]
    ValidObjects --> AddCommonClauses["Add common clauses:<br/>filter + visibility + deletedAt"]
    AddCommonClauses --> SQL["Compiled SQL"]
```

**Diagram sources**
- [search.rs:90-120](file://rust/crates/server/src/query/runner/search.rs#L90-L120)
- [search.rs:501-600](file://rust/crates/server/src/query/runner/search.rs#L501-L600)

**Section sources**
- [search.rs:90-120](file://rust/crates/server/src/query/runner/search.rs#L90-L120)
- [search.rs:501-700](file://rust/crates/server/src/query/runner/search.rs#L501-L700)

### Cursor-Based Pagination for Large Result Sets
Pagination uses a stable cursor that encodes the last relevant score pair and the last record ID per object. When navigating pages:

- The server reconstructs bounds from these values.
- It reuses ranking expressions involving `tsRankCD` and `tsRank`.
- For multi-object search, it includes the last known ID per object in the condition.
- Results are ordered by ranking plus record ID with deterministic tie-breaking.

```mermaid
flowchart TD
    FirstPage["First search page"] --> Encode["Encode last ranks + last record IDs per object"]
    Encode --> Cursor["Cursor string"]
    Cursor --> NextPage["Next search call with after cursor"]
    NextPage --> Decode["Decode cursor"]
    Decode --> Bound["Build ranking + ID bound conditions"]
    Bound --> Fetch["Fetch next batch"]
    Fetch --> Response{"More results?"}
    Response -->|Yes| NewCursor["Encode new cursor"]
    Response -->|No| End["End of results"]
```

**Diagram sources**
- [search.rs:201-320](file://rust/crates/server/src/query/runner/search.rs#L201-L320)
- [search.rs:501-600](file://rust/crates/server/src/query/runner/search.rs#L501-L600)

**Section sources**
- [search.rs:201-320](file://rust/crates/server/src/query/runner/search.rs#L201-L320)
- [search.rs:501-600](file://rust/crates/server/src/query/runner/search.rs#L501-L600)

### Relevance Scoring and Sorting
The server assigns two primary relevance metrics:

- `tsRankCD`: Used as the main sort key.
- `tsRank`: Used as a secondary sort key.
- Record ID is used as a final deterministic key.

These values are computed from the same search terms but allow ranking stability and meaningful cross-object ordering. Labels are concatenated from configured fields to display concise match summaries.

**Section sources**
- [search.rs:120-320](file://rust/crates/server/src/query/runner/search.rs#L120-L320)
- [search.rs:700-800](file://rust/crates/server/src/query/runner/search.rs#L700-L800)

### Search Term Highlighting
Highlighting is not performed directly in the server-side search runner analyzed here. The response includes the constructed label value derived from selected fields and ranking values. Typical clients would:

- Match searched tokens against the label.
- Wrap matching spans with markup.
- Optionally prioritize higher-ranked labels.

The current runner normalizes rank floats and converts label values safely.

**Section sources**
- [search.rs:700-800](file://rust/crates/server/src/query/runner/search.rs#L700-L800)

### Saved Queries
The files examined do not define saved-query storage or persistence in Nudge’s search layer. In this repository, saved queries are not part of the analyzed search pipeline. If your integration requires saving queries:

- Store user-provided search arguments such as `searchInput`, `limit`, `after`, included/excluded objects, and filters.
- Persist the cursor separately if you need exact result continuation.
- Treat saved queries as stored parameters, not cached responses.

[No sources needed since this section synthesizes general integration guidance without analyzing specific files]

### Search Result Caching Strategies
Caching must be conservative because search results depend on:

- User identity and permissions.
- Locale and object label overrides.
- Included/excluded objects.
- Filter state.
- Cursor continuity.

Recommended cache keys should include:

- Encoded argument snapshot.
- Current user context when required by your service layer.
- Locale and catalog context.
- Whether ranking mode was enabled.

[No sources needed since this section provides general guidance]

## Dependency Analysis
High-level dependencies across the search stack:

```mermaid
graph LR
    FrontSearch["front-search.rs"] --> Builder["query_builder.rs"]
    Builder --> UpstreamAPI["Upstream GraphQL Search"]
    UpstreamAPI --> ServerSearch["search.rs"]
    ServerSearch --> Filters["filter-sql.rs"]
    ServerSearch --> Visibility["Row-level security"]
    ServerSearch --> Database["PostgreSQL"]
    Database --> TSVecto["tsvector column"]
```

**Diagram sources**
- [front-search.rs:1-100](file://rust/crates/front-core/src/search.rs#L1-L100)
- [query_builder.rs:201-290](file://rust/crates/front-core/src/query_builder.rs#L201-L290)
- [search.rs:120-500](file://rust/crates/server/src/query/runner/search.rs#L120-L500)
- [filter-sql.rs:1-400](file://rust/crates/server/src/query/filter/sql.rs#L1-L400)
- [tsvector.rs:1-200](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L200)

**Section sources**
- [front-search.rs:1-100](file://rust/crates/front-core/src/search.rs#L1-L100)
- [query_builder.rs:201-290](file://rust/crates/front-core/src/query_builder.rs#L201-L290)
- [search.rs:120-500](file://rust/crates/server/src/query/runner/search.rs#L120-L500)
- [filter-sql.rs:1-400](file://rust/crates/server/src/query/filter/sql.rs#L1-L400)

## Performance Considerations
Based on the analyzed implementations, optimize search performance by focusing on indexing, paging, filtering, and database cost control.

### Indexing Recommendations
- Ensure every searchable table has a properly populated `searchVector` column.
- Index frequently queried tables’ primary keys to support tie-breaking by ID.
- If PostgreSQL GIN indexes exist on `tsvector` columns, review them through your database tooling; the repository code does not generate those indexes inside the analyzed `tsvector` module.
- Avoid over-including fields in the search vector, especially large text or rich content, unless needed.

**Section sources**
- [tsvector.rs:1-200](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L200)

### Query Construction and Execution
- Use client pagination with reasonable `limit` values. The runner enforces a maximum page size, preventing excessive memory usage.
- Avoid requesting total counts unless necessary; although total-count support appears in another query builder path, keep default pagination focused on cursors.
- Use narrow included objects when searching globally across many entities.
- Apply filters early in the query chain to reduce scanned rows.

**Section sources**
- [search.rs:120-200](file://rust/crates/server/src/query/runner/search.rs#L120-L200)
- [query_builder.rs:1-200](file://rust/crates/front-core/src/query_builder.rs#L1-L200)

### Fallback and Language Handling
- For CJK-heavy queries, the runner triggers an `ILIKE` fallback path. Tune database statement timeouts carefully because fallback scanning can be more expensive.
- Prefer adding language-specific search extensions and collations if applicable to your deployment.

**Section sources**
- [search.rs:400-500](file://rust/crates/server/src/query/runner/search.rs#L400-L500)

### Ranking Stability
- Do not rely purely on floating-point rank comparison alone. Use the provided composite order of `tsRankCD`, `tsRank`, and record ID for deterministic results.
- Keep search input stable across pagination calls; changing the query text breaks cursor semantics.

**Section sources**
- [search.rs:120-320](file://rust/crates/server/src/query/runner/search.rs#L120-L320)

## Troubleshooting Guide

### Searching Returns No Results
Check:

- Whether the record’s `searchVector` column is populated.
- Whether the object is marked as searchable and active.
- Whether included/excluded object lists accidentally exclude the target object.
- Whether the filter excludes all candidates.
- Whether row-level security denies visibility for the user.

**Section sources**
- [search.rs:90-120](file://rust/crates/server/src/query/runner/search.rs#L90-L120)
- [search.rs:501-600](file://rust/crates/server/src/query/runner/search.rs#L501-L600)

### Paginated Pages Are Missing Records
Ensure:

- `after` contains the previous page’s `endCursor`.
- The search input is unchanged between pages.
- Objects, locale, and application catalogs remain consistent.
- Cursors contain valid `lastRanks` and `lastRecordIdsPerObject`.

Invalid or inconsistent cursors return invalid-cursor errors.

**Section sources**
- [search.rs:201-320](file://rust/crates/server/src/query/runner/search.rs#L201-L320)

### Searches Are Slow
Investigate:

- Expensive `ILIKE` fallback paths, especially with many words.
- Very large text fields contributing to the vector.
- Filters causing broad scans.
- Lack of indexes on heavily accessed tables.
- Very large `included_object_name_singulars` sets triggering many concurrent per-object queries.

**Section sources**
- [search.rs:400-500](file://rust/crates/server/src/query/runner/search.rs#L400-L500)
- [search.rs:120-200](file://rust/crates/server/src/query/runner/search.rs#L120-L200)

### Relevance Rankings Look Unexpected
Review:

- Which fields contribute to the vector and their order.
- Differences between `tsRankCD` and `tsRank`.
- Whether the query combines tokens with AND or OR logic.
- Whether unaccent normalization changed expected matches.

**Section sources**
- [search.rs:120-320](file://rust/crates/server/src/query/runner/search.rs#L120-L320)
- [tsvector.rs:1-200](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L200)

## Conclusion
Nudge’s search system centers on PostgreSQL `tsvector` full-text search, structured filter compilation, strict visibility enforcement, and cursor-based pagination across multiple record objects. Clients build GraphQL search queries and consume connection-shaped results, while the server compiles filters, applies row access controls, computes rankings, and handles fallback behaviors for challenging character sets.

Best practices are to:

- Maintain clean and selective `searchVector` expressions.
- Use cursors for reliable pagination.
- Narrow filters and included objects wherever possible.
- Respect user visibility and object permissions.
- Tune database configuration and indexing for your workload.

[No sources needed since this section summarizes without analyzing specific files]