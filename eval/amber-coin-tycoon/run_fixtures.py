"""Runs each BrokenTests fixture under the mock to record how it actually fails."""
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).parent
LUAU = Path(r"C:\Users\alexa\AppData\Local\hermes\cache\scratch\roblox-bench\luau\luau.exe")
place = json.loads((HERE / "amber_coin_tycoon.json").read_text(encoding="utf-8"))
scripts = {s["path"]: s["source"] for s in place["scripts"]}

PRE = r'''
local Players = game:GetService("Players")
local plot = workspace:WaitForChild("TycoonPlot")
local collector = plot:WaitForChild("Collector")
local player = H.primaryPlayer
H.localPlayer = player
local coins = player:FindFirstChild("leaderstats"):FindFirstChild("Coins")
local character = Instance.new("Model", workspace)
character.Name = "Tester"
player.Character = character
local leg = Instance.new("Part", character)
leg.Name = "LeftLeg"
leg.Parent = character
H.spawns = 0
H.fixtureDone = false
'''

POST = r'''
H.run(1)
print(string.format("RESULT fixture_ran=%s coins=%d", tostring(H.fixtureDone), coins.Value))
'''

FIXTURE_PRE = {
    "NoDebounce": r'''
local character2 = character
collector.Touched:Fire(leg)
collector.Touched:Fire(leg)
H.fixtureDone = true
''',
    "FakeApi": r'''
collector.Touched:Fire(leg)
H.fixtureDone = true
''',
}

for name in ["NoDebounce", "FakeApi"]:
    src = scripts[f"ServerScriptService/BrokenTests/{name}"]
    chunk = "\n".join([
        (HERE / "mock.luau").read_text(encoding="utf-8"),
        # minimal place: just TycoonPlot + Collector so the fixture has something to touch
        'H.build({{parent = "Workspace", class = "Folder", name = "TycoonPlot", props = {}},'
        ' {parent = "Workspace/TycoonPlot", class = "Part", name = "Collector",'
        '  props = {Size = Vector3.new(6, 1.5, 3), Position = Vector3.new(0, 1.75, -9)}}})',
        'H.primaryPlayer = H.addPlayer("Tester", 1001)',
        "local function makeLeaderstats(p) local f = Instance.new(\"Folder\", p) f.Name = \"leaderstats\" "
        "local c = Instance.new(\"IntValue\", f) c.Name = \"Coins\" return c end",
        "H.primaryPlayer.leaderstats = nil",
        "do local f = makeLeaderstats(H.primaryPlayer) end",
        PRE,
        f"\n-- ==== {name} ====\n{src}\n",
        FIXTURE_PRE[name],
        POST,
    ])
    # PRE looks leaderstats up via FindFirstChild, so drop the leftover line
    chunk = chunk.replace("H.primaryPlayer.leaderstats = nil\n", "")
    f = HERE / "out" / f"fixture_{name}.luau"
    f.write_text(chunk, encoding="utf-8")
    r = subprocess.run([str(LUAU), str(f)], capture_output=True, text=False)
    out = ((r.stdout or b"") + (r.stderr or b"")).decode("utf-8", errors="replace")
    print(f"--- {name}: exit={r.returncode}")
    print(out.strip()[:600])
    print()
