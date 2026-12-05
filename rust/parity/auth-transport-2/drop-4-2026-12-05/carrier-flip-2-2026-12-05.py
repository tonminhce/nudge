#!/usr/bin/env python3
"""Prove each metadata carrier arm is the literal the nine carrier pins actually grep.

v1 (carrier-flip-2026-12-05.sh) filtered on `flow_is_routed_on_the_metadata_plane_only`, which misses
the plural pins `the_api_key_flows_are_routed_...` (auth/routes.rs:350) and
`the_backup_code_status_and_method_delete_flows_are_routed_...` (auth/two_factor.rs:2117), and it
flipped `super::roles::dispatch` - a rename that cannot compile, so the leg would have reported a
compile error as a verdict. This version filters on `routed_on_the_metadata_plane_only` (9 pins) and
every flip keeps the crate building: an arm KEY string is renamed, or a trivially-true guard is added,
so exactly the pin grepping that literal goes red.

handlers.rs belongs to the meta-converge lane. It is copied to bytes, edited inside this run, restored
after every leg, and never committed; the run ends by proving the tree matches HEAD again.

Read-and-restore only outside this lane's files. Usage: python3 carrier-flip-2-2026-12-05.py
"""
import os
import subprocess
import sys

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
HAND = os.path.join(WT, "rust/crates/server/src/metadata/api/handlers.rs")
REL = "rust/crates/server/src/metadata/api/handlers.rs"
LOG = os.path.join(WT, "rust/parity/auth-transport-2/drop-4-2026-12-05/carrier-flip-2-2026-12-05.log")
FILTER = "routed_on_the_metadata_plane_only"
ENV = dict(os.environ, CARGO_TARGET_DIR="/tmp/nudge-target-auth-transport", CARGO_BUILD_JOBS="2")
TARGET = "/tmp/nudge-target-auth-transport"


def target_busy():
    lock = os.path.join(TARGET, ".lock")
    if not os.path.exists(lock):
        return False
    holders = subprocess.run(["lsof", lock], capture_output=True, text=True).stdout.splitlines()
    return len([l for l in holders[1:] if l.strip()]) > 0


def gate_harness_alive():
    """True while a canonical gate or its test-workspace harness is running on this machine."""
    for pattern in ("test-workspac[e].sh", "gate-batc[h].sh"):
        if subprocess.run(["pgrep", "-f", pattern], capture_output=True, text=True).stdout.strip():
            return True
    return False

# (label, anchor, replacement, pin expected to go red)
FLIPS = [
    ("api-keys", '"createApiKey" if !ctx.is_query => create_api_key_root(ctx).await,',
     '"createApiKeyRetired" if !ctx.is_query => create_api_key_root(ctx).await,',
     "the_api_key_flows_are_routed_on_the_metadata_plane_only"),
    ("api-key-token", '"generateApiKeyToken" if !ctx.is_query => generate_api_key_token_root(ctx).await,',
     '"generateApiKeyTokenRetired" if !ctx.is_query => generate_api_key_token_root(ctx).await,',
     "the_api_key_flows_are_routed_on_the_metadata_plane_only"),
    ("api-key-revoke", '"revokeApiKey" if !ctx.is_query => revoke_api_key_root(ctx).await,',
     '"revokeApiKeyRetired" if !ctx.is_query => revoke_api_key_root(ctx).await,',
     "the_api_key_flows_are_routed_on_the_metadata_plane_only"),
    ("delete-invitation",
     '"deleteWorkspaceInvitation" if !ctx.is_query => delete_workspace_invitation_root(ctx).await,',
     '"deleteWorkspaceInvitationRetired" if !ctx.is_query => delete_workspace_invitation_root(ctx).await,',
     "the_delete_invitation_flow_is_routed_on_the_metadata_plane_only"),
    ("backup-code-status", '"twoFactorAuthenticationBackupCodeStatus" if ctx.is_query =>',
     '"twoFactorAuthenticationBackupCodeStatusRetired" if ctx.is_query =>',
     "the_backup_code_status_and_method_delete_flows_are_routed_on_the_metadata_plane_only"),
    ("delete-tfa-method", '"deleteTwoFactorAuthenticationMethod" if !ctx.is_query =>',
     '"deleteTwoFactorAuthenticationMethodRetired" if !ctx.is_query =>',
     "the_backup_code_status_and_method_delete_flows_are_routed_on_the_metadata_plane_only"),
    ("provision-user", '"initiateOTPProvisioningForAuthenticatedUser" if !ctx.is_query =>',
     '"initiateOTPProvisioningForAuthenticatedUserRetired" if !ctx.is_query =>',
     "the_authenticated_provisioning_flow_is_routed_on_the_metadata_plane_only"),
    ("current-user", '"currentUser" if ctx.is_query => current_user(ctx).await,',
     '"currentUserRetired" if ctx.is_query => current_user(ctx).await,',
     "the_current_user_flow_is_routed_on_the_metadata_plane_only"),
    ("resend-invitation",
     '"resendWorkspaceInvitation" if !ctx.is_query => resend_workspace_invitation_root(ctx).await,',
     '"resendWorkspaceInvitationRetired" if !ctx.is_query => resend_workspace_invitation_root(ctx).await,',
     "the_resend_invitation_flow_is_routed_on_the_metadata_plane_only"),
    ("roles-root", '"getRoles"', '"getRolesRetired"',
     "the_roles_flow_is_routed_on_the_metadata_plane_only"),
    ("login-token-arm", "GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD =>",
     "GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD if true =>",
     "the_credentials_to_login_token_flow_is_routed_on_the_metadata_plane_only"),
]


