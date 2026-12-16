"""Cross-language golden vectors for authorization records (4A-4).

This validator is intentionally independent from the Rust implementation: it
reads the same TOML record fixtures and case/expected JSON files under
tests/fixtures/authorization_golden and reimplements the record validation,
priority ordering and final-binding predicate in Python.
"""

from __future__ import annotations

import datetime as dt
import hashlib
import json
import os
import re
import tempfile
import tomllib
from unittest import mock
import unicodedata
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent / "fixtures" / "authorization_golden"

AUTHORIZED_SLOTS = [
    "R0_CONTROLLER",
    "R2_ARCHITECT",
    "R3_PRIMARY_DEVELOPER",
    "R4_SECONDARY_DEVELOPER",
    "R7_SCIENTIFIC_ANALYST",
    "R8_INDEPENDENT_REVIEWER",
]
KNOWN_SLOTS = [
    "R0_CONTROLLER",
    "R1_SENIOR_PLANNER",
    "R2_ARCHITECT",
    "R3_PRIMARY_DEVELOPER",
    "R4_SECONDARY_DEVELOPER",
    "R5_UTILITY_WORKER",
    "R6_ADVANCED_DEVELOPER",
    "R7_SCIENTIFIC_ANALYST",
    "R8_INDEPENDENT_REVIEWER",
    "R9_FINAL_AUDITOR",
    "R10_VALIDATOR",
]
MANDATED_EFFORT = {
    "R0_CONTROLLER": "medium",
    "R2_ARCHITECT": "high",
    "R7_SCIENTIFIC_ANALYST": "high",
    "R8_INDEPENDENT_REVIEWER": "high",
}
RECORD_KEYS = {
    "schema",
    "version",
    "id",
    "issuer",
    "review_ref",
    "issued_at",
    "not_before",
    "expires_at",
    "project_id",
    "worktree_id",
    "profile_fingerprint",
    "policy_fingerprint",
    "constraints_fingerprint",
    "roles",
    "reason",
}
HEX64 = re.compile(r"^[0-9a-f]{64}\Z")
ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]{7,63}\Z")
ISSUER_RE = re.compile(r"^[A-Za-z0-9._:@-]{1,128}\Z")
REVIEW_RE = re.compile(r"^[A-Za-z0-9._/-]{7,64}\Z")
TIMESTAMP_RE = re.compile(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z\Z")

PRIORITY = {
    "AUTHORIZATION_RECORD_INVALID": 1,
    "ROLE_NOT_AUTHORIZED": 1,
    "ROLE_UNKNOWN": 1,
    "AUTHORIZATION_RECORD_DUPLICATE": 2,
    "AUTHORIZATION_RECORD_AMBIGUOUS": 3,
    "AUTHORIZATION_RECORD_REVOKED": 4,
    "AUTHORIZATION_RECORD_NOT_YET_VALID": 5,
    "AUTHORIZATION_RECORD_EXPIRED": 6,
    "AUTHORIZATION_RECORD_MISMATCH": 7,
    "PROFILE_NOT_AUTHORIZED": 100,
}


def profile_fingerprint(text: str) -> str:
    document = tomllib.loads(text)
    document.pop("description", None)
    canonical = json.dumps(
        document,
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
    ).encode()
    framed = (
        b"agyflow/profile/v1\0"
        + len(canonical).to_bytes(8, "big")
        + canonical
    )
    return hashlib.sha256(framed).hexdigest()


def worktree_id(root: bytes) -> str:
    return hashlib.sha256(b"agy-collab/worktree/v1\0" + root).hexdigest()


def parse_timestamp(value: object) -> int | None:
    if not isinstance(value, str) or not TIMESTAMP_RE.match(value):
        return None
    try:
        parsed = dt.datetime.strptime(value, "%Y-%m-%dT%H:%M:%SZ").replace(
            tzinfo=dt.timezone.utc
        )
    except ValueError:
        return None
    return int(parsed.timestamp())


def reason_ok(value: object) -> bool:
    if not isinstance(value, str) or not (1 <= len(value) <= 500):
        return False
    if any(
        unicodedata.category(ch) == "Cc" or ch in ("\u2028", "\u2029")
        for ch in value
    ):
        return False
    if "-----BEGIN" in value:
        return False
    if "://" in value:
        for segment in value.split("://")[1:]:
            authority = re.split(r"\s", segment, maxsplit=1)[0]
            before_path = re.split(r"[/?#]", authority, maxsplit=1)[0]
            if "@" in before_path:
                userinfo, _host = before_path.rsplit("@", 1)
                if ":" in userinfo:
                    return False
    compact = (
        "".join(ch for ch in value if not ch.isspace() and ch not in "'\"")
        .lower()
    )
    for assignment in (
        "password=",
        "passwd=",
        "pwd=",
        "token=",
        "secret=",
        "api_key=",
        "apikey=",
        "api-key=",
        "access_key=",
        "accesskey=",
        "private_key=",
        "privatekey=",
        "credential=",
        "credentials=",
        "password:",
        "passwd:",
        "pwd:",
        "token:",
        "secret:",
        "api_key:",
        "apikey:",
        "api-key:",
        "access_key:",
        "accesskey:",
        "private_key:",
        "privatekey:",
        "credential:",
        "credentials:",
        "authorization:",
        "authorization=",
        "cookie=",
        "cookie:",
        "set-cookie=",
        "set-cookie:",
        "session=",
        "sessionid=",
        "sessionid:",
        "session_id=",
        "session_id:",
        "session_cookie=",
        "session_cookie:",
    ):
        if assignment in compact:
            return False
    if contains_basic_credential(value):
        return False
    for item in re.findall(r"[A-Za-z0-9_.-]+", value):
        if credential_token_like(item):
            return False
    return True


CREDENTIAL_PREFIXES = (
    "sk-",
    "sk_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "aiza",
    "ya29.",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "xoxr-",
    "akia",
    "bearer",
)


def is_base64url_char(ch: str) -> bool:
    return ch.isascii() and (ch.isalnum() or ch in "-_")


def contains_jwt_like(token: str) -> bool:
    for start in range(len(token)):
        if token.startswith("eyJ", start) and (
            start == 0 or not is_base64url_char(token[start - 1])
        ):
            index = start
            while index < len(token) and is_base64url_char(token[index]):
                index += 1
            if index == start or index >= len(token) or token[index] != ".":
                continue
            index += 1
            payload_start = index
            while index < len(token) and is_base64url_char(token[index]):
                index += 1
            if (
                index == payload_start
                or index >= len(token)
                or token[index] != "."
            ):
                continue
            index += 1
            signature_start = index
            while index < len(token) and is_base64url_char(token[index]):
                index += 1
            if index > signature_start:
                return True
    return False


def contains_basic_credential(value: str) -> bool:
    lower = value.lower()
    start = 0
    while True:
        pos = lower.find("basic", start)
        if pos == -1:
            return False
        before = value[pos - 1] if pos > 0 else ""
        after_index = pos + 5
        after = value[after_index] if after_index < len(value) else ""
        boundary_before = not (before.isascii() and before.isalnum())
        boundary_after = not (after.isascii() and after.isalnum())
        if boundary_before and boundary_after:
            index = after_index
            while index < len(value) and value[index] in " \t":
                index += 1
            if index > after_index:
                token_start = index
                while index < len(value) and (
                    (value[index].isascii() and value[index].isalnum())
                    or value[index] in "+/=-_"
                ):
                    index += 1
                token = value[token_start:index]
                looks_like_blob = len(token) >= 8 and (
                    any(ch in "=+/" or ch.isdigit() for ch in token)
                    or (
                        any(ch.isupper() for ch in token)
                        and any(ch.islower() for ch in token)
                    )
                )
                if looks_like_blob:
                    return True
        start = pos + 5


def credential_token_like(token: str) -> bool:
    lower = token.lower()
    for prefix in CREDENTIAL_PREFIXES:
        start = lower.find(prefix)
        while start != -1:
            if start == 0 or not (
                lower[start - 1].isascii() and lower[start - 1].isalnum()
            ):
                return True
            start = lower.find(prefix, start + 1)
    return contains_jwt_like(token)


def id_ok(value: object) -> bool:
    return (
        isinstance(value, str)
        and bool(ID_RE.match(value))
        and not credential_token_like(value)
    )


INT64_MIN = -(1 << 63)
INT64_MAX = (1 << 63) - 1


def toml_values_supported(root: object) -> bool:
    stack = [root]
    while stack:
        value = stack.pop()
        if isinstance(value, bool):
            continue
        if isinstance(value, int):
            if not (INT64_MIN <= value <= INT64_MAX):
                return False
        elif isinstance(value, list):
            stack.extend(value)
        elif isinstance(value, dict):
            stack.extend(value.values())
    return True


def parse_record(text: str, raw: bytes) -> tuple[dict | None, list[tuple[str, str, str]]]:
    """Returns (record, violations) where violations are (code, record_id, slot)."""
    try:
        root = tomllib.loads(text)
    except Exception:
        return None, [("AUTHORIZATION_RECORD_INVALID", "[REDACTED_ID]", "")]
    if not isinstance(root, dict) or not toml_values_supported(root):
        return None, [("AUTHORIZATION_RECORD_INVALID", "[REDACTED_ID]", "")]
    id_value = root.get("id")
    id_hint = id_value if id_ok(id_value) else ""
    base_id = id_hint or "[REDACTED_ID]"
    valid = True
    if any(key not in RECORD_KEYS for key in root):
        valid = False
    if root.get("schema") != "agyflow.profile-authorization":
        valid = False
    if type(root.get("version")) is not int or root.get("version") != 1:
        valid = False
    if not id_hint:
        valid = False
    if not isinstance(root.get("issuer"), str) or not ISSUER_RE.match(root["issuer"]):
        valid = False
    if not isinstance(root.get("review_ref"), str) or not REVIEW_RE.match(
        root["review_ref"]
    ):
        valid = False
    issued = parse_timestamp(root.get("issued_at"))
    not_before = parse_timestamp(root.get("not_before"))
    expires = parse_timestamp(root.get("expires_at"))
    if (
        issued is None
        or not_before is None
        or expires is None
        or not (issued <= not_before < expires)
        or expires > not_before + 90 * 86400
    ):
        valid = False
    if not isinstance(root.get("project_id"), str) or not HEX64.match(
        root["project_id"]
    ):
        valid = False
    worktree = root.get("worktree_id")
    if worktree is not None and (
        not isinstance(worktree, str) or not HEX64.match(worktree)
    ):
        valid = False
    for key in (
        "profile_fingerprint",
        "policy_fingerprint",
        "constraints_fingerprint",
    ):
        if not isinstance(root.get(key), str) or not HEX64.match(root[key]):
            valid = False
    if not reason_ok(root.get("reason")):
        valid = False
    roles = root.get("roles")
    parsed_roles: list[str] = []
    companions: list[tuple[str, str, str]] = []
    if not isinstance(roles, list) or not roles:
        valid = False
    else:
        seen: set[str] = set()
        for slot in roles:
            if not isinstance(slot, str):
                valid = False
            elif slot in AUTHORIZED_SLOTS:
                if slot in seen:
                    valid = False
                else:
                    seen.add(slot)
                    parsed_roles.append(slot)
            elif slot in KNOWN_SLOTS:
                valid = False
                companion = ("ROLE_NOT_AUTHORIZED", base_id, slot)
                if companion not in companions:
                    companions.append(companion)
            else:
                valid = False
                companion = ("ROLE_UNKNOWN", base_id, "[REDACTED_ROLE]")
                if companion not in companions:
                    companions.append(companion)
    if not valid or not id_hint:
        return None, [("AUTHORIZATION_RECORD_INVALID", base_id, "")] + companions
    return (
        {
            "id": id_hint,
            "not_before": not_before,
            "expires_at": expires,
            "expires_at_text": root["expires_at"],
            "project_id": root["project_id"],
            "worktree_id": worktree,
            "profile_fingerprint": root["profile_fingerprint"],
            "policy_fingerprint": root["policy_fingerprint"],
            "constraints_fingerprint": root["constraints_fingerprint"],
            "roles": parsed_roles,
            "sha256": hashlib.sha256(raw).hexdigest(),
        },
        [],
    )


def parse_revocations(text: str) -> tuple[set[str], bool]:
    try:
        root = tomllib.loads(text)
    except Exception:
        return set(), False
    if not isinstance(root, dict) or not toml_values_supported(root):
        return set(), False
    if any(key not in {"schema", "version", "revoked"} for key in root):
        return set(), False
    if (
        root.get("schema") != "agyflow.authorization-revocations"
        or type(root.get("version")) is not int
        or root.get("version") != 1
    ):
        return set(), False
    entries = root.get("revoked", [])
    if not isinstance(entries, list):
        return set(), False
    ids: set[str] = set()
    ok = True
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != {"id", "revoked_at", "reason"}:
            ok = False
            continue
        if not id_ok(entry.get("id")):
            ok = False
            continue
        if parse_timestamp(entry.get("revoked_at")) is None or not reason_ok(
            entry.get("reason")
        ):
            ok = False
        if entry["id"] in ids:
            ok = False
        ids.add(entry["id"])
    return (ids, True) if ok else (set(), False)


def path_has_symlink_component(path: Path) -> bool:
    absolute = Path(os.path.abspath(os.fspath(path)))
    current = Path(absolute.anchor or "/")
    for part in absolute.parts[1:]:
        current = current / part
        try:
            if current.is_symlink():
                return True
        except OSError:
            return False
    return False


def load_records(directory: Path) -> tuple[list[dict], set[str], list[tuple[str, str, str]], bool]:
    violations: list[tuple[str, str, str]] = []
    records: list[dict] = []
    revocations: set[str] = set()
    set_ok = True

    def add_violation(item: tuple[str, str, str]) -> None:
        if item not in violations:
            violations.append(item)
    if path_has_symlink_component(directory):
        return [], set(), [("AUTHORIZATION_RECORD_INVALID", "", "")], False
    try:
        entries = list(directory.iterdir())
    except FileNotFoundError:
        return records, revocations, violations, set_ok
    except OSError:
        return [], set(), [("AUTHORIZATION_RECORD_INVALID", "", "")], False
    for path in sorted(entries, key=lambda p: os.fsencode(p.name)):
        name_bytes = os.fsencode(path.name)
        if not name_bytes.endswith(b".toml"):
            continue
        is_revoked = name_bytes == b"revoked.toml"
        error_id = "revoked" if is_revoked else ""
        try:
            if path.is_symlink() or not path.is_file():
                set_ok = False
                add_violation(("AUTHORIZATION_RECORD_INVALID", error_id, ""))
                continue
            raw = path.read_bytes()
        except OSError:
            set_ok = False
            add_violation(("AUTHORIZATION_RECORD_INVALID", error_id, ""))
            continue
        if len(raw) > 16 * 1024:
            set_ok = False
            add_violation(("AUTHORIZATION_RECORD_INVALID", error_id, ""))
            continue
        if raw.startswith(b"\xef\xbb\xbf"):
            set_ok = False
            add_violation(("AUTHORIZATION_RECORD_INVALID", error_id, ""))
            continue
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            set_ok = False
            add_violation(("AUTHORIZATION_RECORD_INVALID", error_id, ""))
            continue
        if is_revoked:
            ids, ok = parse_revocations(text)
            if not ok:
                set_ok = False
                add_violation(("AUTHORIZATION_RECORD_INVALID", "revoked", ""))
                revocations = set()
            else:
                revocations = ids
            continue
        record, found = parse_record(text, raw)
        for item in found:
            add_violation(item)
        if record is None:
            set_ok = False
        else:
            records.append(record)
    counts: dict[str, int] = {}
    for record in records:
        counts[record["id"]] = counts.get(record["id"], 0) + 1
    for record_id in sorted(counts):
        if counts[record_id] > 1:
            set_ok = False
            add_violation(("AUTHORIZATION_RECORD_DUPLICATE", record_id, ""))
    unique_records = [
        record for record in records if counts[record["id"]] == 1
    ]
    return unique_records, revocations, violations, set_ok


def derived_validation_codes(case: dict) -> list[str]:
    """Independent check of the golden-vector M1/M2/M3/M7/M4/M5 rules Python
    can derive from the case's final roles."""
    roles = case["roles"]
    codes: list[str] = []
    controller = roles["R0_CONTROLLER"]
    if controller["agent"] != "agy":
        codes.append("CONTROLLER_EXCLUSIVITY_VIOLATION")
    if controller["fallbacks"]:
        codes.append("CONTROLLER_FALLBACK_FORBIDDEN")
    if roles["R7_SCIENTIFIC_ANALYST"]["fallbacks"]:
        codes.append("ESCALATION_FORBIDDEN")
    reviewer = roles["R8_INDEPENDENT_REVIEWER"]
    developer_agents = {
        roles["R3_PRIMARY_DEVELOPER"]["agent"],
        roles["R4_SECONDARY_DEVELOPER"]["agent"],
    }
    if reviewer["agent"] != "codex" or reviewer["agent"] in developer_agents:
        codes.append("REVIEWER_NOT_INDEPENDENT")
    for slot, effort in MANDATED_EFFORT.items():
        if roles[slot]["effort"] != effort:
            codes.append("EFFORT_CONSTRAINT_CONFLICT")
    seen_primary: set[tuple[str, str]] = set()
    for slot in AUTHORIZED_SLOTS:
        role = roles[slot]
        binding = (role["agent"], role["model"])
        if binding in seen_primary:
            codes.append("MODEL_DUPLICATE_BINDING")
        seen_primary.add(binding)
    for slot in AUTHORIZED_SLOTS:
        role = roles[slot]
        if (
            role["model"] in role["fallbacks"]
            or len(role["fallbacks"]) != len(set(role["fallbacks"]))
        ):
            codes.append("FALLBACK_DUPLICATE")
        if role["fallbacks"] != case["baseline"][slot]["fallbacks"]:
            codes.append("FALLBACK_UNAUTHORIZED")
        if case["model_cli"].get(role["model"]) != role["agent"]:
            codes.append("AGENT_CLI_MISMATCH")
    return codes


def evaluate(
    case: dict,
    records: list[dict],
    revocations: set[str],
    structural: list[tuple[str, str, str]],
    set_ok: bool,
) -> tuple[str, dict | None, list[str]]:
    now = parse_timestamp(case["now"])
    assert now is not None
    violations: list[tuple[int, str, str, str]] = []

    def add(code: str, record_id: str = "", slot: str = "") -> None:
        violations.append((PRIORITY.get(code, 0), record_id, slot, code))

    derived = derived_validation_codes(case)
    if derived != case.get("validation_codes", []):
        raise AssertionError(
            f"validation_codes mismatch: derived={derived} case={case.get('validation_codes')}"
        )
    for code in derived:
        add(code)
    for code, record_id, slot in structural:
        add(code, record_id, slot)
    active = []
    for record in records:
        if record["project_id"] != case["project_id"]:
            continue
        if record["id"] in revocations:
            add("AUTHORIZATION_RECORD_REVOKED", record["id"])
            continue
        if now < record["not_before"] - 60:
            add("AUTHORIZATION_RECORD_NOT_YET_VALID", record["id"])
            continue
        if now >= record["expires_at"] + 60:
            add("AUTHORIZATION_RECORD_EXPIRED", record["id"])
            continue
        core = (
            record["profile_fingerprint"] == case["profile_fingerprint"]
            and record["policy_fingerprint"] == case["policy_fingerprint"]
            and record["constraints_fingerprint"] == case["constraints_fingerprint"]
        )
        tree = record["worktree_id"] is None or record["worktree_id"] == case["worktree_id"]
        if not (core and tree):
            add("AUTHORIZATION_RECORD_MISMATCH", record["id"])
            continue
        active.append(record)
    overlapping: set[str] = set()
    for index, left in enumerate(active):
        for right in active[index + 1 :]:
            if set(left["roles"]) & set(right["roles"]):
                overlapping.add(left["id"])
                overlapping.add(right["id"])
    deviating = {
        slot
        for slot in AUTHORIZED_SLOTS
        if case["roles"][slot]["model"] != case["baseline"][slot]["primary"]
    }
    contributors = [
        record for record in active if set(record["roles"]) & deviating
    ]
    ambiguous = set(overlapping)
    if len(contributors) > 1:
        ambiguous.update(record["id"] for record in contributors)
    for record_id in sorted(ambiguous):
        add("AUTHORIZATION_RECORD_AMBIGUOUS", record_id)
    record_gate_ok = set_ok and not ambiguous
    contributor = None
    if record_gate_ok and len(contributors) == 1:
        record = contributors[0]
        contributor = {
            "id": record["id"],
            "sha256": record["sha256"],
            "expires_at": record["expires_at_text"],
            "roles": record["roles"],
        }
    all_slots_authorized = True
    for slot in AUTHORIZED_SLOTS:
        role = case["roles"][slot]
        baseline = case["baseline"][slot]
        binding_ok = (
            role["fallbacks"] == baseline["fallbacks"]
            and (
                slot not in MANDATED_EFFORT
                or role["effort"] == MANDATED_EFFORT[slot]
            )
            and case["model_cli"].get(role["model"]) == role["agent"]
        )
        covers = sum(1 for record in active if slot in record["roles"])
        if not binding_ok or (
            role["model"] != baseline["primary"] and covers != 1
        ):
            all_slots_authorized = False
    validation_pass = not derived
    authorized = validation_pass and record_gate_ok and all_slots_authorized
    if not authorized:
        add("PROFILE_NOT_AUTHORIZED")
    violations.sort(key=lambda item: (item[0], item[1], item[2], item[3]))
    codes = [item[3] for item in violations]
    return (
        "AUTHORIZED" if authorized else "NOT_AUTHORIZED",
        contributor,
        codes,
    )


class AuthorizationGoldenTests(unittest.TestCase):
    def test_golden_vectors_match_expected(self) -> None:
        cases = [
            "gv1-authorize-r3r4",
            "gv2-expired",
            "gv3-controller-m1",
            "gv4-invalid-role",
            "gv5a-overlap",
            "gv5b-split",
        ]
        for name in cases:
            with self.subTest(case=name):
                directory = ROOT / name
                case = json.loads((directory / "case.json").read_text())
                expected = json.loads((directory / "expected.json").read_text())
                profile_text = (directory / "profile.toml").read_text()
                self.assertEqual(
                    profile_fingerprint(profile_text),
                    case["profile_fingerprint"],
                )
                self.assertEqual(
                    profile_fingerprint(profile_text),
                    expected["profile_fingerprint"],
                )
                self.assertEqual(
                    worktree_id(b"/tmp/agyflow-golden-worktree"),
                    case["worktree_id"],
                )
                self.assertEqual(case["worktree_id"], expected["worktree_id"])
                records, revocations, structural, set_ok = load_records(
                    directory / "records"
                )
                authorization, contributor, codes = evaluate(
                    case, records, revocations, structural, set_ok
                )
                self.assertEqual(authorization, expected["authorization"])
                self.assertEqual(contributor, expected["authorization_record"])
                self.assertEqual(codes, expected["violation_codes"])

    def test_gv6_runtime_v2_part_is_explicitly_blocked(self) -> None:
        directory = ROOT / "gv6-toctou-runtime-v2"
        initial = (directory / "records_initial/record.toml").read_bytes()
        changed = (directory / "records_changed/record.toml").read_bytes()
        self.assertNotEqual(initial, changed)
        expected = json.loads((directory / "expected.json").read_text())
        self.assertEqual(expected["status"], "BLOCKED")
        self.assertEqual(
            expected["runtime_v2"]["record_bytes_changed"]["reason"],
            "EFFECTIVE_CONFIG_MISMATCH",
        )
        self.assertEqual(
            expected["runtime_v2"]["baseline_overlap_or_duplicate_added"][
                "reason"
            ],
            "ROUTE_UNAUTHORIZED",
        )
        gv1 = ROOT / "gv1-authorize-r3r4"
        case = json.loads((gv1 / "case.json").read_text())
        digests = []
        for name, raw in (
            ("records_initial", initial),
            ("records_changed", changed),
        ):
            records, revocations, structural, set_ok = load_records(directory / name)
            authorization, contributor, _codes = evaluate(
                case, records, revocations, structural, set_ok
            )
            self.assertEqual(authorization, "AUTHORIZED")
            self.assertIsNotNone(contributor)
            self.assertEqual(
                contributor["sha256"], hashlib.sha256(raw).hexdigest()
            )
            digests.append(contributor["sha256"])
        self.assertNotEqual(digests[0], digests[1])

        baseline_expected = expected["runtime_v2"]["baseline_overlap_or_duplicate_added"]
        baseline = json.loads((directory / baseline_expected["baseline_case"]).read_text())
        for key, expected_auth, codes_key in (
            ("records_initial", "AUTHORIZED", "expected_initial_codes"),
            ("records_overlap", "NOT_AUTHORIZED", "expected_overlap_codes"),
            ("records_duplicate", "NOT_AUTHORIZED", "expected_duplicate_codes"),
        ):
            relative = baseline_expected[key]
            records, revocations, structural, set_ok = load_records(directory / relative)
            authorization, contributor, codes = evaluate(
                baseline, records, revocations, structural, set_ok
            )
            self.assertEqual(authorization, expected_auth, key)
            self.assertIsNone(contributor, key)
            self.assertEqual(codes, baseline_expected[codes_key], key)

    def test_shared_toml_dialect_rejects_short_hex_escapes(self) -> None:
        text = (ROOT / "dialect_short_hex_escape.toml").read_text()
        record, violations = parse_record(text, text.encode())
        self.assertIsNone(record)
        self.assertEqual(violations[0][0], "AUTHORIZATION_RECORD_INVALID")

    def test_shared_toml_dialect_rejects_seconds_free_times(self) -> None:
        for name in (
            "dialect_seconds_free_time.toml",
            "dialect_seconds_60_time.toml",
        ):
            text = (ROOT / name).read_text()
            record, violations = parse_record(text, text.encode())
            self.assertIsNone(record, name)
            self.assertEqual(
                violations,
                [("AUTHORIZATION_RECORD_INVALID", "[REDACTED_ID]", "")],
                name,
            )
        self.assertEqual(
            tomllib.loads("x = { a = [\n  1,\n  2,\n] }\n"),
            {"x": {"a": [1, 2]}},
        )
        for name in ("dialect_year_zero_date.toml", "dialect_big_integer.toml"):
            text = (ROOT / name).read_text()
            record, violations = parse_record(text, text.encode())
            self.assertIsNone(record, name)
            self.assertEqual(
                violations,
                [("AUTHORIZATION_RECORD_INVALID", "[REDACTED_ID]", "")],
                name,
            )

    def test_malformed_file_diagnostics_are_coalesced(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            (directory / "a.toml").write_text("not = [valid\n")
            (directory / "b.toml").write_text("also = [invalid\n")
            _records, _revocations, structural, set_ok = load_records(directory)
            self.assertFalse(set_ok)
            self.assertEqual(
                structural, [("AUTHORIZATION_RECORD_INVALID", "[REDACTED_ID]", "")]
            )

    def test_distinct_structural_failures_are_not_coalesced(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            (directory / "a.toml").write_text("not = [valid\n")
            (directory / "revoked.toml").write_text("revoked = [\n")
            _records, _revocations, structural, set_ok = load_records(directory)
            self.assertFalse(set_ok)
            self.assertEqual(
                structural,
                [
                    ("AUTHORIZATION_RECORD_INVALID", "[REDACTED_ID]", ""),
                    ("AUTHORIZATION_RECORD_INVALID", "revoked", ""),
                ],
            )
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            (directory / "a.toml").write_bytes(b"\xff\xfe")
            (directory / "b.toml").write_text("also = [invalid\n")
            _records, _revocations, structural, set_ok = load_records(directory)
            self.assertFalse(set_ok)
            self.assertEqual(
                structural,
                [
                    ("AUTHORIZATION_RECORD_INVALID", "", ""),
                    ("AUTHORIZATION_RECORD_INVALID", "[REDACTED_ID]", ""),
                ],
            )

    def test_loader_handles_bad_directory_and_raw_filenames(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            not_dir = directory / "not-a-dir"
            not_dir.write_text("file")
            _records, _revocations, structural, set_ok = load_records(not_dir / "child")
            self.assertFalse(set_ok)
            self.assertEqual(
                structural, [("AUTHORIZATION_RECORD_INVALID", "", "")]
            )
            raw_dir = os.fsencode(directory)
            ignored = os.path.join(raw_dir, b"\xff.txt")
            fd = os.open(ignored, os.O_CREAT | os.O_WRONLY, 0o600)
            os.close(fd)
            invalid = os.path.join(raw_dir, b"\xff.toml")
            fd = os.open(invalid, os.O_CREAT | os.O_WRONLY, 0o600)
            os.write(fd, b"not = [valid\n")
            os.close(fd)
            _records, _revocations, structural, set_ok = load_records(directory)
            self.assertFalse(set_ok)
            self.assertEqual(
                structural, [("AUTHORIZATION_RECORD_INVALID", "[REDACTED_ID]", "")]
            )

    def test_shared_toml_dialect_rejects_inline_table_extensions(self) -> None:
        for name in (
            "dialect_multiline_inline_revoked.toml",
            "dialect_trailing_comma_revoked.toml",
        ):
            text = (ROOT / name).read_text()
            ids, ok = parse_revocations(text)
            self.assertFalse(ok, name)
            self.assertEqual(ids, set(), name)
            valid = (
                'schema = "agyflow.authorization-revocations"\nversion = 1\n\n'
                '[[revoked]]\nid = "auth-golden-gv1"\n'
                'revoked_at = "2026-12-10T00:00:00Z"\nreason = "golden fixture"\n'
            )
            _ids, valid_ok = parse_revocations(valid)
            self.assertTrue(valid_ok, name)

    def test_strict_toml_integer_and_regex_anchors(self) -> None:
        for version in ("true", "1.0"):
            text = (
                'schema = "agyflow.authorization-revocations"\n'
                f"version = {version}\n"
            )
            _ids, ok = parse_revocations(text)
            self.assertFalse(ok, version)
            record = (
                'schema = "agyflow.profile-authorization"\n'
                f"version = {version}\n"
            )
            parsed, _violations = parse_record(record, record.encode())
            self.assertIsNone(parsed, version)
        self.assertIsNone(ID_RE.match("auth-good-id\n"))
        self.assertIsNone(parse_timestamp("2026-12-15T00:00:0\u0660Z"))
        self.assertIsNone(parse_timestamp("0000-01-01T00:00:00Z"))
        duplicate_revocations = (
            'schema = "agyflow.authorization-revocations"\nversion = 1\n'
            '[[revoked]]\nid = "auth-golden-gv1"\nrevoked_at = "2026-12-10T00:00:00Z"\nreason = "a"\n'
            '[[revoked]]\nid = "auth-golden-gv1"\nrevoked_at = "2026-12-11T00:00:00Z"\nreason = "b"\n'
        )
        ids, ok = parse_revocations(duplicate_revocations)
        self.assertFalse(ok)
        self.assertEqual(ids, set())

    def test_credential_shaped_ids_are_rejected_and_redacted(self) -> None:
        base = (ROOT / "gv1-authorize-r3r4" / "records" / "record.toml").read_text()
        text = base.replace('id = "auth-golden-gv1"', 'id = "sk-live-record-id"')
        self.assertNotEqual(text, base)
        record, violations = parse_record(text, text.encode())
        self.assertIsNone(record)
        self.assertEqual(
            violations[0], ("AUTHORIZATION_RECORD_INVALID", "[REDACTED_ID]", "")
        )
        self.assertTrue(all("sk-live-record-id" not in part for item in violations for part in item))
        revocations = (
            'schema = "agyflow.authorization-revocations"\nversion = 1\n'
            '[[revoked]]\nid = "sk-live-record-id"\n'
            'revoked_at = "2026-12-10T00:00:00Z"\nreason = "golden fixture"\n'
        )
        ids, ok = parse_revocations(revocations)
        self.assertFalse(ok)
        self.assertEqual(ids, set())

    def test_multiple_unknown_roles_emit_one_companion(self) -> None:
        base = (ROOT / "gv1-authorize-r3r4" / "records" / "record.toml").read_text()
        text = base.replace(
            'roles = ["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"]',
            'roles = ["R3_PRIMARY_DEVELOPER", "unknown-one", "unknown-two"]',
        )
        self.assertNotEqual(text, base)
        record, violations = parse_record(text, text.encode())
        self.assertIsNone(record)
        unknown = [item for item in violations if item[0] == "ROLE_UNKNOWN"]
        self.assertEqual(len(unknown), 1, violations)

    def test_basic_text_and_ids_are_not_credentials(self) -> None:
        self.assertTrue(reason_ok("Basic smoke test completed"))
        self.assertTrue(id_ok("auth-basic-routing"))
        base = (ROOT / "gv1-authorize-r3r4" / "records" / "record.toml").read_text()
        ordinary = base.replace('id = "auth-golden-gv1"', 'id = "auth-basic-routing"')
        record, violations = parse_record(ordinary, ordinary.encode())
        self.assertIsNotNone(record, violations)
        self.assertEqual(violations, [])
        reason = base.replace(
            "golden fixture authorization", "Basic smoke test completed"
        )
        record, violations = parse_record(reason, reason.encode())
        self.assertIsNotNone(record, violations)
        revocations = (
            'schema = "agyflow.authorization-revocations"\nversion = 1\n'
            '[[revoked]]\nid = "auth-golden-gv1"\n'
            'revoked_at = "2026-12-10T00:00:00Z"\nreason = "Basic smoke test completed"\n'
        )
        _ids, ok = parse_revocations(revocations)
        self.assertTrue(ok)

    def test_reasons_reject_session_cookies_and_jwts(self) -> None:
        bad = (
            "Cookie: session=fixture-cookie",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
        )
        base = (ROOT / "gv1-authorize-r3r4" / "records" / "record.toml").read_text()
        revocation_base = (
            'schema = "agyflow.authorization-revocations"\nversion = 1\n'
            '[[revoked]]\nid = "auth-golden-gv1"\n'
            'revoked_at = "2026-12-10T00:00:00Z"\nreason = "{}"\n'
        )
        for value in bad:
            self.assertFalse(reason_ok(value), value)
            record, _violations = parse_record(
                base.replace("golden fixture authorization", value),
                base.encode(),
            )
            self.assertIsNone(record, value)
            _ids, ok = parse_revocations(revocation_base.format(value))
            self.assertFalse(ok, value)

    def test_loader_rejects_symlink_directory_and_read_errors(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            link = directory / "linked-records"
            link.symlink_to(
                ROOT / "gv1-authorize-r3r4" / "records", target_is_directory=True
            )
            _records, _revocations, structural, set_ok = load_records(link)
            self.assertFalse(set_ok)
            self.assertEqual(
                structural, [("AUTHORIZATION_RECORD_INVALID", "", "")]
            )
            (directory / "a.toml").write_text('schema = "wrong"\n')
            with mock.patch.object(
                Path, "read_bytes", side_effect=PermissionError("denied")
            ):
                _records, _revocations, structural, set_ok = load_records(directory)
            self.assertFalse(set_ok)
            self.assertEqual(
                structural, [("AUTHORIZATION_RECORD_INVALID", "", "")]
            )

    def test_deep_dotted_key_does_not_raise(self) -> None:
        dotted = ".".join(f"k{index}" for index in range(550))
        base = (ROOT / "gv1-authorize-r3r4" / "records" / "record.toml").read_text()
        text = base + dotted + " = 1\n"
        record, violations = parse_record(text, text.encode())
        self.assertIsNone(record)
        self.assertEqual(len(violations), 1, violations)
        self.assertEqual(violations[0][0], "AUTHORIZATION_RECORD_INVALID")
        self.assertIn(violations[0][1], ("auth-golden-gv1", "[REDACTED_ID]"))
        revocation = (
            'schema = "agyflow.authorization-revocations"\nversion = 1\n'
            + dotted
            + " = 1\n"
        )
        ids, ok = parse_revocations(revocation)
        self.assertFalse(ok)
        self.assertEqual(ids, set())

    def test_reason_rejects_credentials_and_unicode_line_separators(self) -> None:
        self.assertTrue(reason_ok("golden fixture authorization"))
        self.assertTrue(reason_ok("本项目需使用已授权的 GLM 主路由"))
        self.assertTrue(reason_ok("audit https://example.com:443?email=user@example.com"))
        self.assertTrue(reason_ok("audit https://example.com:443#user:pass@example.com"))
        for bad in [
            "line\nbreak",
            "line\u2028break",
            "line\u2029break",
            "sk-live-secret",
            "github_pat_11ABCDEF0123456789",
            "see \uff08sk-live-secret\uff09",
            "see \u3010github_pat_11ABCDEF0123456789\u3011",
            "see \u00abBearer token\u00bb",
            "see ...github_pat_SYNTHETICMARKER",
            "see ...sk-live-secret",
            "Authorization = Basic Zm9vOmJhcg==",
            "Basic Zm9vOmJhcg==",
            "Cookie: session=fixture-cookie",
            "Set-Cookie: sessionid=fixture-cookie",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
            "password = secret",
            "password: fixture-value",
            '{"password":"fixture-value"}',
            "see https://user:fixture-value@example.com/path",
            "see https://user:fixture,value@example.com/path",
            "see https://user:fixture(value)@example.com/path",
            "see https://user:fixture'value@example.com/path",
            "api_key=abc123",
            "Bearer token",
            "-----BEGIN PRIVATE KEY-----",
        ]:
            self.assertFalse(reason_ok(bad), bad)


if __name__ == "__main__":
    unittest.main()
