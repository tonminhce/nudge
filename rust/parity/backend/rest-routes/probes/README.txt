generated 2026-12-03 from the read-only reference at 127.0.0.1:3001 (Host ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001) and the port at 127.0.0.1:3000.
auth-census-probe.txt/json   GET+HEAD status for each of the 37 port-only /auth paths on the reference
auth-graphql-roots.txt      reference /metadata read-root probes plus the negative control
auth-mutation-roots.txt     reference /metadata mutation existence probes (invalid-by-construction args)
auth-census-extra.txt       validatePasswordResetToken / acceptWorkspaceInvitation / port /metadata presence
auth-consumers.txt          literal-path grep of rust/crates, rust/tools, rust/parity per path
