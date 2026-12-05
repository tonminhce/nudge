#!/usr/bin/env python3
"""Workflow-tier lane: flip legs for the INVALID_STEP_TYPE carrier.

Each leg mutates ONE product literal, runs the pins that literal feeds, and restores the file from a byte
copy taken before the flip (the carrier work is uncommitted, so HEAD is not the baseline). A leg prints the
pin's own verdict line next to the exit code: rc=101 with a `test result:` line naming the FAILED pin is a
bite; rc=101 without one is a compile error.
"""

import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path("/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/workflow-tier")
RUST = REPO / "rust"
SRC = RUST / "crates/server/src/workflow"

ERROR_RS = SRC / "actions/error.rs"
MACHINE_RS = SRC / "runner/machine.rs"
EXEC_RS = SRC / "actions/exec.rs"
ACTION_TYPE_RS = SRC / "actions/action_type.rs"
LIVE_RS = SRC / "actions/live.rs"

ENV_KEYS = [
    "NUDGE_TEST_DATABASE_URL",
    "TEST_REDIS_URL",
    "TEST_METADATA_REDIS_URL",
    "NUDGE_REQUIRE_REDIS_TESTS",
]

FLIPS = [
    (
        "fc1-code-class",
        ERROR_RS,
        """    pub fn is_user_facing(self) -> bool {
        USER_FACING_WORKFLOW_STEP_EXECUTOR_ERROR_CODES.contains(&self)
    }""",
        """    pub fn is_user_facing(self) -> bool {
        matches!(self, Self::InvalidStepInput | Self::StepNotFound | Self::Forbidden)
    }""",
        "workflow::runner::tests::the_carried_code live_step_db_tests::a_live_mcp_tool_step_refuses",
    ),
    (
        "fc2-persist-code",
        MACHINE_RS,
        """fn insert_optional_error(patch: &mut Map<String, Value>, error: &Option<String>) {
    if let Some(error) = error {
        patch.insert(String::from("error"), Value::String(error.clone()));
    }
}""",
        """fn insert_optional_error(patch: &mut Map<String, Value>, error: &Option<String>) {
    if let Some(error) = error {
        patch.insert(String::from("error"), Value::String(error.clone()));
        patch.insert(String::from("code"), Value::String(String::from("INVALID_STEP_TYPE")));
    }
}""",
        "workflow::runner::tests::a_refused_frame live_step_db_tests::a_live_step_of_an_unknown_type",
    ),
    (
        "fc3-unknown-wording",
        EXEC_RS,
        'pub const STEP_EXECUTOR_NOT_FOUND_MESSAGE: &str =\n    "Workflow step executor not found for step type \'{type}\'";',
        'pub const STEP_EXECUTOR_NOT_FOUND_MESSAGE: &str = "Step has no action type";',
        "live_step_db_tests::a_live_step_of_an_unknown_type",
    ),
    (
        "fc4-absent-type-text",
        ACTION_TYPE_RS,
        '        None => String::from("undefined"),',
        '        None => String::new(),',
        "live_step_db_tests::a_live_step_without_an_action_type",
    ),
    (
        "fc5-refusal-drops-code",
        LIVE_RS,
        """            Ok(false) => Some(ActionOutput::refused(
                action_type_not_enabled_message(kind),
                WorkflowStepExecutorErrorCode::InvalidStepType,
            )),""",
        """            Ok(false) => Some(ActionOutput::user_failure(action_type_not_enabled_message(
                kind,
            ))),""",
        "live_step_db_tests::a_live_mcp_tool_step_refuses live_step_db_tests::a_live_send_chat_step_refuses workflow::runner::tests::the_carried_code",
    ),
]


def run(cmd, cap=900):
    return subprocess.run(cmd, shell=True, cwd=RUST, capture_output=True, text=True, timeout=cap)


