#!/usr/bin/env python3
"""
Validate, auto-repair quoted tool arguments, attach frozen Harness v1.0
system prompts + tool schemas, and merge all JSONL files into:
    training/merged_harness_v1.jsonl
"""
import json
import re
from collections import Counter
from pathlib import Path

from generate_dataset import MAIN_SYSTEM, MAIN_TOOLS, WORKER_SYSTEM, WORKER_TOOLS

HERE = Path(__file__).parent
VALID_MAIN_TOOLS = {t["function"]["name"] for t in MAIN_TOOLS}
VALID_WORKER_TOOLS = {t["function"]["name"] for t in WORKER_TOOLS}


def repair_quoted_arguments(line: str) -> str:
    """Fix `"arguments":"{...}"` where inner double quotes weren't escaped."""
    out = []
    i = 0
    key = '"arguments":"{'
    while i < len(line):
        idx = line.find(key, i)
        if idx == -1:
            out.append(line[i:])
            break
        out.append(line[i:idx])
        # Walk forward from '{' tracking brace depth and JSON strings
        start_obj = idx + len('"arguments":"')
        depth = 0
        j = start_obj
        end_obj = -1
        while j < len(line):
            ch = line[j]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    end_obj = j
                    break
            j += 1
        if end_obj != -1 and end_obj + 1 < len(line) and line[end_obj + 1] == '"':
            inner_obj = line[start_obj : end_obj + 1]
            out.append('"arguments":' + inner_obj)
            i = end_obj + 2
        else:
            out.append(key)
            i = idx + len(key)
    return "".join(out)


def normalize_example(obj: dict, source: str) -> dict | None:
    role = obj.get("agent_role")
    if role not in ("main", "worker"):
        return None
    msgs = obj.get("messages")
    if not isinstance(msgs, list) or not msgs:
        return None

    sys_prompt = MAIN_SYSTEM if role == "main" else WORKER_SYSTEM
    tools = MAIN_TOOLS if role == "main" else WORKER_TOOLS
    valid_names = VALID_MAIN_TOOLS if role == "main" else VALID_WORKER_TOOLS

    norm_msgs = []
    if msgs[0].get("role") != "system":
        norm_msgs.append({"role": "system", "content": sys_prompt})

    for m in msgs:
        mc = dict(m)
        if mc.get("role") == "system":
            mc["content"] = sys_prompt
        content = str(mc.get("content") or "")
        if "<think>" in content or "</think>" in content:
            return None
        if mc.get("tool_calls"):
            new_calls = []
            for tc in mc["tool_calls"]:
                fn = dict(tc.get("function") or {})
                name = fn.get("name", "")
                if name not in valid_names:
                    # Drop invalid tool call examples (e.g. main calling write_script directly)
                    return None
                args = fn.get("arguments", {})
                if isinstance(args, dict):
                    fn["arguments"] = json.dumps(args, ensure_ascii=False)
                elif isinstance(args, str):
                    # Ensure valid JSON string
                    try:
                        json.loads(args)
                    except Exception:
                        return None
                new_tc = {
                    "id": tc.get("id", "call_1"),
                    "type": "function",
                    "function": fn,
                }
                new_calls.append(new_tc)
            mc["tool_calls"] = new_calls
        norm_msgs.append(mc)

    return {
        "harness_version": "1.0",
        "agent_role": role,
        "source": source,
        "tools": tools,
        "messages": norm_msgs,
    }


def load_file(path: Path, source: str, try_repair: bool = False) -> tuple[list[dict], int]:
    kept = []
    skipped = 0
    if not path.exists():
        print(f"SKIP missing: {path}")
        return kept, skipped

    for line_no, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line:
            continue
        obj = None
        try:
            obj = json.loads(line)
        except Exception:
            if try_repair:
                fixed = repair_quoted_arguments(line)
                try:
                    obj = json.loads(fixed)
                except Exception as e:
                    print(f"  Could not repair {path.name}:{line_no}: {e}")
                    skipped += 1
                    continue
            else:
                skipped += 1
                continue

        norm = normalize_example(obj, source)
        if norm is not None:
            kept.append(norm)
        else:
            skipped += 1
    return kept, skipped


def main():
    sources = [
        (HERE / "roblox_harness_v1.jsonl", "seed_v1", False),
        (HERE / "procedural_3d_examples.jsonl", "verified_3d", False),
        (HERE / "New" / "roblox_harness_sft_25.jsonl", "sft_25", False),
        (HERE / "New" / "GPT6.3astra.jsonl", "gpt6_3_astra", True),
        (HERE / "luau_corpus_workers.jsonl", "roblox_luau_corpus", False),
    ]

    all_rows = []
    source_counts = Counter()
    role_counts = Counter()
    tool_counts = Counter()

    for path, src, repair in sources:
        rows, skipped = load_file(path, src, try_repair=repair)
        print(f"Loaded {src:20s}: kept={len(rows):3d} skipped={skipped:2d}  ({path.name})")
        for r in rows:
            all_rows.append(r)
            source_counts[src] += 1
            role_counts[r["agent_role"]] += 1
            for m in r["messages"]:
                for tc in m.get("tool_calls") or []:
                    tool_counts[tc["function"]["name"]] += 1

    out_path = HERE / "merged_harness_v1.jsonl"
    with out_path.open("w", encoding="utf-8") as f:
        for r in all_rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")

    print()
    print(f"=== MERGED: {len(all_rows)} clean examples -> {out_path} ===")
    print(f"Roles:   {dict(role_counts)}")
    print(f"Sources: {dict(source_counts)}")
    print(f"Tools:   {dict(tool_counts.most_common())}")


if __name__ == "__main__":
    main()
