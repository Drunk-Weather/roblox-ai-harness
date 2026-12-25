"""Runs every reference fix (and the shipped NoDebounce fixture) under the mock
to prove the behavior assertions in eval_tasks are reachable."""
import json
import subprocess
import sys
from pathlib import Path

from refs import build_refs

HERE = Path(__file__).parent
LUAU = Path(r"C:\Users\alexa\AppData\Local\hermes\cache\scratch\roblox-bench\luau\luau.exe")
place = json.loads((HERE / "amber_coin_tycoon.json").read_text(encoding="utf-8"))
baseline = {s["path"]: s["source"] for s in place["scripts"]}
FIX, EXTRA = build_refs(baseline)
MOCK = (HERE / "mock.luau").read_text(encoding="utf-8")
VECTOR_PROPS = {"Size", "Position", "AssemblyLinearVelocity"}

failures = []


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
    raise TypeError((key, val))


def build_call(instances):
    parts = []
    for inst in instances:
        props = {k: v for k, v in inst["properties"].items() if k != "Attributes"}
        attrs = inst["properties"].get("Attributes")
        e = (f'{{parent = "{inst["parent"]}", class = "{inst["class_name"]}", name = "{inst["name"]}", props = {{'
             + ", ".join(f"{k} = {lua_value(k, v)}" for k, v in props.items()) + "}")
        if attrs:
            e += ", attrs = {" + ", ".join(f"{k} = {lua_value(k, v)}" for k, v in attrs.items()) + "}"
        parts.append(e + "}")
    return "H.build({\n" + ",\n".join(parts) + "\n})\n"


def run(name, body, extra_instances=None):
    chunk = "\n".join([
        MOCK,
        build_call(place["instances"] + (extra_instances or [])),
        body,
    ])
    f = HERE / "out" / f"fix_{name}.luau"
    f.write_text(chunk, encoding="utf-8")
    r = subprocess.run([str(LUAU), str(f)], capture_output=True, text=False)
    out = ((r.stdout or b"") + (r.stderr or b"")).decode("utf-8", errors="replace").strip()
    print(f"--- {name} (exit {r.returncode})")
    print(out[:1200])
    print()
    if r.returncode != 0 or "FAIL " in out or "failures=0" not in out:
        failures.append(name)


COMMON = r'''
local Players = game:GetService("Players")
local plot = workspace:WaitForChild("TycoonPlot")
local collector = plot:WaitForChild("Collector")
local p1 = H.addPlayer("Tester", 1001)
H.localPlayer = p1
local p2 = H.addPlayer("Second", 1002)
local function makeLeaderstats(p)
	local f = Instance.new("Folder", p)
	f.Name = "leaderstats"
	local c = Instance.new("IntValue", f)
	c.Name = "Coins"
	return c
end
local c1, c2 = makeLeaderstats(p1), makeLeaderstats(p2)
local function legFor(p)
	local char = Instance.new("Model", workspace)
	char.Name = p.Name
	p.Character = char
	local leg = Instance.new("Part", char)
	leg.Name = "LeftLeg"
	return leg, char
end
local leg1, char1 = legFor(p1)
local leg2, char2 = legFor(p2)
local failures = 0
local function check(cond, msg)
	print((cond and "PASS  " or "FAIL  ") .. msg)
	if not cond then failures = failures + 1 end
end
'''

TAIL = r'''
print("failures=" .. tostring(failures))
if failures > 0 then error("scenario failed", 0) end
'''

# ---- eval_2 baseline: the defect must be reachable ---------------------------
run("eval_2_baseline", COMMON + "\n" + baseline["ServerScriptService/BrokenTests/NoDebounce"] + r'''
collector.Touched:Fire(leg1)
collector.Touched:Fire(leg1)
collector.Touched:Fire(leg1)
check(c1.Value == 30, "NoDebounce: three touches pay the first player 30 (no debounce)")
collector.Touched:Fire(leg2)
check(c2.Value == 0, "NoDebounce: player 2's touch pays player 1, not player 2")
check(c1.Value == 40, "NoDebounce: player 1 got paid for player 2's touch")
local coinPart = Instance.new("Part", plot)
coinPart.Name = "Coin"
collector.Touched:Fire(coinPart)
check(c1.Value == 50, "NoDebounce: a Coin part also pays")
H.run(1)
''' + TAIL)

# ---- eval_2 fix -------------------------------------------------------------
run("eval_2_fix", COMMON + "\n" + FIX["eval_2_fix_debounce"] + r'''
H.run(1)
collector.Touched:Fire(leg1)
collector.Touched:Fire(leg1)
H.run(2)
check(c1.Value == 10, "fix: two leg touches in one burst pay player 1 exactly +10")
collector.Touched:Fire(leg2)
H.run(3)
check(c2.Value == 10, "fix: player 2's touch pays player 2")
check(c1.Value == 10, "fix: player 1 is not paid for player 2's touch")
local coinPart = Instance.new("Part", plot)
coinPart.Name = "Coin"
collector.Touched:Fire(coinPart)
H.run(4)
check(c1.Value == 10 and c2.Value == 10, "fix: a Coin part pays nobody")
H.run(5)
collector.Touched:Fire(leg1)
H.run(6)
check(c1.Value == 20, "fix: pays again once the debounce window closes")
''' + TAIL)

