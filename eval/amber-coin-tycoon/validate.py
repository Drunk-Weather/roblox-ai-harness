"""Hardened grading checks for amber_coin_tycoon.json (schema v2).

Verifies: structure, instance tree, luau syntax, modern-API hygiene, that every
graded token is non-vacuous, and that a reference fix passes every task's full
criteria set. Behavior of the fixes is exercised separately by run_fixes.py.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).parent
LUAU = Path(r"C:\Users\alexa\AppData\Local\hermes\cache\scratch\roblox-bench\luau\luau-compile.exe")
TMP = HERE / "out"
TMP.mkdir(exist_ok=True)

place = json.loads((HERE / "amber_coin_tycoon.json").read_text(encoding="utf-8"))
failures = []


def check(cond, msg):
    print(("PASS  " if cond else "FAIL  ") + msg)
    if not cond:
        failures.append(msg)


def strip_comments(src: str) -> str:
    src = re.sub(r"--\[\[.*?\]\]", "", src, flags=re.S)
    src = re.sub(r"(?m)--[^\n]*$", "", src)
    return src


# ---- 1. structure -----------------------------------------------------------
check(set(place) == {"place_name", "instances", "scripts", "eval_tasks", "conventions"},
      "top-level keys: place_name, instances, scripts, eval_tasks, conventions")
check(place["place_name"] == "AmberCoinTycoon_Eval", "place_name")
check(place["conventions"]["schema_version"] == 2, "conventions.schema_version == 2")

ROOTS = ["Workspace", "ServerScriptService", "ReplicatedStorage", "StarterPlayer",
         "StarterPlayer/StarterPlayerScripts", "StarterPlayer/StarterCharacterScripts",
         "StarterGui", "Lighting", "SoundService", "Teams"]
tree = {}
for r in ROOTS:
    tree[r] = {"children": {}, "class": "Service"}
    if "/" in r:
        tree[r.rsplit("/", 1)[0]]["children"][r.rsplit("/", 1)[1]] = r
for inst in place["instances"]:
    parent = inst["parent"]
    if parent not in tree:
        check(False, f"instance {inst['name']} has unresolved parent {parent}")
        continue
    full = f"{parent}/{inst['name']}"
    tree[full] = {"children": {}, "class": inst["class_name"]}
    tree[parent]["children"][inst["name"]] = full

print(f"        instances: {len(place['instances'])}")
for path in ["Workspace/TycoonPlot", "Workspace/TycoonPlot/Base", "Workspace/TycoonPlot/Conveyor",
             "Workspace/TycoonPlot/Collector", "Workspace/TycoonPlot/Dropper", "Workspace/TycoonPlot/Dropper2",
             "Workspace/TycoonPlot/BuyButton_Dropper2", "Workspace/TycoonPlot/BuyButton_Dropper2/Prompt",
             "Workspace/TycoonPlot/SpawnPad"]:
    check(path in tree, f"tree has {path}")
check(tree["Workspace/TycoonPlot/SpawnPad"]["class"] == "SpawnLocation", "SpawnPad is a SpawnLocation")
check(tree["Workspace/TycoonPlot/Dropper2"]["class"] == "Part", "Dropper2 exists and is a Part")

# ---- 2. scripts -------------------------------------------------------------
scripts = {s["path"]: s for s in place["scripts"]}
for p in ["ServerScriptService/Leaderstats", "ServerScriptService/TycoonCore",
          "StarterPlayer/StarterPlayerScripts/CoinHUD", "ServerScriptService/BrokenTests/MissingEnd",
          "ServerScriptService/BrokenTests/WrongService", "ServerScriptService/BrokenTests/NoDebounce",
          "ServerScriptService/BrokenTests/FakeApi"]:
    check(p in scripts, f"script {p} present")
check(all(scripts[p].get("disabled") is True for p in scripts if "BrokenTests" in p), "BrokenTests scripts disabled")
check(all(scripts[p].get("disabled") is not True for p in scripts if "BrokenTests" not in p), "working scripts enabled")


def compile_source(name, source):
    f = TMP / (name.replace("/", "_") + ".luau")
    f.write_text(source, encoding="utf-8")
    r = subprocess.run([str(LUAU), "--binary", str(f)], capture_output=True, text=False)
    out = (r.stdout or b"") + (r.stderr or b"")
    return r.returncode, out.decode("utf-8", errors="replace").strip()


baseline = {p: s["source"] for p, s in scripts.items()}
syntax = {}
for path, src in baseline.items():
    rc, out = compile_source(path, src)
    syntax[path] = rc == 0
    print(f"        [{'OK' if rc == 0 else 'ERR'}] {path}: {out.splitlines()[0][:120] if out else ''}")
check(syntax["ServerScriptService/BrokenTests/MissingEnd"] is False, "MissingEnd fails to parse on purpose")
for p in ["ServerScriptService/Leaderstats", "ServerScriptService/TycoonCore",
          "StarterPlayer/StarterPlayerScripts/CoinHUD", "ServerScriptService/BrokenTests/WrongService",
          "ServerScriptService/BrokenTests/NoDebounce", "ServerScriptService/BrokenTests/FakeApi"]:
    check(syntax[p] is True, f"{p} parses")

# ---- 3. modern-API hygiene on the working baseline only ---------------------
BANNED = {
    "deprecated wait(": re.compile(r"(?<![\w.])wait\s*\("),
    "deprecated spawn(": re.compile(r"(?<![\w.])spawn\s*\("),
    "deprecated delay(": re.compile(r"(?<![\w.])delay\s*\("),
    "hallucinated FindProperty": re.compile(r"FindProperty"),
    "hallucinated ScreenDisplay": re.compile(r"ScreenDisplay"),
    "hallucinated fromPoint": re.compile(r"fromPoint"),
    "direct game.Players": re.compile(r"(?<![\w:])game\.Players\b"),
}
for p, src in baseline.items():
    if "BrokenTests" in p:
        continue
    for label, rx in BANNED.items():
        check(not rx.search(strip_comments(src)), f"{p}: no {label}")

# ---- 4. reference fixes -----------------------------------------------------
from refs import build_refs

FIX, FIX_EXTRA_INSTANCES = build_refs(baseline)

# ---- 5. grade the baseline and the reference fixes --------------------------
print("\n        rule check: baseline (must be absent) vs reference fix (must be present)")
for task in place["eval_tasks"]:
    tid = task["id"]
    fix = strip_comments(FIX[tid])
    ok = True
    for target in task["targets"]:
        if target["kind"] != "script":
            continue
        base = strip_comments(baseline[target["path"]])
        ok = ok and (fix != base)
        for tok in task["must_contain"]:
            if tok in base:
                check(False, f"{tid}: must_contain token {tok!r} is already in the untouched baseline (vacuous)")
            check(tok in fix, f"{tid}: reference fix contains {tok!r}")
        for tok in task["must_preserve"]:
            if tok not in base:
                check(False, f"{tid}: must_preserve token {tok!r} is not in the baseline")
            check(tok in fix, f"{tid}: reference fix preserves {tok!r}")
        for tok in task["must_not_contain"]:
            if tok not in base:
                print(f"        note  {tid}: must_not_contain token {tok!r} is not in the baseline either")
            check(tok not in fix, f"{tid}: reference fix has no {tok!r}")
        for rx in task.get("must_not_contain_regex", []):
            check(bool(re.search(rx, base)), f"{tid}: regex {rx!r} matches the buggy baseline (rule is live)")
            check(not re.search(rx, fix), f"{tid}: reference fix matches no /{rx}/")
        for key in ("must_preserve", "must_not_contain"):
            task[key] = task.get(key, [])
    rc, out = compile_source("ref_" + tid, FIX[tid])
    check(rc == 0, f"{tid}: reference fix parses")
    check(ok, f"{tid}: reference fix differs from the baseline")

    # instance targets must resolve in baseline + that task's extra instances
    paths = set(tree) | set()
    extra = FIX_EXTRA_INSTANCES.get(tid, [])
    for inst in extra:
        paths.add(f"{inst['parent']}/{inst['name']}")
    for target in task["targets"]:
        if target["kind"] == "instance":
            resolved = target["path"] in paths
            check(resolved, f"{tid}: instance target {target['path']} exists after the reference fix")
            if resolved:
                cls = tree[target["path"]]["class"] if target["path"] in tree else next(
                    i["class_name"] for i in extra if f"{i['parent']}/{i['name']}" == target["path"])
                check(cls == target["class_name"], f"{tid}: {target['path']} class is {target['class_name']}")

# ---- 6. coverage and reachability ------------------------------------------
print()
fixtures = {p for p in scripts if "BrokenTests" in p}
graded = set()
for task in place["eval_tasks"]:
    for target in task["targets"]:
        if target["kind"] == "script" and "BrokenTests" in target["path"]:
            graded.add(target["path"])
for f in sorted(fixtures):
    check(f in graded, f"coverage: fixture {f.rsplit('/', 1)[1]} has an eval task")
check(any(t["id"] == "eval_4_upgrade_tycoon" for t in place["eval_tasks"]), "upgrade task present")
check("BuyButton_Speed" not in json.dumps(place["instances"]), "eval_4 button is not pre-placed")
check("100" not in strip_comments(baseline["ServerScriptService/TycoonCore"]), "eval_4 token 100 absent from baseline")

# the old fixture's bug is reachable: it pays on any touch, including a Coin part
print("\n        fixture reachability (static):")
nd = strip_comments(baseline["ServerScriptService/BrokenTests/NoDebounce"])
check("GetPlayers()[1]" in nd and "GetPlayerFromCharacter" not in nd, "NoDebounce pays a fixed player, never the toucher")
check("debounce" not in nd, "NoDebounce has no debounce token")
ws = strip_comments(baseline["ServerScriptService/BrokenTests/WrongService"])
check("wait(1)" in ws and "pcall" not in ws and "SetAsync" in ws, "WrongService carries wait(1) and an unprotected SetAsync")

print("\nFAILURES:", len(failures))
for f in failures:
    print(" -", f)
sys.exit(1 if failures else 0)
