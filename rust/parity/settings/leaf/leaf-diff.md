# Settings leaf diff (reference 2.61.0 vs nudge 2026-12-01)

## settings-profile
leaves: reference 300, nudge 30
container delta: {}
missing on nudge (39): button "button" x92; text "Upload"; text "Remove"; label "First Name"; input "Parity"; label "Last Name"; input "Probe"; input "parity-probe-55ec671a@refhq.test"; text "Change Password"; text "Chrome on macOS" x81; text "Last active now · ::ffff:192.168.65.1" x2; text "This device"; text "Last active half a minute ago · ::ffff:192.168.65.1"; text "Last active 1 minute ago · ::ffff:192.168.65.1"; text "Last active 2 minutes ago · ::ffff:192.168.65.1" x2; text "Last active 4 minutes ago · ::ffff:192.168.65.1" x3; text "Last active 5 minutes ago · ::ffff:192.168.65.1"; text "Last active 6 minutes ago · ::ffff:192.168.65.1" x3; text "Unknown device" x10; text "Last active 7 minutes ago · ::ffff:192.168.65.1" x2; text "Last active 10 minutes ago · ::ffff:192.168.65.1"; text "Last active 11 minutes ago · ::ffff:192.168.65.1"; text "Last active 12 minutes ago · ::ffff:192.168.65.1"; text "Last active 14 minutes ago · ::ffff:192.168.65.1"; text "Last active 17 minutes ago · ::ffff:192.168.65.1"; text "Last active 25 minutes ago · ::ffff:192.168.65.1"; text "Last active 28 minutes ago · ::ffff:192.168.65.1"; text "Last active 30 minutes ago · ::ffff:192.168.65.1"; text "Last active 31 minutes ago · ::ffff:192.168.65.1"; text "Last active 32 minutes ago · ::ffff:192.168.65.1"; text "Last active 33 minutes ago · ::ffff:192.168.65.1"; text "Last active 40 minutes ago · ::ffff:192.168.65.1"; text "Last active 43 minutes ago · ::ffff:192.168.65.1"; text "Last active 44 minutes ago · ::ffff:192.168.65.1"; text "Last active about 1 hour ago · ::ffff:192.168.65.1" x9; text "Last active about 2 hours ago · ::ffff:192.168.65.1" x12; text "Last active about 3 hours ago · ::ffff:192.168.65.1" x9; text "Last active about 4 hours ago · ::ffff:192.168.65.1" x30; text "Last active about 5 hours ago · ::ffff:192.168.65.1" x2
extra on nudge (11): button "Upload"; button "Remove"; label "label"; text "First Name"; input "input"; text "Last Name"; input "probe@local.test"; button "Change Password"; heading "Danger zone"; text "Delete account and all the associated data"; button "Delete account"
style/geometry deltas (17):
- heading "Picture" {"y":{"reference":72,"nudge":120}}
- button "button" {"borderRadius":{"reference":"16px","nudge":"32px"},"y":{"reference":104,"nudge":152}}
- button "button" {"padding":{"reference":"0px 8px","nudge":"0px"},"borderRadius":{"reference":"16px","nudge":"32px"},"gap":{"reference":"normal","nudge":"4px"},"w":{"reference":80,"nudge":32},"left":{"reference":84,"nudge":664},"y":{"reference":104,"nudge":453}}
- text "We support your square PNGs, JPEGs and G" {"w":{"reference":612,"nudge":313},"y":{"reference":148,"nudge":196}}
- heading "Name" {"y":{"reference":204,"nudge":252}}
- text "Your name as it will be displayed" {"y":{"reference":228,"nudge":276}}
- heading "Email" {"y":{"reference":346,"nudge":394}}
- text "The email associated to your account" {"y":{"reference":370,"nudge":418}}
- heading "Two Factor Authentication" {"y":{"reference":469,"nudge":517}}
- text "Enhances security by requiring a code al" {"y":{"reference":493,"nudge":541}}
- link "/settings/profile/two-factor-authenticat" {"y":{"reference":530,"nudge":578}}
- text "Authenticator App" {"gap":{"reference":"8px","nudge":"normal"},"w":{"reference":519,"nudge":543},"y":{"reference":542,"nudge":590}}
- text "Deactivated" {"left":{"reference":584,"nudge":591},"y":{"reference":542,"nudge":590}}
- heading "Change Password" {"y":{"reference":603,"nudge":651}}
- text "Receive an email containing password upd" {"y":{"reference":627,"nudge":675}}
- heading "Devices" {"y":{"reference":726,"nudge":774}}
- text "Devices with an active session on your a" {"y":{"reference":750,"nudge":798}}

