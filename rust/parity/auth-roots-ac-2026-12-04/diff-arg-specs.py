#!/usr/bin/env python3
"""Diff the port's declared argument contract for the stubbed auth roots against the reference.

Usage: diff-arg-specs.py <selection.rs> <reference-Query.txt> <reference-Mutation.txt>

`ARG_SPECS` in `metadata/api/selection.rs` is the table the metadata plane validates arguments
against, so a root whose entry already matches the reference needs only a resolver body, while a root
whose entry differs needs the table corrected too. `MATCH_ARGS` counts the roots where the argument
names, rendered types and required flags agree in declared order; divergences print both sides.
"""

import re
import sys

NAMES = """checkUserExists validatePasswordResetToken findWorkspaceInvitations
twoFactorAuthenticationBackupCodeStatus signUp emailPasswordResetLink verifyEmailAndGetLoginToken
resendEmailVerificationToken updatePasswordViaResetToken sendInvitations signUpInWorkspace
deleteWorkspaceInvitation resendWorkspaceInvitation createApiKey revokeApiKey generateApiKeyToken
renewToken generateTwoFactorAuthenticationBackupCodes deleteTwoFactorAuthenticationMethod
initiateOTPProvisioning initiateOTPProvisioningForAuthenticatedUser
generateTwoFactorAuthenticationRecoveryCode
getAuthTokensFromTwoFactorAuthenticationRecoveryCode getAuthTokensFromOTP
verifyTwoFactorAuthenticationMethodForAuthenticatedUser getAuthTokensFromSSOExchangeToken
impersonate stopImpersonation activateWorkspace""".split()
def parse_specs(path):
    source = open(path).read()
    start = source.index("const ARG_SPECS: &[ArgSet] = &[")
    block = source[start:source.index("\n];", start)]
    specs = {}
    for name, body in re.findall(r'\(\s*"([A-Za-z0-9_]+)",\s*&\[(.*?)\]\s*,?\s*\),', block, re.S):
        arguments = []
        for argument in re.findall(
            r'\(\s*"([A-Za-z0-9_]+)",\s*"([^"]+)",\s*(true|false),\s*"([^"]*)"\s*\)', body
        ):
            arguments.append(argument)
        specs[name] = arguments
    return specs


def parse_reference(paths):
    signatures = {}
    for path in paths:
        for line in open(path):
            if not line.startswith("SIGNATURE "):
                continue
            body = line[len("SIGNATURE "):].rstrip("\n")
            if " ABSENT" in body:
                continue
            name = body.split("(", 1)[0]
            arguments = body.split("(", 1)[1].rsplit("):", 1)
            rendered = []
            for argument in split_arguments(arguments[0]):
                if not argument.strip():
                    continue
                label = argument.split(":", 1)[0].strip()
                type_text = argument.split(":", 1)[1].split("=", 1)[0].strip()
                required = type_text.endswith("!")
                default = argument.split("=", 1)[1].strip() if "=" in argument else ""
                rendered.append((label, type_text, "true" if required else "false", default))
            signatures[name] = (rendered, arguments[1].strip())
    return signatures


def split_arguments(text):
    parts = []
    depth = 0
    current = ""
    for char in text:
        if char in "[(":
            depth += 1
        elif char in "])":
            depth -= 1
        if char == "," and depth == 0:
            parts.append(current)
            current = ""
        else:
            current += char
    parts.append(current)
    return parts


def normalise(arguments):
    # the fourth ARG_SPECS field is a kind marker (`I:Type`, `E:Type`) or a declared default, so the
    # comparison uses name, rendered type and requiredness and prints the marker separately
    return [(name, type_text.strip(), required) for name, type_text, required, _ in arguments]


def main():
    specs = parse_specs(sys.argv[1])
    references = parse_reference(sys.argv[2:])
    agreed = 0
    scored = 0
    for name in NAMES:
        reference = references.get(name)
        if reference is None:
            print("ARGS %s NO_REFERENCE_SIGNATURE" % name)
            continue
        scored += 1
        port = normalise(specs.get(name, []))
        expected = normalise(reference[0])
        if port == expected:
            agreed += 1
            continue
        print("ARGS %s DIFFERS return_reference=%s" % (name, reference[1]))
        print("  reference=%s" % expected)
        print("  port     =%s" % port)
        missing = [item for item in expected if item[:3] not in port]
        extra = [item for item in port if item[:3] not in expected]
        print("  missing_from_port=%s extra_on_port=%s" % (
            [item[0] for item in missing], [item[0] for item in extra]))
        print("  port_markers=%s" % [item[3] for item in specs.get(name, [])])
    print("MATCH_ARGS=%d/%d roots_missing_arg_spec=%d" % (
        agreed, scored, len([name for name in NAMES if name not in specs])))
    return 0


if __name__ == "__main__":
    sys.exit(main())
