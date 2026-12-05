#!/usr/bin/env python3
"""Apply or undo one named mutation of the public/auth root-name split in `metadata/api/handlers.rs`.

The pin `the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them` asserts a set
membership in both directions, so it is only non-vacuous if a name added back to the public list
turns it red (the two OTP/recovery roots are guarded on the reference) and a name taken out of the
list turns it red too (the four kept-public roots reach their resolver with no credential). Each
mutant edits only the `PUBLIC_AUTH_ROOT_FIELDS` literal, never the assertion, and carries the exact
panicked-from text the flipped leg must print so a green flip is read as a broken instrument.

The list items sit at a four-space indent while the pin repeats the same names at twelve spaces, so
every anchor carries the PRECEDING NEWLINE: `str.count` is substring matching, so a bare four-space
literal is also found inside the pin's twelve-space line and would edit the test instead of the list.
"""

import sys

HANDLERS = "crates/server/src/metadata/api/handlers.rs"
LIST_ITEM = "\n    %s,"
PIN = "the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them"

MUTANTS = {
    # Each pair keeps BOTH sides non-empty so `undo` can find what `apply` wrote: a mutant that
    # deletes a line would otherwise leave an empty string as its own reverse anchor.
    "re-add-otp-as-public": (
        LIST_ITEM % '"getAuthTokensFromSSOExchangeToken"',
        LIST_ITEM % '"getAuthTokensFromOTP"' + LIST_ITEM % '"getAuthTokensFromSSOExchangeToken"',
        "answers an unauthenticated caller with",
    ),
    "re-add-recovery-code-as-public": (
        LIST_ITEM % "RENEW_TOKEN_FIELD",
        LIST_ITEM % '"getAuthTokensFromTwoFactorAuthenticationRecoveryCode"'
        + LIST_ITEM % "RENEW_TOKEN_FIELD",
        "answers an unauthenticated caller with",
    ),
    "drop-sign-up-in-workspace-from-public": (
        LIST_ITEM % '"signUpInWorkspace"' + LIST_ITEM % "UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD",
        LIST_ITEM % "UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD",
        "reaches its resolver on the reference without any credential",
    ),
    "drop-sso-authorization-url-from-public": (
        LIST_ITEM % '"getAuthorizationUrlForSSO"' + LIST_ITEM % "GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD",
        LIST_ITEM % "GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD",
        "reaches its resolver on the reference without any credential",
    ),
}


def main():
    mode = sys.argv[1]
    root = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust/"
    if mode == "names":
        print(" ".join(sorted(MUTANTS)))
        return 0
    names = sys.argv[2:] or sorted(MUTANTS)

    for name in names:
        old, new, want = MUTANTS[name]
        text = open(root + HANDLERS).read()
        if mode == "anchors":
            hits = text.count(old)
            print("ANCHOR %s hits=%d want=%s" % (name, hits, want))
            if hits != 1:
                return 3
            continue
        if mode == "want":
            print("WANT %s %s" % (name, want))
            continue
        source, target = (old, new) if mode == "apply" else (new, old)
        hits = text.count(source)
        if hits != 1:
            print("ANCHOR_HITS=%d for %s" % (hits, name))
            return 3
        open(root + HANDLERS, "w").write(text.replace(source, target, 1))
        print("%s %s" % (mode.upper(), name))
    return 0


if __name__ == "__main__":
    sys.exit(main())
