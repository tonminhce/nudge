# Form Input Components

<cite>
**Referenced Files in This Document**
- [input.rs](file://rust/crates/front-ui/src/components/input.rs)
- [select.rs](file://rust/crates/front-ui/src/components/select.rs)
- [textarea.rs](file://rust/crates/front-ui/src/components/textarea.rs)
- [checkbox.rs](file://rust/crates/front-ui/src/components/checkbox.rs)
- [switch.rs](file://rust/crates/front-ui/src/components/switch.rs)
- [button.rs](file://rust/crates/front-ui/src/components/button.rs)
- [components.rs](file://rust/crates/front-ui/src/components.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Accessibility Guide](#accessibility-guide)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
This document explains the form input components exposed by the front-end UI crate: `Input`, `InputGroup`, `Textarea`, `Checkbox`, `Switch`, `Select`, and `Button`. These are Leptos view components written in Rust. They expose props for value state, callbacks for user interaction, presentation options such as size and variant, and accessibility attributes.

The focus is on:
- Props and attributes available to callers.
- Controlled binding patterns with Leptos signals.
- Event handlers for real-time validation.
- Data presentation and composition, such as grouped inputs and compound select lists.
- Accessibility contracts implemented in markup, especially ARIA roles, states, and labels.
- Keyboard interaction behavior that follows native HTML semantics where each component renders a native element.

Note: This component library does not implement its own validation framework, keyboard navigation for composite widgets, or screen-reader announcement system. Callers compose these primitives with their application logic, forms, dialogs, menus, and accessibility helpers.

## Project Structure
These components live under the shared front-end UI crate:

```mermaid
graph TB
  subgraph "front-ui crate"
    Comp["components module"] --> InputMod["input.rs<br/>Input, InputGroup"]
    Comp --> TextareaMod["textarea.rs<br/>Textarea"]
    Comp --> CheckboxMod["checkbox.rs<br/>Checkbox"]
    Comp --> SwitchMod["switch.rs<br/>, Switch"]
    Comp --> SelectMod["select.rs<br/>Select"]
    Comp --> ButtonMod["button.rs<br/>Button"]
  end
```

The `components` entry file re-exports all public component modules so consumers import them from a single path. This structure keeps each UI primitive in its own file while providing a flat public surface.

**Section sources**
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)

## Core Components
The following table summarizes the main inputs, their purpose, and their core props. Values shown are based on the actual Rust types and rendered attributes in the source code.

| Component | Purpose | Key Props | Interaction Pattern | Main Output Element |
|---|---|---|---|---|
| `Input` | Single-line text, email, password, URL, number, or any standard HTML input type | `size`, `variant`, `has_focus_ring`, `grouped`, `input_type`, `name`, `placeholder`, `value`, `required`, `disabled`, `on_input`, `on_change`, `class` | `on_input` fires during typing; `on_change` fires on blur/change semantics | `<input>` |
| `InputGroup` | Groups decorations before or after an input | `children`, `size`, `start_element`, `end_element`, `class` | Presentation wrapper only | `<div>` |
| `Textarea` | Multi-line text input | `value`, `on_input`, `on_change`, `placeholder`, `rows`, `disabled`, `required`, `name`, `class` | Same event model as `Input` | `<textarea>` |
| `Checkbox` | Boolean toggle control | `checked`, `on_change`, `label`, `disabled`, `required`, `name`, `class` | `on_change` receives boolean; label wraps input | Native checkbox inside `<label>` |
| `Switch` | Accessible toggle switch | `checked`, `on_change`, `label`, `disabled`, `class` | Click toggles value; `aria-checked` tracks state | `<button role="switch">` inside `<label>` |
| `Select` | List selection popup | `placeholder`, `value`, `open`, `size`, `items`, `group_label`, `class` | Trigger button exposes `aria-haspopup` and `aria-expanded`; items use `role="option"` | Custom trigger button and listbox popup |
| `Button` | Action initiator | `variant`, `color`, `size`, `full_width`, `loading`, `elevated`, `disabled`, `on_click`, `start_icon`, `end_icon`, `class` | `on_click` receives click event unless disabled or loading | Native `<button>` |

All components use optional CSS classes and data attributes rather than internal DOM layout managers, so styling is delegated to the application's CSS tokens and stylesheets.

**Section sources**
- [input.rs:1-110](file://rust/crates/front-ui/src/components/input.rs#L1-L110)
- [textarea.rs:1-70](file://rust/crates/front-ui/src/components/textarea.rs#L1-L70)
- [checkbox.rs:1-60](file://rust/crates/front-ui/src/components/checkbox.rs#L1-L60)
- [switch.rs:1-60](file://rust/crates/front-ui/src/components/switch.rs#L1-L60)
- [select.rs:1-120](file://rust/crates/front-ui/src/components/select.rs#L1-L120)
- [button.rs:1-210](file://rust/crates/front-ui/src/components/button.rs#L1-L210)

## Architecture Overview
The components follow a consistent shape:
- Accept Leptos signals as controlled values.
- Expose change callbacks for caller-owned state updates.
- Spread native HTML props onto underlying elements.
- Render CSS class constants for consistent design-system naming.
- Use data attributes for style hooks such as `data-variant`, `data-size`, `data-open`, and `data-selected`.

```mermaid
flowchart TD
  Caller["Caller state with Leptos Signal"] --> Component["Form component prop"]
  Component --> Handler["Event callback"]
  Handler --> Caller
  Component --> DOM["Native HTML element"]
  DOM --> Styles["CSS data-* classes"]
  DOM --> ARIA["ARIA roles and states"]
```

## Detailed Component Analysis

### Input and InputGroup

#### Props and Attributes
- `Input`
  - Size and appearance:
    - `size: Option<InputSize>` defaults to medium. It selects between small and medium sizes.
    - `variant: Option<InputVariant>` selects default or plain. When `grouped=true`, it forces the plain variant.
    - `has_focus_ring: bool` defaults to true. Controls the focus ring data attribute.
    - `class: &'static str` adds custom CSS classes.
  - Native input configuration:
    - `input_type: &'static str` defaults to `"text"` if empty.
    - `name`, `placeholder`, `required`, `disabled`.
  - State and events:
    - `value: Option<Signal<String>>` drives a controlled value. The test suite demonstrates using `InputProps::builder().value(signal).build()`.
    - `on_input: Option<Callback<String>>` runs on every input event.
    - `on_change: Option<Callback<String>>` runs on change.
  - Rendering details:
    - Renders `<input>` with computed root class.
    - Sets `data-variant`, `data-focus-ring`, and `data-grouped`.
- `InputGroup`
  - Composition prop:
    - `children` holds the input element.
    - `start_element` and `end_element` wrap content in spans for prefix/suffix decoration.
  - Appearance:
    - `size: Option<InputSize>`.
    - `class: &'static str`.

#### Validation Integration
- Built-in browser validation uses the `required` attribute.
- Real-time formatting should update the call site's string signal through `on_input`.
- Disabled propagation prevents handlers from running when `disabled=true`.

#### Usage Example References
A controlled input looks like this in concept:

```mermaid
sequenceDiagram
  participant App as "App signal"
  participant Input as "Input component"
  participant Caller as "Caller handler"
  Caller->>App: set_value(next_string)
  App-->>Input: value signal
  Input-->>Caller: on_input(next_string)
```

For a controlled field bound to a form record, pass the record field as a Leptos `Signal<String>` into `value` and forward the change to update the same record.

**Section sources**
- [input.rs:1-110](file://rust/crates/front-ui/src/components/input.rs#L1-L110)
- [input.rs:110-227](file://rust/crates/front-ui/src/components/input.rs#L110-L227)

### Textarea

#### Props and Attributes
- `value: Signal<String>` controls the displayed text.
- `on_input` and `on_change` receive `String` payloads.
- `placeholder`, `rows`, `name`, `required`, `disabled`, and `class`.

#### Value Binding
The text content comes from the `value` signal and also through `prop:value`. This ensures the textarea stays synchronized with the caller-controlled signal even if it changes externally.

#### Validation Integration
Like `Input`, browser validation can use `required`, and application validation logic updates through callbacks.

**Section sources**
- [textarea.rs:1-70](file://rust/crates/front-ui/src/components/textarea.rs#L1-L70)
- [textarea.rs:70-108](file://rust/crates/front-ui/src/components/textarea.rs#L70-L108)

### Checkbox

#### Props and Attributes
- `checked: Signal<bool>` controls checked state.
- `on_change: Option<Callback<bool>>` emits the new boolean when toggled.
- `label: &'static str`, `disabled`, `required`, `name`, `class`.

#### Markup Contract
It wraps a native checkbox inside a `<label>` and includes a sibling span for the accessible label. Tests assert the presence of both the root class and label class.

#### Controlled vs Uncontrolled
There is no separate uncontrolled prop. Use `checked` for full control; omit it only when you rely entirely on internal HTML behavior, which would require supplying your own signal-less value at render time. The recommended pattern is always controlled via a signal.

```mermaid
flowchart TD
  Start["User clicks checkbox label"] --> Toggle["HTML checkbox update"]
  Toggle --> Handler["on_change(boolean)"]
  Handler --> Caller["Update caller's Signal<bool>"]
  Caller --> ReRender["Re-render Checkbox with new checked state"]
```

**Section sources**
- [checkbox.rs:1-60](file://rust/crates/front-ui/src/components/checkbox.rs#L1-L60)
- [checkbox.rs:60-102](file://rust/crates/front-ui/src/components/checkbox.rs#L60-L102)

### Switch

#### Props and Attributes
- `checked: Signal<bool>`
- `on_change: Option<Callback<bool>>`
- `label: &'static str`, `disabled`, `class`

#### Accessibility Contract
- Renders a `<button role="switch">`.
- Uses dynamic `aria-checked` derived from the current signal.
- Applies an optional `aria-label` from the provided label.
- Decorative thumb span is marked `aria-hidden="true"`.
- Calls to `on_change` invert the current signal value; they do not propagate key handling, but clicking works natively because it is a `<button>`.

#### User Interaction Model
Clicking toggles the switch programmatically by calling `on_change(!checked.get())`. Disabled switches skip the handler.

```mermaid
sequenceDiagram
  participant User as "User"
  participant Switch as "Switch button"
  participant Caller as "App state"
  User->>Switch: click
  Switch->>Switch: read checked signal
  Switch->>Caller: on_change(!current)
  Caller-->>Switch: updated checked signal
  Switch-->>User: aria-checked updates
```

**Section sources**
- [switch.rs:1-60](file://rust/crates/front-ui/src/components/switch.rs#L1-L60)
- [switch.rs:60-99](file://rust/crates/front-ui/src/components/switch.rs#L60-L99)

### Select

The `Select` component models a simplified list selector. It exports a helper class function and renders a trigger plus a popup container.

#### Public Types
- `SelectItem`:
  - Fields: `label`, `selected`, `disabled`.
  - Constructors:
    - `SelectItem::new(label)` creates an unselected item.
    - `SelectItem::selected(label)` marks an item selected.

#### Props
- `placeholder: &'static str`
- `value: &'static str`
- `open: bool`
- `size: Option<InputSize>`
- `items: Vec<SelectItem>`
- `group_label: &'static str`
- `class: &'static str`

#### Behavior
- The trigger computes displayed text as either `value` or `placeholder`.
- The trigger button has `type="button"`, `aria-haspopup="listbox"`, and conditional `aria-expanded` driven by `open`.
- Each item renders with `role="option"` and data attributes `data-selected` and `data-disabled`.
- Optional group label and separator are rendered inside the popup container.

Important limitation: this implementation does not contain built-in open/close state management, keyboard focus management for a custom listbox, or programmatic selection updates. Consumers should manage the `open` prop and item selection themselves.

```mermaid
flowchart TD
  Trigger["Trigger button"] --> Items["Items with role=option"]
  Trigger --> Popup["Popup container role=listbox"]
  Items --> Selected{"Selected?"}
  Selected -->|"Yes"| Mark["data-selected"]
  Selected -->|"No"| Empty["no selection marker"]
```

**Section sources**
- [select.rs:1-120](file://rust/crates/front-ui/src/components/select.rs#L1-L120)
- [select.rs:120-185](file://rust/crates/front-ui/src/components/select.rs#L120-L185)

### Button

#### Props and Options
- `variant: Option<ButtonVariant>` supports solid, outline, ghost, soft, and link.
- `color: Option<ButtonColor>` supports neutral, accent, danger, success, and inherit.
- `size: Option<ButtonSize>` supports sm and md.
- `full_width: bool`
- `loading: bool`
- `elevated: bool`
- `disabled: bool`
- `on_click: Option<Callback<leptos::web_sys::MouseEvent>>`
- `start_icon: Option<AnyView>`
- `end_icon: Option<AnyView>`
- `class: &'static str`

#### State Management
`ButtonState` composes variant, color, size, and flags. There is also a builder-style validation function `resolve_button(variant, color)` that rejects `solid` with `color=inherit`.

#### Interaction Details
- Always renders `<button type="button">`.
- Effective disabled state combines explicit `disabled` and `loading`.
- Emits `aria-busy="true"` while loading.
- Loading hides normal content and shows a loader span.
- `on_click` is skipped when effective disabled.

```mermaid
classDiagram
  class ButtonState {
    +variant
    +color
    +size
    +full_width
    +loading
    +elevated
    +disabled
    +class() String
    +new(...)
  }

  class Button_variant {
    +solid
    +outline
    +ghost
    +soft
    +link
  }

  class Button_color {
    +neutral
    +accent
    +danger
    +success
    +inherit
  }

  class Button_size {
    +sm
    +md
  }

  ButtonState --> Button_variant
  ButtonState --> Button_color
  ButtonState --> Button_size
```

**Diagram sources**
- [button.rs:1-90](file://rust/crates/front-ui/src/components/button.rs#L1-L90)
- [button.rs:100-150](file://rust/crates/front-ui/src/components/button.rs#L100-L150)

**Section sources**
- [button.rs:1-210](file://rust/crates/front-ui/src/components/button.rs#L1-L210)
- [button.rs:201-371](file://rust/crates/front-ui/src/components/button.rs#L201-L371)

## Dependency Analysis
Internal relationships among components:

```mermaid
graph LR
  Button["button.rs<br/>join_classes, enums"] --> Input["input.rs"]
  Button --> Textarea["textarea.rs"]
  Button --> Checkbox["checkbox.rs"]
  Button --> Switch["switch.rs"]
  Button --> Select["select.rs"]

  Input --> InputGroup["input.rs"]

  ComponentsIndex["components.rs"] --> Input
  ComponentsIndex --> Textarea
  ComponentsIndex --> Checkbox
  ComponentsIndex --> Switch
  ComponentsIndex --> Select
  ComponentsIndex --> Button
```

- `Input`, `Textarea`, `Checkbox`, `Switch`, and `Select` reuse `join_classes` from `button.rs`.
- `Select` imports `InputSize` from `input.rs`.
- All components are re-exported through `components.rs`.

Potential coupling concerns:
- Styling relies on shared class names and data attributes. Changing one component's classes can affect visual parity across components.
- `Select` expects `InputSize` from `input.rs`. Adding sizes there may need corresponding updates in `Select`.

No circular Rust import cycles were observed among these files.

**Section sources**
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)
- [input.rs:1-10](file://rust/crates/front-ui/src/components/input.rs#L1-L10)
- [select.rs:1-8](file://rust/crates/front-ui/src/components/select.rs#L1-L8)

## Performance Considerations
- Controlled bindings pass Leptos signals directly into props, enabling reactive rerenders of changed inputs.
- Native event handlers are attached to `<input>`, `<textarea>`, `<button>`, and the switch control.
- Avoid putting heavy computation in every keystroke handler for real-time validation. Prefer debounced formatting or lazy validation strategies at the caller layer.
- Keep `items` for `Select` reasonably sized. The component currently maps all items without virtualization.
- Disable unnecessary handlers by passing `disabled=true` when appropriate so callbacks are skipped.
- Prefer stable CSS class composition through `join_classes` and avoid runtime string manipulation inside views.

## Accessibility Guide

### General Guidelines
- Use `name` on native inputs for form grouping and semantics.
- Pair visible labels with accessible labels or associate label text with inputs.
- Preserve semantic roles by using native elements where possible.
- Reflect application state in ARIA attributes only when necessary; prefer native properties such as `checked` and `disabled` first.
- Announce status changes using external mechanisms such as toasts, live regions, or dialog announcements. The input components do not implement automatic announcements.

### Keyboard Expectations
Each component delegates keyboard behavior to the underlying native element:

| Component | Expected Keyboard Behavior | Notes |
|---|---|---|
| `Input` | Arrow keys navigate editable fields according to type; Escape, Enter, Tab follow browser rules | No custom key handler is added |
| `Textarea` | Same as `Input`, plus multi-line editing | Line breaks supported by native textarea |
| `Checkbox` | Space toggles; Tab moves focus; Label click toggles | Implemented using native checkbox in label |
| `Switch` | Space toggles button; Tab navigates; Focusable button | Role is `switch` |
| `Select` | The trigger is a `<button>`, so space or Enter activates it | The current implementation does not include custom keyboard focus traversal for items |
| `Button` | Space and Enter activate; focus follows Tab order | Standard button behavior |

Callers must add custom key listeners or use higher-order components if they want menu-like keyboard navigation for `Select`.

### ARIA Summary
- `Input`: no special ARIA; relies on native attributes.
- `Textarea`: no special ARIA; native.
- `Checkbox`: native checkbox in label; tests verify `checked`, `required`, `disabled`, and label class.
- `Switch`:
  - `role="switch"` on the control button.
  - Dynamic `aria-checked`.
  - Conditional `aria-label` from label.
  - Visual-only inner span uses `aria-hidden="true"`.
- `Select`:
  - Trigger button has `aria-haspopup="listbox"`.
  - Conditional `aria-expanded` based on `open`.
  - Popup container has `role="listbox"`.
  - Items have `role="option"` and conditional `aria-selected`.

### Screen Reader Announcements
None of the components include live region announcements. To announce errors or successes:
- Render error messages near the field, optionally linked through `aria-describedby` using generated IDs from `next_dom_id` in `components.rs`.
- Update application toast or status components on validation outcomes.
- For `Select`, announce new selections through an external mechanism because the current implementation does not automatically update an announcer when `value` changes.

### Practical Patterns
- Required fields: set `required=true` and display a visible label or message.
- Disabled fields: always pass `disabled=true` so handlers do not run.
- Grouped inputs: combine `InputGroup`, `Input`, and icon/decoration nodes.
- Compound patterns: build wrappers around `Checkbox`, `Switch`, and `Select` to combine label, helper text, and error feedback.

**Section sources**
- [checkbox.rs:1-60](file://rust/crates/front-ui/src/components/checkbox.rs#L1-L60)
- [switch.rs:1-60](file://rust/crates/front-ui/src/components/switch.rs#L1-L60)
- [select.rs:40-120](file://rust/crates/front-ui/src/components/select.rs#L40-L120)
- [components.rs:50-60](file://rust/crates/front-ui/src/components.rs#L50-L60)

## Troubleshooting Guide

### Control Mismatches
Symptom: A controlled input appears stale or the browser tries to edit it despite a `value` prop.
- Ensure you pass a Leptos `Signal<String>` (or `Signal<bool>` for `Checkbox`/`Switch`) into `value`/`checked`.
- Verify the change callback updates the same signal.

References:
- [input.rs:30-95](file://rust/crates/front-ui/src/components/input.rs#L30-L95)
- [textarea.rs:12-50](file://rust/crates/front-ui/src/components/textarea.rs#L12-L50)

### Handlers Not Firing
Symptom: Events do not reach the callback.
- Check whether `disabled=true` is set. Both `Input`, `Textarea`, `Checkbox`, `Switch`, and `Button` skip callbacks when disabled or effectively disabled.
- Make sure the callback is captured by closure properly.

References:
- [input.rs:60-95](file://rust/crates/front-ui/src/components/input.rs#L60-L95)
- [textarea.rs:30-50](file://rust/crates/front-ui/src/components/textarea.rs#L30-L50)
- [checkbox.rs:30-47](file://rust/crates/front-ui/src/components/checkbox.rs#L30-L47)
- [switch.rs:30-48](file://rust/crates/front-ui/src/components/switch.rs#L30-L48)
- [button.rs:210-240](file://rust/crates/front-ui/src/components/button.rs#L210-L240)

### Select Does Not Close Automatically
Symptom: After choosing an item, the popup remains open.
- The component does not close itself. Manage `open` manually.
- Toggle `open` in response to item selection outside the current implementation.

Reference:
- [select.rs:60-120](file://rust/crates/front-ui/src/components/select.rs#L60-L120)

### Invalid Button Configuration
Symptom: Compilation or runtime errors about solid buttons with inherit color.
- `resolve_button(ButtonVariant::Solid, ButtonColor::Inherit)` is explicitly rejected. Use outline, ghost, soft, or link instead.

Reference:
- [button.rs:110-150](file://rust/crates/front-ui/src/components/button.rs#L110-L150)
- [button.rs:270-310](file://rust/crates/front-ui/src/components/button.rs#L270-L310)

### Class Conflicts or Missing Styles
Symptom: Inputs look incorrect or do not respond to custom CSS.
- `Input`, `InputGroup`, `Textarea`, `Checkbox`, `Switch`, `Select`, and `Button` compute classes through `join_classes`.
- Add your classes through the `class` prop.
- Inspect `data-*` attributes such as `data-variant`, `data-size`, `data-loading`, `data-open`, and `data-selected` for debugging.

Reference:
- [button.rs:70-120](file://rust/crates/front-ui/src/components/button.rs#L70-L120)

## Conclusion
The form input components provide a minimal, native-accessible foundation for building Leptos applications:
- `Input` and `Textarea` bind to strings.
- `Checkbox` and `Switch` bind to booleans.
- `Select` provides a declarative list contract with ARIA attributes but no built-in interactive popup state machine.
- `Button` centralizes common action-state styling and accessibility attributes.

For production applications, callers typically wrap these primitives in domain-specific fields that add validation, internationalized labels, error messaging, compound layouts, and focused accessibility features.