def pgrep(pattern):
    out = run("pgrep -f '%s' | wc -l | tr -d ' '" % pattern, 30)
    return out.stdout.strip() or "?"


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "full"
    names = {flip[0] for flip in FLIPS}
    if mode not in ("full", "anchors") and mode not in names:
        print("BAD_FLAG=%s accepted=anchors|full|%s" % (mode, "|".join(sorted(names))))
        return 2
    if mode == "anchors":
        for name, path, old, new, filters in FLIPS:
            hits = path.read_text().count(old) if path.exists() else -1
            print("FLIP=%s ANCHOR_HITS=%d LEGS=%d" % (name, hits, len(filters.split())))
        return 0
    flips = FLIPS if mode == "full" else [flip for flip in FLIPS if flip[0] == mode]

    sys.path.insert(0, str(REPO / "rust/tools"))    # Both helpers print without a trailing newline, so the probe labels each value: an unnamed
    # two-line read here is unsatisfiable and would abort a healthy environment forever.
    probe = 'cd "%s" && . ./pg-shared.sh && echo "DB=$(nudge_pg_url nudge_ui_parity)" && echo "REDIS=$(nudge_redis_url_live)"' % (REPO / "rust/tools")
    env_probe = run("bash -c '%s'" % probe, 60)
    db_url = ""
    redis_url = ""
    for line in env_probe.stdout.splitlines():
        if line.startswith("DB="):
            db_url = line[3:].strip()
        elif line.startswith("REDIS="):
            redis_url = line[6:].strip()
    if not db_url.startswith("postgres://") or not redis_url.startswith("redis://"):
        print("ENV_FAIL DB=%s REDIS=%s STDERR=%s" % (db_url, redis_url, env_probe.stderr.strip()[:200]))
        return 3
    print("ENV_OK DB=%s REDIS=%s" % (db_url, redis_url))
    lines = [db_url, redis_url]

    import os

    os.environ["NUDGE_TEST_DATABASE_URL"] = lines[0]
    os.environ["TEST_REDIS_URL"] = lines[1]
    os.environ["TEST_METADATA_REDIS_URL"] = lines[1]
    os.environ["NUDGE_REQUIRE_REDIS_TESTS"] = "1"
    os.environ["CARGO_TARGET_DIR"] = "/tmp/nudge-target-workflow-tier"

    print("GATE_HARNESS=%s GATE_BATCH=%s FLIP_DRIVER=%s" % (pgrep("test-workspac[e].sh"), pgrep("gate-batc[h].sh"), pgrep("flip-pin-leg[s].sh")))

    for name, path, old, new, filters in flips:
        pre = path.with_suffix(path.suffix + ".carrier-pre")
        before = path.read_bytes()
        shutil.copyfile(path, pre)
        text = before.decode()
        if text.count(old) != 1:
            print("FLIP=%s ANCHOR=%s HITS=%d" % (name, "MISSING" if old not in text else "AMBIGUOUS", text.count(old)))
            path.write_bytes(before)
            pre.unlink(missing_ok=True)
            continue
        path.write_text(text.replace(old, new))
        landed = path.read_bytes() != before
        print("FLIP=%s LANDED=%s FILE=%s" % (name, landed, path.name))
        if not landed:
            path.write_bytes(before)
            pre.unlink(missing_ok=True)
            print("  RESTORE_RISK=flip did not change bytes")
            continue

        for filt in filters.split():
            proc = run("cargo test -j 1 -p nudge-server --lib '%s' 2>&1" % filt, 900)
            out = proc.stdout + proc.stderr
            with open("/tmp/wf-carrier-flip-%s-%s.log" % (name, filt.replace(":", "_")[-40:]), "w") as handle:
                handle.write(out)
            result = [line for line in out.splitlines() if line.startswith("test result:")]
            failed = [line for line in out.splitlines() if " ... FAILED" in line]
            errors = [line for line in out.splitlines() if line.startswith("error")]
            print("  LEG=%s RC=%d RESULT=%s FAILED=%d" % (filt, proc.returncode, (result[-1] if result else "absent"), len(failed)))
            for line in failed[:4]:
                print("    %s" % line)
            for line in errors[:3]:
                print("    %s" % line)

        path.write_bytes(before)
        restored = path.read_bytes() == before
        pre.unlink(missing_ok=True)
        print("  RESTORED=%s CKSUM=%s" % (restored, sum(path.read_bytes())))

    dirty = run("git -C %s status --porcelain | wc -l | tr -d ' '" % REPO, 30).stdout.strip()
    print("DIRTY_AFTER=%s" % dirty)
    return 0


if __name__ == "__main__":
    sys.exit(main())
