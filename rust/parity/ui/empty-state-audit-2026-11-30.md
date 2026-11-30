# Empty-state audit (2026-11-30)

Method: extract every upstream empty-state component usage in
`packages/twenty-front/src` (`RecordIndexEmptyStateDisplay` x7, `SettingsEmptyPlaceholder` x27,
log-console and page-layout widgets) and the record-grid copy from
`modules/object-record/record-index/components/RecordIndexEmptyState.tsx`.

## Record grid empty states (the surface the objects plane shows)

```
=== record grid empty state copy
t`No records found`
t`You are not allowed to create records for this object`
t`No Data Available for Remote Table`
t`If this is unexpected, please verify your settings.`
t`Go to Settings`
t`No Deleted ${objectLabelSingular} found`
t`No deleted records matching the filter criteria were found.`
t`Remove Deleted filter`
t`Something went wrong`
t`We could not load your ${labelPlural}. Please try again later.`
=== icon used
```

Nudge currently renders `No records found` for the plain empty grid, which matches the first
upstream state. The remaining states are the detail gap:

- the permission-denied state: "You are not allowed to create records for this object";
- the remote-table state: "No Data Available for Remote Table" + "If this is unexpected, please
  verify your settings." + the `Go to Settings` action link;
- the deleted view state: "No Deleted <objectLabelSingular> found" + "No deleted records matching
  the filter criteria were found." + the `Remove Deleted filter` action;
- the load-failure state: "Something went wrong" + "We could not load your <labelPlural>. Please
  try again later."

## Settings placeholders

27 `SettingsEmptyPlaceholder` usages across admin-panel, application-monitoring, applications,
billing, event-logs, log-console, unsubscribers and the AI settings tables. Nudge settings leaves
for those domains are not ported yet; when a domain lands, its placeholder copy must come from
this list.

Next step: port the four record-grid states above with their icons and actions, capture the
reference grid in each state (empty, filter-denied, deleted view, load failure) and diff against
Nudge, then file the divergences in rust/UI_PARITY.md with file:line.