def git(*args):
    return subprocess.run(["git", "-C", WT] + list(args), capture_output=True, text=True).stdout.strip()


def run(label, lines):
    proc = subprocess.run(["cargo", "test", "-p", "nudge-server", "--lib", "--", FILTER],
                          cwd=os.path.join(WT, "rust"), env=ENV, capture_output=True, text=True)
    out = proc.stdout + proc.stderr
    results = [l for l in out.splitlines() if l.startswith("test result:")]
    failed = [l.strip() for l in out.splitlines() if l.endswith("... FAILED")]
    errors = [l for l in out.splitlines() if l.startswith("error")][:3]
    lines.append("== %s rc=%d result=%s failed=%d" %
                 (label, proc.returncode, results[-1] if results else "NO_TEST_RESULT_LINE", len(failed)))
    for f in failed:
        lines.append("   FAILED_PIN %s" % f)
    for e in errors:
        lines.append("   COMPILE %s" % e)
    print("%-26s rc=%-4d failed=%d %s" % (label, proc.returncode, len(failed),
                                          "RESULT_LINE=absent" if not results else ""), flush=True)
    return proc.returncode, failed, bool(results)


def main():
    # A canonical gate's harness owns the machine's headroom, so no new cargo build starts while one is
    # alive. Fleet size is recorded so a refusal is readable afterwards.
    busy = subprocess.run(["pgrep", "-x", "cargo"], capture_output=True, text=True).stdout.strip()
    rustc = subprocess.run(["pgrep", "-x", "rustc"], capture_output=True, text=True).stdout.strip()
    print("NOTE_FLEET cargo=%d rustc=%d" % (len(busy.split()), len(rustc.split())))
    if gate_harness_alive():
        print("GATE_HARNESS_ALIVE - a canonical gate leg is running, not starting")
        return 1
    if target_busy():
        print("TARGET_BUSY - another build holds %s/.lock" % TARGET)
        return 1
    if git("rev-parse", "HEAD:" + REL) != git("hash-object", HAND):
        print("DIRTY_HANDLERS - restore the tree before flipping")
        return 1
    original = open(HAND).read()
    lines = []

    rc, failed, had_result = run("BASELINE", lines)
    if rc != 0 or len(failed) != 0 or not had_result:
        lines.append("ABORT baseline is not green, no verdict can be read from this run")
        write(lines)
        return 1

    verdicts = []
    for label, anchor, repl, expected in FLIPS:
        if original.count(anchor) != 1:
            lines.append("FLIP_APPLY_FAILED %s anchor count=%d" % (label, original.count(anchor)))
            write(lines)
            restore(HAND, original)
            return 1
        open(HAND, "w").write(original.replace(anchor, repl))
        rc, failed, had_result = run("FLIP_" + label, lines)
        names = [f.split("::")[-1].split(" ...")[0] for f in failed]
        if not had_result:
            state = "COMPILE_ERROR_NOT_A_VERDICT"
        elif expected in names and len(names) == 1:
            state = "BITES_EXPECTED_PIN"
        elif names:
            state = "RED_WITH_OTHER_PINS:" + ",".join(names)
        else:
            state = "DOES_NOT_BITE"
        verdicts.append((label, rc, state))
        lines.append("VERDICT %s rc=%d %s" % (label, rc, state))
        restore(HAND, original)
        lines.append("RESTORE_%s cmp=byte_identical" % label
                     if open(HAND).read() == original else "RESTORE_%s cmp=DIFFERS" % label)

    run("RESTORED_AFTER_ALL", lines)
    dirty = git("status", "--short", "-uno", "--", "rust/crates/server/src")
    lines.append("FLIP_DONE handlers_dirty=%d src_dirty_lines=%d" %
                 (len([l for l in git("status", "--short", "-uno", "--", REL).splitlines() if l]),
                  len([l for l in dirty.splitlines() if l])))
    write(lines)
    print("\n=== flip verdicts")
    for label, rc, state in verdicts:
        print("  %-20s rc=%-4d %s" % (label, rc, state))
    return 0


def restore(path, text):
    open(path, "w").write(text)


def write(lines):
    with open(LOG, "w") as fh:
        fh.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    sys.exit(main())