## settings-community
leaves: reference 24, nudge 14
container delta: {}
missing on nudge (6): label "label" x4; label "Inbox"; text "Share AI chat threads with teammates and triage them from a shared inbox"; input "on" x2; label "New REST Metadata API Format"; text "Return objects and fields from /rest/metadata without the legacy data.objects / data.fields wrapper. The legacy format will be discontinued on November 15, 2026."
extra on nudge (0): none
style/geometry deltas (14):
- heading "Join the community" {"y":{"reference":256,"nudge":120}}
- text "Stay up to date with product news and co" {"y":{"reference":280,"nudge":144}}
- link "https://discord.com/invite/cx5n4Jzs57" {"y":{"reference":317,"nudge":181}}
- text "Join our Discord" {"gap":{"reference":"8px","nudge":"normal"},"y":{"reference":329,"nudge":193}}
- link "https://x.com/twentycrm" {"y":{"reference":317,"nudge":181}}
- text "Follow us on X" {"gap":{"reference":"8px","nudge":"normal"},"y":{"reference":329,"nudge":193}}
- heading "Partners" {"y":{"reference":390,"nudge":254}}
- text "Hire a partner to help you implement and" {"y":{"reference":414,"nudge":278}}
- link "https://twenty.com/partners/list" {"y":{"reference":450,"nudge":314}}
- text "Browse partners" {"gap":{"reference":"8px","nudge":"normal"},"y":{"reference":462,"nudge":326}}
- heading "Features" {"y":{"reference":523,"nudge":387}}
- text "Try our upcoming features. Note they are" {"y":{"reference":547,"nudge":411}}
- link "https://twenty.com/releases" {"y":{"reference":742,"nudge":448}}
- text "Read changelog" {"gap":{"reference":"8px","nudge":"normal"},"y":{"reference":754,"nudge":460}}

## settings-experience
leaves: reference 49, nudge 49
container delta: {}
missing on nudge (1): text "System settings · Sunday"
extra on nudge (1): text "Monday"
style/geometry deltas (48):
- heading "Appearance" {"y":{"reference":72,"nudge":120}}
- label "label" {"y":{"reference":104,"nudge":152}}
- label "label" {"y":{"reference":104,"nudge":152}}
- label "label" {"y":{"reference":104,"nudge":152}}
- label "label" {"y":{"reference":104,"nudge":152}}
- label "label" {"y":{"reference":506,"nudge":554}}
- label "label" {"y":{"reference":522,"nudge":570}}
- label "label" {"y":{"reference":579,"nudge":627}}
- label "label" {"y":{"reference":595,"nudge":643}}
- text "Aa" {"y":{"reference":127,"nudge":175}}
- text "Aa" {"y":{"reference":127,"nudge":175}}
- text "Aa" {"y":{"reference":127,"nudge":175}}
- text "Aa" {"y":{"reference":127,"nudge":175}}
- text "Aa" {"y":{"reference":127,"nudge":175}}
- input "Light" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"left":{"reference":-475,"nudge":-585}}
- text "Light" {"y":{"reference":192,"nudge":240}}
- input "Dark" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"left":{"reference":-475,"nudge":-585}}
- text "Dark" {"y":{"reference":192,"nudge":240}}
- input "System" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"left":{"reference":-475,"nudge":-585}}
- text "System settings" {"y":{"reference":192,"nudge":240}}
- text "Enterprise only" {"y":{"reference":108,"nudge":156}}
- input "Salesfarce" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"color":{"reference":"rgb(0, 0, 0)","nudge":"rgb(84, 84, 84)"},"left":{"reference":-475,"nudge":-585}}
- text "Salesfarce" {"y":{"reference":192,"nudge":240}}
- heading "Interface" {"y":{"reference":238,"nudge":286}}
- text "Select your language and adjust the size" {"y":{"reference":262,"nudge":310}}
- text "Language" {"y":{"reference":298,"nudge":346}}
- text "English" {"y":{"reference":324,"nudge":372}}
- text "Scale" {"y":{"reference":364,"nudge":412}}
- text "Default · 100%" {"y":{"reference":390,"nudge":438}}
- heading "Navigation" {"y":{"reference":446,"nudge":494}}
- text "Choose where records open by default. So" {"y":{"reference":470,"nudge":518}}
- text "Side panel" {"y":{"reference":523,"nudge":571}}
- text "Open records alongside the current page" {"y":{"reference":547,"nudge":595}}
- input "SIDE_PANEL" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"y":{"reference":542,"nudge":590}}
- text "Full page" {"y":{"reference":596,"nudge":644}}
- text "Open records on a dedicated page" {"y":{"reference":620,"nudge":668}}
- input "RECORD_PAGE" {"fontSize":{"reference":"13.3333px","nudge":"13px"},"y":{"reference":615,"nudge":663}}
- heading "Formats" {"y":{"reference":684,"nudge":732}}
- text "Configure date, time, number, timezone, " {"y":{"reference":708,"nudge":756}}
- text "Time zone" {"y":{"reference":744,"nudge":792}}
- text "System settings · (GMT+07:00) Indochina " {"y":{"reference":770,"nudge":818}}
- text "Date format" {"y":{"reference":810,"nudge":858}}
- text "System settings · Mar 12, 2024" {"y":{"reference":836,"nudge":884}}
- text "Time format" {"y":{"reference":876,"nudge":924}}
- text "System settings · 4:30 PM" {"y":{"reference":902,"nudge":950}}
- text "Number format" {"y":{"reference":942,"nudge":990}}
- text "System settings · 1,234.56" {"y":{"reference":968,"nudge":1016}}
- text "Calendar start day" {"y":{"reference":1008,"nudge":1056}}