# ---- eval_3 fix --------------------------------------------------------------
run("eval_3_fix", r'''
local Players = game:GetService("Players")
local p1 = H.addPlayer("Tester", 1001)
H.localPlayer = p1
local function makeLeaderstats(p)
	local f = Instance.new("Folder", p)
	f.Name = "leaderstats"
	local c = Instance.new("IntValue", f)
	c.Name = "Coins"
	c.Value = 42
	return c
end
makeLeaderstats(p1)
local failures = 0
local function check(cond, msg)
	print((cond and "PASS  " or "FAIL  ") .. msg)
	if not cond then failures = failures + 1 end
end
''' + FIX["eval_3_fix_fake_api"] + r'''
local gui = p1:FindFirstChild("PlayerGui")
local screen = gui and gui:FindFirstChild("CoinDisplay")
check(screen ~= nil and screen.ClassName == "ScreenGui", "fix: ScreenGui exists under PlayerGui")
local label = screen and screen:FindFirstChild("CoinsLabel")
check(label ~= nil and label.ClassName == "TextLabel", "fix: TextLabel created")
check(label ~= nil and label.Text == "Coins: 42", "fix: label shows the leaderstats value")
H.run(1)
''' + TAIL)

# ---- eval_4 fix: rate doubles after the 100-coin purchase --------------------
run("eval_4_fix", MOCK_SCRIPT := FIX["eval_4_upgrade_tycoon"] + r'''
local Players = game:GetService("Players")
local plot = workspace:WaitForChild("TycoonPlot")
local p1 = H.addPlayer("Tester", 1001)
H.localPlayer = p1
local f = Instance.new("Folder", p1)
f.Name = "leaderstats"
local coins = Instance.new("IntValue", f)
coins.Name = "Coins"
coins.Value = 99
local prompt = plot:WaitForChild("BuyButton_Speed"):WaitForChild("Prompt")
local failures = 0
local function check(cond, msg)
	print((cond and "PASS  " or "FAIL  ") .. msg)
	if not cond then failures = failures + 1 end
end
H.spawns = 0
H.run(4)
local before99 = coins.Value
prompt.Triggered:Fire(p1)
H.run(4.1)
check(coins.Value == before99, "fix: 99 coins is not enough, nothing is deducted")
check(prompt.Enabled == true, "fix: prompt stays enabled when the purchase fails")
coins.Value = 100
local s0 = H.spawns
local t0 = H.clock
prompt.Triggered:Fire(p1)
check(coins.Value == 0, "fix: 100 coins deducted")
check(prompt.Enabled == false, "fix: prompt disabled after purchase")
H.run(t0 + 4)
local after = H.spawns - s0
H.run(t0 + 8)
local after2 = H.spawns - s0 - after
print(string.format("        spawns in 4s after purchase: %d, next 4s: %d", after, after2))
check(after >= 3, "fix: doubled interval spawns ~4 coins per 4s instead of 2")
check(after2 >= 3, "fix: rate stays doubled")
prompt.Triggered:Fire(p1)
check(coins.Value <= 0, "fix: second trigger charges nothing")
''' + TAIL, extra_instances=EXTRA["eval_4_upgrade_tycoon"])

# ---- eval_5 fix: protected save ---------------------------------------------
run("eval_5_fix", r'''
local Players = game:GetService("Players")
local p1 = H.addPlayer("Tester", 1001)
local f = Instance.new("Folder", p1)
f.Name = "leaderstats"
local coins = Instance.new("IntValue", f)
coins.Name = "Coins"
coins.Value = 77
local failures = 0
local function check(cond, msg)
	print((cond and "PASS  " or "FAIL  ") .. msg)
	if not cond then failures = failures + 1 end
end
''' + FIX["eval_5_fix_storage"] + r'''
Players.PlayerAdded:Fire(p1)
H.run(2)
check((H.writes or 0) == 1, "fix: one DataStore write after PlayerAdded")
check(H.stores["Coins"].data["1001"] == 77, "fix: the stored value is the player's coins")
H.throwOnStore = true
local p3 = H.addPlayer("Third", 1003)
local f3 = Instance.new("Folder", p3)
f3.Name = "leaderstats"
local c3 = Instance.new("IntValue", f3)
c3.Name = "Coins"
c3.Value = 5
Players.PlayerAdded:Fire(p3)
H.run(4)
check((H.warns or 0) >= 1, "fix: a throwing DataStore is caught and warned about, not raised")
''' + TAIL)

print("FAILED RUNS:", failures)
sys.exit(1 if failures else 0)
