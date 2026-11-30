# Hotkey audit (2026-11-30)

Method: extract every `useHotkeys` / `useHotkeysOnFocusedElement` registration in upstream
`packages/twenty-front/src` with its `keys:` array, callback and file:line. 79 registrations
found. Nudge implements keyboard handling natively in Leptos (`record_index.rs`,
`command_menu.rs`, `side_panel.rs`, `auth.rs`, the input components), so the audit maps each
upstream registration to a Nudge implementation or lists it as an open task.

## Known implemented in Nudge

- `Escape` closes the side panel, dialogs, popovers, menus and the command menu (top layer only).
- `Enter` activates the focused row and submits dialogs and the auth form.
- `Tab` / `Shift+Tab` are trapped inside the routed side panel and restored on close.
- The command menu answers its open hotkeys and arrow navigation with active-descendant focus.
- Menus implement roving focus with arrow, `Home`, `End` and typeahead; tabs implement manual
  activation with the same arrow set.

## Upstream registrations to verify against Nudge

```
upstream hotkey registrations: 79
- `'ctrl+Enter,meta+Enter'` -> handleSendHotkey @ modules/page-layout/widgets/email-thread/components/EmailThreadComposer.tsx:194
- `Key.Escape` -> handleEscape @ modules/ui/input/components/SettingsTextInput.tsx:100
- `Key.Enter` -> handleEnter @ modules/ui/input/components/SettingsTextInput.tsx:110
- `Key.Enter` -> () @ modules/ui/input/hooks/useRegisterInputEvents.ts:38
- `Key.Escape` -> () @ modules/ui/input/hooks/useRegisterInputEvents.ts:50
- `Key.Tab` -> () @ modules/ui/input/hooks/useRegisterInputEvents.ts:59
- ``${Key.Shift}+${Key.Tab}`` -> () @ modules/ui/input/hooks/useRegisterInputEvents.ts:68
- `Key.Escape` -> () @ modules/ui/layout/dropdown/components/internal/DropdownInternalContainer.tsx:112
- `Key.Enter` -> onEnter @ modules/ui/layout/dialog/components/DialogEnterHotkeyEffect.tsx:14
- `Key.Enter` -> () @ modules/ui/field/input/components/DoubleTextInput.tsx:94
- `Key.Escape` -> () @ modules/ui/field/input/components/DoubleTextInput.tsx:106
- `'tab'` -> () @ modules/ui/field/input/components/DoubleTextInput.tsx:118
- `'shift+tab'` -> () @ modules/ui/field/input/components/DoubleTextInput.tsx:140
- `Key.ArrowLeft` -> () @ modules/ui/field/display/components/FilePreviewDialogNavigationHotkeysEffect.tsx:16
- `Key.ArrowRight` -> () @ modules/ui/field/display/components/FilePreviewDialogNavigationHotkeysEffect.tsx:23
- `Key.Enter` -> handleEnter @ modules/ui/feedback/dialog-manager/components/Dialog.tsx:100
- `Key.Escape` -> handleEscape @ modules/ui/feedback/dialog-manager/components/Dialog.tsx:107
- `Key.Escape` -> handleEscape @ modules/settings/components/SettingsCounter.tsx:105
- `Key.ArrowLeft` -> showPrevious @ modules/settings/applications/components/SettingsApplicationScreenshotLightbox.tsx:89
- `Key.ArrowRight` -> showNext @ modules/settings/applications/components/SettingsApplicationScreenshotLightbox.tsx:96
- ``${Key.Meta}+${Key.Enter}`, `${Key.Control}+${Key.Enter}`` -> handleTest @ modules/object-core/agents/components/CoreAgentTestForm.tsx:57
- `Key.Enter` -> () @ modules/object-record/record-title-cell/components/RecordTitleDoubleTextInput.tsx:91
- `Key.Escape` -> () @ modules/object-record/record-title-cell/components/RecordTitleDoubleTextInput.tsx:103
- `'tab'` -> () @ modules/object-record/record-title-cell/components/RecordTitleDoubleTextInput.tsx:115
- `'shift+tab'` -> () @ modules/object-record/record-title-cell/components/RecordTitleDoubleTextInput.tsx:137
- `'x'` -> handleSelectRow @ modules/object-record/record-table/record-table-row/hooks/useRecordTableRowHotkeys.ts:100
- ``${Key.Shift}+x`` -> handleSelectRowWithShift @ modules/object-record/record-table/record-table-row/hooks/useRecordTableRowHotkeys.ts:107
- ``${Key.Control}+${Key.Enter}`, `${Key.Meta}+${Key.Enter}`` -> handleOpenRecordInSidePanel @ modules/object-record/record-table/record-table-row/hooks/useRecordTableRowHotkeys.ts:114
- `Key.Enter` -> handleEnterRow @ modules/object-record/record-table/record-table-row/hooks/useRecordTableRowHotkeys.ts:121
- `Key.Escape` -> handleEscape @ modules/object-record/record-table/record-table-row/hooks/useRecordTableRowHotkeys.ts:128
- `Key.Backspace, Key.Delete` -> handleBackspaceOrDelete @ modules/object-record/record-table/record-table-cell/components/RecordTableCellHotkeysEffect.tsx:85
- `Key.Enter` -> handleEnter @ modules/object-record/record-table/record-table-cell/components/RecordTableCellHotkeysEffect.tsx:92
- `Key.Escape` -> handleEscape @ modules/object-record/record-table/record-table-cell/components/RecordTableCellHotkeysEffect.tsx:99
- `'*'` -> handleAnyKey @ modules/object-record/record-table/record-table-cell/components/RecordTableCellHotkeysEffect.tsx:106
- `Key.ArrowUp` -> () @ modules/object-record/record-table/record-table-cell/hooks/useRecordTableCellFocusHotkeys.ts:15
- `Key.ArrowDown` -> () @ modules/object-record/record-table/record-table-cell/hooks/useRecordTableCellFocusHotkeys.ts:24
- `Key.ArrowLeft` -> () @ modules/object-record/record-table/record-table-cell/hooks/useRecordTableCellFocusHotkeys.ts:33
- `Key.ArrowRight` -> () @ modules/object-record/record-table/record-table-cell/hooks/useRecordTableCellFocusHotkeys.ts:42
- `Key.ArrowUp, `${Key.Shift}+${Key.Enter}`, 'k'` -> () @ modules/object-record/record-table/hooks/useRecordTableRowFocusHotkeys.ts:15
- `Key.ArrowDown, 'j'` -> () @ modules/object-record/record-table/hooks/useRecordTableRowFocusHotkeys.ts:24
- `'ctrl+a', 'meta+a'` -> selectAllRows @ modules/object-record/record-table/hooks/useRecordTableSelectAllHotkeys.ts:13
- `Key.Escape` -> resetRecordSelection @ modules/object-record/record-selection/components/RecordSelectionEscapeHotkeyEffect.tsx:10
- `Key.Enter` -> () @ modules/object-record/object-options-dropdown/hooks/useDebouncedSetAndPersistViewName.ts:21
- `Key.Escape` -> () @ modules/object-record/object-filter-dropdown/components/ObjectFilterDropdownOptionSelect.tsx:119
- ``${Key.Control}+${Key.Enter}`, `${Key.Meta}+${Key.Enter}`` -> () @ modules/object-record/record-update-multiple/components/UpdateMultipleRecordsFooter.tsx:30
- ``${Key.Control}+${Key.Enter}`, `${Key.Meta}+${Key.Enter}`` -> () @ modules/object-record/record-merge/components/MergeRecordsFooter.tsx:22
- `Key.ArrowLeft, Key.ArrowUp, Key.ArrowDown, Key.ArrowRight` -> () @ modules/object-record/record-board/components/RecordBoardHotkeyEffect.tsx:15
- `Key.Escape` -> handleEscape @ modules/object-record/record-board/components/RecordBoardBodyEscapeHotkeyEffect.tsx:26
- `'ctrl+a', 'meta+a'` -> selectAllRecords @ modules/object-record/record-board/hooks/useRecordBoardSelectAllHotkeys.ts:13
- `'x'` -> handleSelectCard @ modules/object-record/record-board/hooks/useRecordBoardCardHotkeys.ts:53
- ``${Key.Shift}+x`` -> handleSelectCardWithShift @ modules/object-record/record-board/hooks/useRecordBoardCardHotkeys.ts:60
- ` Key.Enter, `${Key.Control}+${Key.Enter}`, `${Key.Meta}+${Key.Enter}`, ` -> handleOpenRecordInSidePanel @ modules/object-record/record-board/hooks/useRecordBoardCardHotkeys.ts:67
- `Key.Escape` -> handleEscape @ modules/object-record/record-board/hooks/useRecordBoardCardHotkeys.ts:78
- `Key.ArrowLeft` -> () @ modules/object-record/record-board/hooks/useRecordBoardArrowKeysEffect.ts:14
- `Key.ArrowRight` -> () @ modules/object-record/record-board/hooks/useRecordBoardArrowKeysEffect.ts:21
- `Key.ArrowUp` -> () @ modules/object-record/record-board/hooks/useRecordBoardArrowKeysEffect.ts:28
- `Key.ArrowDown` -> () @ modules/object-record/record-board/hooks/useRecordBoardArrowKeysEffect.ts:35
- `Key.Escape` -> () @ modules/object-record/select/components/MultipleSelectDropdown.tsx:64
- `Key.Escape` -> () @ modules/object-record/record-field/ui/meta-types/input/components/RawJsonFieldInput.tsx:122
- `'tab'` -> () @ modules/object-record/record-field/ui/meta-types/input/components/RawJsonFieldInput.tsx:131
- `'shift+tab'` -> () @ modules/object-record/record-field/ui/meta-types/input/components/RawJsonFieldInput.tsx:140
- `Key.Escape` -> handlePickerEscape @ modules/object-record/record-field/ui/form-types/components/FormDateFieldInput.tsx:224
- `Key.Escape` -> handlePickerEscape @ modules/object-record/record-field/ui/form-types/components/FormDateTimeFieldInput.tsx:231
- `Key.Escape` -> () @ modules/workflow/workflow-steps/workflow-actions/code-action/components/WorkflowEditActionCode.tsx:210
- ``${Key.Control}+${Key.Enter}`, `${Key.Meta}+${Key.Enter}`` -> () @ modules/workflow/workflow-steps/components/WorkflowStepCmdEnterButton.tsx:15
- `'ctrl+Enter,meta+Enter'` -> expand @ modules/side-panel/components/SidePanelExpandButton.tsx:15
- ``${Key.Control}+${Key.Enter}`, `${Key.Meta}+${Key.Enter}`` -> handleSend @ modules/side-panel/pages/send-campaign/components/SendCampaignForm.tsx:142
- ` `${Key.Meta}+${Key.Enter}`, `${Key.Control}+${Key.Enter}`, ...(canCreateAnother ? [`${Key.Alt}+${Ke` -> (keyboardEvent) @ modules/side-panel/pages/record-creation-form/components/SidePanelRecordCreationFormPage.tsx:366
- `'ctrl+Enter,meta+Enter'` -> handleSendHotkey @ modules/side-panel/pages/compose-email/components/SidePanelComposeEmailPage.tsx:77
- `'ctrl+Enter,meta+Enter'` -> () @ modules/side-panel/pages/ai-chat-participants/components/SidePanelAddAiChatParticipantsPage.tsx:82
- ``${Key.Meta}+${Key.Enter}`, `${Key.Control}+${Key.Enter}`` -> handleSaveClick @ modules/side-panel/pages/record-update-form/components/SidePanelRecordUpdateFormPage.tsx:185
- ``${Key.Meta}+${Key.Enter}`, `${Key.Control}+${Key.Enter}`` -> handleSaveClick @ modules/side-panel/pages/edit-column/components/SidePanelEditColumnForm.tsx:258
- `'ctrl+Enter,meta+Enter'` -> composerState.handleCreate @ modules/side-panel/pages/compose-calendar-event/components/SidePanelComposeCalendarEventPage.tsx:48
- `Key.Escape` -> () @ modules/command-menu/hooks/useCommandMenuHotKeys.ts:56
- `'ctrl+Enter,meta+Enter'` -> handleSubmitHotkey @ modules/activities/emails/recipients/components/EmailRecipientsFieldInput.tsx:424
- `'ctrl+Enter,meta+Enter'` -> handleSubmitHotkey @ modules/activities/emails/recipients/components/EmailRecipientsFieldInput.tsx:431
- `Key.Enter` -> async () @ modules/views/view-picker/components/ViewPickerContentCreateMode.tsx:100
- `Key.Enter` -> async () @ modules/views/view-picker/components/ViewPickerContentEditMode.tsx:50
- `'ctrl+Enter,meta+Enter'` -> handleClick @ modules/command-menu-item/display/components/CommandMenuAskAiFallbackItem.tsx:39
```

## Open work

For each of the 79 registrations, verify the same key fires the same behaviour in Nudge with
the same focus scope, and capture the before/after in the browser harness. The registration
list above is the checklist; each divergence gets a capture under rust/parity/ui/ and an open
task in rust/UI_PARITY.md with file:line.
