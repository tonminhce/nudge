# Settings leaf diff (reference 2.61.0 vs nudge 2026-12-01)

## settings-members
leaves: reference 15, nudge 10
container delta: {}
missing on nudge (6): text "-"; text "parity-aa6ab911bc28@nudge.test"; text "P"; text "Parity Probe"; text "parity-probe-55ec671a@refhq.test"; text "parity-probe-61fe4a62@refhq.test"
extra on nudge (1): text "cap1796128645@sm.test"
style/geometry deltas (2):
- button "button" {"gap":{"reference":"normal","nudge":"4px"}}
- text "-" {"y":{"reference":446,"nudge":431}}

## settings-members-invite
leaves: reference 16, nudge 16
container delta: {}
missing on nudge (1): input "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/invite/2c"
extra on nudge (0): none
style/geometry deltas (6):
- button "button" {"gap":{"reference":"normal","nudge":"4px"},"w":{"reference":94,"nudge":96}}
- input "input" {"color":{"reference":"color(display-p3 0.922 0.922 0.922)","nudge":"color(display-p3 0.506 0.506 0.506)"},"w":{"reference":480,"nudge":592},"y":{"reference":479,"nudge":356}}
- text "Default role" {"w":{"reference":72,"nudge":71},"left":{"reference":517,"nudge":538}}
- button "button" {"gap":{"reference":"normal","nudge":"4px"},"w":{"reference":70,"nudge":52},"left":{"reference":626,"nudge":644}}
- link "/settings/security/approved-access-domai" {"w":{"reference":694,"nudge":696}}
- text "Add Approved Access Domain" {"gap":{"reference":"8px","nudge":"normal"},"w":{"reference":624,"nudge":656},"left":{"reference":41,"nudge":32}}

## settings-members-roles
leaves: reference 17, nudge 16
container delta: {}
missing on nudge (3): link "/settings/members/roles/897ec20c-95c0-4ba7-84de-1d8b21d5f08a"; text "P" x3; link "/settings/members/roles/b4bfc9ac-c78a-45f3-a398-542cec0da203"
extra on nudge (4): link "/settings/members/roles/0d1147c7-1617-4f38-8306-498694babfde"; text "Member"; link "/settings/members/roles/ecd71720-f6fa-4f9f-a924-52cc5cb9a48f"; text "Admin"
style/geometry deltas (5):
- button "button" {"gap":{"reference":"normal","nudge":"4px"}}
- button "button" {"gap":{"reference":"normal","nudge":"4px"},"w":{"reference":108,"nudge":110},"y":{"reference":517,"nudge":495}}
- text "Custom" {"left":{"reference":360,"nudge":340},"y":{"reference":444,"nudge":429}}
- text "Custom" {"left":{"reference":360,"nudge":340},"y":{"reference":476,"nudge":462}}
- text "Create Role" {"y":{"reference":521,"nudge":499}}

