#!/usr/bin/env python3
"""
Download Roblox/luau_corpus, extract a Roblox Luau API spec sheet,
and convert the cleanest balanced snippets into frozen Harness v1.0
worker `write_script` examples.
"""
import json
import re
from collections import Counter
from pathlib import Path

from datasets import load_dataset
from generate_dataset import WORKER_TOOLS, WORKER_SYSTEM, tc

TARGET_APIS = [
    "game:GetService",
    "Instance.new",
    "Players",
    "DataStoreService",
    "TweenService",
    "RemoteEvent",
    "RemoteFunction",
    "UserInputService",
    "RunService",
    "CollectionService",
    "ProximityPrompt",
    "ClickDetector",
    "ScreenGui",
    "TextLabel",
    "TextButton",
    "UDim2.new",
    "Color3.fromRGB",
    "Vector3.new",
    "CFrame.new",
    "task.wait",
    "task.spawn",
    "task.delay",
    "FindFirstChild",
    "WaitForChild",
    "Touched",
    "PlayerAdded",
    "PlayerRemoving",
    "CharacterAdded",
    "leaderstats",
    "IntValue",
    "NumberValue",
    "Humanoid",
    "pcall",
]

SERVICE_RE = re.compile(r'game:GetService\(\s*["\']([A-Za-z0-9_]+)["\']\s*\)')
WORD_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
MAX_EXAMPLES = 300


def is_balanced(code: str) -> bool:
    if code.count("(") != code.count(")"):
        return False
    if code.count("{") != code.count("}"):
        return False
    if code.count("[") != code.count("]"):
        return False
    ends = 0
    for line in code.splitlines():
        clean = line.split("--", 1)[0]
        for w in WORD_RE.findall(clean):
            if w in ("function", "then", "do"):
                ends += 1
            elif w == "end":
                ends -= 1
    return ends == 0


def guess_script_path(code: str, idx: int) -> tuple[str, str]:
    if "LocalPlayer" in code or "UserInputService" in code or "PlayerGui" in code or "ScreenGui" in code:
        return f"StarterPlayer/StarterPlayerScripts/Generated_{idx}", "LocalScript"
    return f"ServerScriptService/Generated_{idx}", "Script"


def main():
    print("Loading Roblox/luau_corpus (train)...")
    ds = load_dataset("Roblox/luau_corpus", split="train")
    print(f"Total rows: {len(ds)}")

    service_counts = Counter()
    api_counts = Counter()
    kept = []

    for row in ds:
        prompt = str(row.get("prompt", "")).strip()
        comp = str(row.get("completion", "")).strip()

        for svc in SERVICE_RE.findall(comp):
            service_counts[svc] += 1
        for api in TARGET_APIS:
            if api in comp:
                api_counts[api] += 1

        if len(kept) >= MAX_EXAMPLES:
            continue
        if not prompt.isascii() or not comp.isascii():
            continue
        if not (15 <= len(prompt) <= 280):
            continue
        if not (100 <= len(comp) <= 2000):
            continue
        if re.search(r"(?<![A-Za-z0-9_.])(wait|spawn|delay)\s*\(", comp):
            continue
        if not any(api in comp for api in TARGET_APIS):
            continue
        if not is_balanced(comp):
            continue

        task_desc = re.sub(r"^--+\s*", "", prompt).strip()
        if len(task_desc) < 12:
            continue

        path, cls = guess_script_path(comp, len(kept) + 1)
        ex = {
            "harness_version": "1.0",
            "agent_role": "worker",
            "source": "Roblox/luau_corpus",
            "tools": WORKER_TOOLS,
            "messages": [
                {"role": "system", "content": WORKER_SYSTEM},
                {"role": "user", "content": f"Task: Create {path} ({cls}): {task_desc}"},
                {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "write_script", {"path": path, "class_name": cls, "source": comp})]},
                {"role": "tool", "tool_call_id": "call_1", "name": "write_script", "content": f"Wrote {len(comp)} chars to {path} (syntax OK)"},
                {"role": "assistant", "content": f"Created `{path}` ({cls}, syntax OK)."},
            ],
        }
        kept.append(ex)

    out_dir = Path(__file__).parent
    jsonl_path = out_dir / "luau_corpus_workers.jsonl"
    with jsonl_path.open("w", encoding="utf-8") as f:
        for ex in kept:
            f.write(json.dumps(ex, ensure_ascii=False) + "\n")

    spec_path = out_dir / "luau_api_spec.md"
    lines = [
        "# Roblox Luau API Spec Sheet (from `Roblox/luau_corpus`)",
        "",
        f"Analyzed **{len(ds):,}** official Roblox train rows; kept **{len(kept)}** clean balanced `worker` examples in `luau_corpus_workers.jsonl`.",
        "",
        "## Top Services Used",
        "| Service | Occurrences |",
        "|---|---:|",
    ]
    for svc, cnt in service_counts.most_common(20):
        lines.append(f"| `{svc}` | {cnt:,} |")
    lines += [
        "",
        "## Target API Coverage",
        "| API / Symbol | Occurrences |",
        "|---|---:|",
    ]
    for api, cnt in api_counts.most_common():
        lines.append(f"| `{api}` | {cnt:,} |")

    spec_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"Saved {len(kept)} clean worker examples -> {jsonl_path}")
    print(f"Saved API spec sheet -> {spec_path}")


if __name__ == "__main__":
    main()
