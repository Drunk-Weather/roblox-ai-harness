"""Runs the benchmark place's working scripts under mock.luau with the luau CLI."""
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).parent
LUAU = Path(r"C:\Users\alexa\AppData\Local\hermes\cache\scratch\roblox-bench\luau\luau.exe")
place = json.loads((HERE / "amber_coin_tycoon.json").read_text(encoding="utf-8"))

VECTOR_PROPS = {"Size", "Position", "AssemblyLinearVelocity"}
SCRIPT_ORDER = ["ServerScriptService/Leaderstats", "ServerScriptService/TycoonCore",
                "StarterPlayer/StarterPlayerScripts/CoinHUD"]
scripts = {s["path"]: s["source"] for s in place["scripts"]}


def lua_value(key, val):
    if isinstance(val, bool):
        return "true" if val else "false"
    if key in VECTOR_PROPS:
        return f"Vector3.new({val[0]}, {val[1]}, {val[2]})"
    if key == "Color":
        return f"Color3.fromRGB({val[0]}, {val[1]}, {val[2]})"
    if isinstance(val, str):
        return f'"{val}"'
    if isinstance(val, (int, float)):
        return repr(val)
    if isinstance(val, list):
        return "{" + ", ".join(repr(x) for x in val) + "}"
    if isinstance(val, dict):
        return "{" + ", ".join(f"{k} = {lua_value(k, v)}" for k, v in val.items()) + "}"
    raise TypeError((key, val))


spec = []
for inst in place["instances"]:
    props = {k: v for k, v in inst["properties"].items() if k != "Attributes"}
    attrs = inst["properties"].get("Attributes")
    entry = (f'{{parent = "{inst["parent"]}", class = "{inst["class_name"]}", '
             f'name = "{inst["name"]}", props = {{'
             + ", ".join(f"{k} = {lua_value(k, v)}" for k, v in props.items()) + "}")
    if attrs:
        entry += ", attrs = {" + ", ".join(f"{k} = {lua_value(k, v)}" for k, v in attrs.items()) + "}"
    entry += "}"
    spec.append(entry)

chunks = [
    (HERE / "mock.luau").read_text(encoding="utf-8"),
    "H.build({\n" + ",\n".join(spec) + "\n})\n",
    'H.primaryPlayer = H.addPlayer("Tester", 1001)\nH.localPlayer = H.primaryPlayer\n',
]
for path in SCRIPT_ORDER:
    chunks.append(f"\n-- ==== {path} ====\n" + scripts[path] + "\n")
chunks.append((HERE / "scenario.luau").read_text(encoding="utf-8"))

combined = HERE / "out" / "combined_sim.luau"
combined.parent.mkdir(exist_ok=True)
combined.write_text("\n".join(chunks), encoding="utf-8")

r = subprocess.run([str(LUAU), str(combined)], capture_output=True, text=False)
out = ((r.stdout or b"") + (r.stderr or b"")).decode("utf-8", errors="replace")
print(out)
print("luau exit:", r.returncode)
sys.exit(r.returncode)
