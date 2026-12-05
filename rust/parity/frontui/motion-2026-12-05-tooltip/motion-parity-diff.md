<!-- BEGIN GENERATED motion-parity-diff -->

Reference capture: `tooltip-ref-2026-12-05.json` mode=reference origin=http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 at=2026-12-05T13:24:30.092Z
Port capture: `tooltip-port-2026-12-05.json` mode=nudge origin=http://127.0.0.1:3093 at=2026-12-05T13:24:10.609Z
Surface fingerprints: 12 captures, intra-side repeats=['reference:/objects/people,/objects/people:tooltip', 'port:/objects/people,/objects/people:row-hover,/objects/people:command-menu,/objects/people:tooltip'] (a zero-difference surface only PASSes when its fingerprint is unique among its own side's captures)

| surface | scenario | kind | family | reference | port | port file:line |
| --- | --- | --- | --- | --- | --- | --- |
| /objects/people | animated-element set (label-paired) | measured | motion-animated-element-set | 23 labels, 7 unmatched | 48 labels, 32 unmatched | port-only: All People, All PeoplePerson Record Page, Attachments, Avatar, ... |
| /objects/people | 8 animated nodes change tag | measured | motion-animated-node-tag | Company: div; Created by: div; Creation date: div | Company: button; Created by: button; Creation date: button | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people | Probes | collision | motion-transitionProperty | height, opacity | absent | unlocated |
| /objects/people | Probes [background, color, gap] | collision | motion-transitionProperty | absent | background, color, gap (x1) | unlocated |
| /objects/people | 45 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| /objects/people:command-menu | animated-element set (label-paired) | measured | motion-animated-element-set | 31 labels, 15 unmatched | 48 labels, 32 unmatched | port-only: All People, All PeoplePerson Record Page, Attachments, Avatar, ... |
| /objects/people:command-menu | 8 animated nodes change tag | measured | motion-animated-node-tag | Company: div; Created by: div; Creation date: div | Company: button; Created by: button; Creation date: button | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:command-menu | Probes | collision | motion-transitionProperty | height, opacity | absent | unlocated |
| /objects/people:command-menu | Probes [background, color, gap] | collision | motion-transitionProperty | absent | background, color, gap (x1) | unlocated |
| /objects/people:command-menu | 45 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| /objects/people:row-hover | animated-element set (label-paired) | measured | motion-animated-element-set | 25 labels, 9 unmatched | 48 labels, 32 unmatched | port-only: All People, All PeoplePerson Record Page, Attachments, Avatar, ... |
| /objects/people:row-hover | 8 animated nodes change tag | measured | motion-animated-node-tag | Company: div; Created by: div; Creation date: div | Company: button; Created by: button; Creation date: button | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:row-hover | Probes | collision | motion-transitionProperty | height, opacity | absent | unlocated |
| /objects/people:row-hover | Probes [background, color, gap] | collision | motion-transitionProperty | absent | background, color, gap (x1) | unlocated |
| /objects/people:row-hover | 45 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| /objects/people:side-panel | animated-element set (label-paired) | measured | motion-animated-element-set | 29 labels, 13 unmatched | 51 labels, 35 unmatched | port-only: All People, All PeoplePerson Record Page, Attachments, Avatar, ... |
| /objects/people:side-panel | 8 animated nodes change tag | measured | motion-animated-node-tag | Company: div; Created by: div; Creation date: div | Company: button; Created by: button; Creation date: button | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:side-panel | Options [background] | measured | motion-transitionDuration | 0.1s (x1) | 0.1s (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-transitionTimingFunction | ease (x1) | ease (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-transitionDelay | 0s (x1) | 0s (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-animationName | none (x1) | none (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-animationDuration | 0s (x1) | 0s (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-animationTimingFunction | ease (x1) | ease (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-animationIterationCount | 1 (x1) | 1 (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-tokenFast | .15 | 0.15, 0.15 | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-tokenNormal | .3 | 0.3, 0.3 | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-tokenInstant | .075 | 0.075, 0.075 | unlocated |
| /objects/people:side-panel | Probes | collision | motion-transitionProperty | height, opacity | absent | unlocated |
| /objects/people:side-panel | Probes [background, color, gap] | collision | motion-transitionProperty | absent | background, color, gap (x1) | unlocated |
| /objects/people:side-panel | 42 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| /objects/people:tooltip | animated-element set (label-paired) | measured | motion-animated-element-set | 23 labels, 7 unmatched | 48 labels, 32 unmatched | port-only: All People, All PeoplePerson Record Page, Attachments, Avatar, ... |
| /objects/people:tooltip | 8 animated nodes change tag | measured | motion-animated-node-tag | Company: div; Created by: div; Creation date: div | Company: button; Created by: button; Creation date: button | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:tooltip | Probes | collision | motion-transitionProperty | height, opacity | absent | unlocated |
| /objects/people:tooltip | Probes [background, color, gap] | collision | motion-transitionProperty | absent | background, color, gap (x1) | unlocated |
| /objects/people:tooltip | 45 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| welcome | animated-element set (label-paired) | measured | motion-animated-element-set | 3 labels, 2 unmatched | 3 labels, 2 unmatched | port-only: A, Welcome, API Test. |
| welcome | 3 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/create-form.css:212 (.record-create-actions .t-button) |

| surface | verdict | divergences |
| --- | --- | --- |
| /objects/people | DIFF | 4 |
| /objects/people:command-menu | DIFF | 4 |
| /objects/people:row-hover | DIFF | 4 |
| /objects/people:side-panel | DIFF | 14 |
| /objects/people:tooltip | DIFF | 4 |
| welcome | DIFF | 1 |

CAPTURE_TOTALS reference_surfaces=6 port_surfaces=6 shared=6
<!-- END GENERATED motion-parity-diff -->
