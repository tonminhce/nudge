# Settings leaf diff (reference 2.61.0 vs nudge 2026-12-01)

## settings-profile
leaves: reference 586, nudge 34
container delta: {}
missing on nudge (31): button "button" x184; label "First Name"; input "Parity"; label "Last Name"; input "Probe"; input "parity-probe-55ec671a@refhq.test"; text "Chrome on macOS" x158; text "Last active now · ::ffff:192.168.65.1"; text "This device"; text "Last active half a minute ago · ::ffff:192.168.65.1"; text "Last active 12 minutes ago · ::ffff:192.168.65.1" x2; text "Unknown device" x26; text "Last active 18 minutes ago · ::ffff:192.168.65.1"; text "Last active 26 minutes ago · ::ffff:192.168.65.1"; text "Last active 29 minutes ago · ::ffff:192.168.65.1"; text "Last active 35 minutes ago · ::ffff:192.168.65.1"; text "Last active about 1 hour ago · ::ffff:192.168.65.1" x5; text "Last active about 2 hours ago · ::ffff:192.168.65.1" x9; text "Last active about 3 hours ago · ::ffff:192.168.65.1" x31; text "Last active about 4 hours ago · ::ffff:192.168.65.1" x37; text "Last active about 5 hours ago · ::ffff:192.168.65.1" x17; text "Last active about 6 hours ago · ::ffff:192.168.65.1" x12; text "Last active about 7 hours ago · ::ffff:192.168.65.1" x9; text "Last active about 8 hours ago · ::ffff:192.168.65.1" x29; text "Last active about 9 hours ago · ::ffff:192.168.65.1" x6; text "Last active about 15 hours ago · ::ffff:192.168.65.1" x6; text "Last active about 16 hours ago · ::ffff:192.168.65.1" x7; text "Last active about 17 hours ago · ::ffff:192.168.65.1"; text "Last active about 18 hours ago · ::ffff:192.168.65.1"; text "Last active about 19 hours ago · ::ffff:192.168.65.1" x6; text "Log out all other devices"
extra on nudge (5): label "label"; text "First Name"; input "input"; text "Last Name"; input "probe@local.test"
style/geometry deltas (10):
- button "button" {"gap":{"reference":"normal","nudge":"4px"},"w":{"reference":80,"nudge":82}}
- button "button" {"gap":{"reference":"normal","nudge":"4px"},"w":{"reference":86,"nudge":88}}
- button "button" {"padding":{"reference":"0px 8px","nudge":"0px"},"gap":{"reference":"normal","nudge":"4px"}}
- button "button" {"gap":{"reference":"normal","nudge":"4px"}}
- button "button" {"color":{"reference":"color(display-p3 0.6 0.6 0.6)","nudge":"color(display-p3 0.744 0.234 0.222)"},"backgroundColor":{"reference":"rgba(0, 0, 0, 0)","nudge":"color(display-p3 0 0 0 / 0.02)"},"padding":{"reference":"0px","nudge":"0px 8px"},"gap":{"reference":"normal","nudge":"4px"},"w":{"reference":24,"nudge":112},"h":{"reference":24,"nudge":32},"left":{"reference":663,"nudge":0},"y":{"reference":834,"nudge":877}}
- text "Authenticator App" {"gap":{"reference":"8px","nudge":"normal"},"w":{"reference":519,"nudge":543}}
- text "Deactivated" {"left":{"reference":584,"nudge":592}}
- heading "Danger zone" {"y":{"reference":8212,"nudge":818}}
- text "Delete account and all the associated da" {"y":{"reference":8236,"nudge":842}}
- text "Delete account" {"y":{"reference":8279,"nudge":885}}

## settings-community
leaves: reference 24, nudge 14
container delta: {}
missing on nudge (6): label "label" x4; label "Inbox"; text "Share AI chat threads with teammates and triage them from a shared inbox"; input "on" x2; label "New REST Metadata API Format"; text "Return objects and fields from /rest/metadata without the legacy data.objects / data.fields wrapper. The legacy format will be discontinued on November 15, 2026."
extra on nudge (0): none
style/geometry deltas (14):
- heading "Join the community" {"y":{"reference":256,"nudge":72}}
- text "Stay up to date with product news and co" {"y":{"reference":280,"nudge":96}}
- link "https://discord.com/invite/cx5n4Jzs57" {"y":{"reference":317,"nudge":133}}
- text "Join our Discord" {"gap":{"reference":"8px","nudge":"normal"},"y":{"reference":329,"nudge":145}}
- link "https://x.com/twentycrm" {"y":{"reference":317,"nudge":133}}
- text "Follow us on X" {"gap":{"reference":"8px","nudge":"normal"},"y":{"reference":329,"nudge":145}}
- heading "Partners" {"y":{"reference":390,"nudge":206}}
- text "Hire a partner to help you implement and" {"y":{"reference":414,"nudge":230}}
- link "https://twenty.com/partners/list" {"y":{"reference":450,"nudge":266}}
- text "Browse partners" {"gap":{"reference":"8px","nudge":"normal"},"y":{"reference":462,"nudge":278}}
- heading "Features" {"y":{"reference":523,"nudge":339}}
- text "Try our upcoming features. Note they are" {"y":{"reference":547,"nudge":363}}
- link "https://twenty.com/releases" {"y":{"reference":742,"nudge":400}}
- text "Read changelog" {"gap":{"reference":"8px","nudge":"normal"},"y":{"reference":754,"nudge":412}}

## settings-experience
leaves: reference 49, nudge 49
container delta: {}
missing on nudge (1): text "System settings · Sunday"
extra on nudge (1): text "Monday"
style/geometry deltas (6):
- input "Light" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"left":{"reference":-475,"nudge":-585}}
- input "Dark" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"left":{"reference":-475,"nudge":-585}}
- input "System" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"left":{"reference":-475,"nudge":-585}}
- input "Salesfarce" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"color":{"reference":"rgb(0, 0, 0)","nudge":"rgb(84, 84, 84)"},"left":{"reference":-475,"nudge":-585}}
- input "SIDE_PANEL" {"fontSize":{"reference":"13.3333px","nudge":"13px"}}
- input "RECORD_PAGE" {"fontSize":{"reference":"13.3333px","nudge":"13px"}}

