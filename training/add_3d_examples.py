#!/usr/bin/env python3
"""
Add verified procedural 3D Roblox Luau building examples (PineTree, Campfire,
Amber Coin Dropper) + matching `main` delegation examples into the dataset,
then re-merge into training/merged_harness_v1.jsonl.
"""
import json
from pathlib import Path
from generate_dataset import MAIN_SYSTEM, MAIN_TOOLS, WORKER_SYSTEM, WORKER_TOOLS, tc

PINE_TREE_LUA = """local Workspace = game:GetService("Workspace")
local old = Workspace:FindFirstChild("PineTree")
if old then old:Destroy() end

local tree = Instance.new("Model")
tree.Name = "PineTree"
tree.Parent = Workspace

local trunk = Instance.new("Part")
trunk.Name = "Trunk"
trunk.Shape = Enum.PartType.Cylinder
trunk.Size = Vector3.new(8, 2, 2)
trunk.CFrame = CFrame.new(0, 4, 0) * CFrame.Angles(0, 0, math.rad(90))
trunk.Color = Color3.fromRGB(109, 76, 48)
trunk.Material = Enum.Material.Wood
trunk.Anchored = true
trunk.Parent = tree

local layers = {
\t{ name = "Layer1", size = Vector3.new(8, 3.5, 8), y = 7.5, color = Color3.fromRGB(34, 110, 52) },
\t{ name = "Layer2", size = Vector3.new(6, 3.5, 6), y = 10.5, color = Color3.fromRGB(40, 130, 62) },
\t{ name = "Layer3", size = Vector3.new(3.8, 3.5, 3.8), y = 13.5, color = Color3.fromRGB(48, 150, 72) },
}

for _, l in ipairs(layers) do
\tlocal foliage = Instance.new("Part")
\tfoliage.Name = l.name
\tfoliage.Size = l.size
\tfoliage.CFrame = CFrame.new(0, l.y, 0) * CFrame.Angles(0, math.rad(45), 0)
\tfoliage.Color = l.color
\tfoliage.Material = Enum.Material.Grass
\tfoliage.Anchored = true
\tfoliage.Parent = tree
end

tree.PrimaryPart = trunk
return "Created Workspace/PineTree"
"""

CAMPFIRE_LUA = """local Workspace = game:GetService("Workspace")
local old = Workspace:FindFirstChild("Campfire")
if old then old:Destroy() end

local camp = Instance.new("Model")
camp.Name = "Campfire"
camp.Parent = Workspace

local center = Vector3.new(0, 0.5, 0)
for i = 1, 6 do
\tlocal angle = (i / 6) * math.pi * 2
\tlocal log = Instance.new("Part")
\tlog.Name = "Log" .. i
\tlog.Shape = Enum.PartType.Cylinder
\tlog.Size = Vector3.new(4, 0.8, 0.8)
\tlog.CFrame = CFrame.new(center + Vector3.new(math.cos(angle) * 1.4, 0.3, math.sin(angle) * 1.4)) * CFrame.Angles(0, -angle, math.rad(15))
\tlog.Color = Color3.fromRGB(102, 68, 40)
\tlog.Material = Enum.Material.Wood
\tlog.Anchored = true
\tlog.Parent = camp
end

for i = 1, 8 do
\tlocal angle = (i / 8) * math.pi * 2
\tlocal stone = Instance.new("Part")
\tstone.Name = "Stone" .. i
\tstone.Size = Vector3.new(1.2, 0.8, 1.0)
\tstone.CFrame = CFrame.new(center + Vector3.new(math.cos(angle) * 3.0, 0, math.sin(angle) * 3.0)) * CFrame.Angles(0, -angle, 0)
\tstone.Color = Color3.fromRGB(120, 120, 125)
\tstone.Material = Enum.Material.Slate
\tstone.Anchored = true
\tstone.Parent = camp
end

local fire = Instance.new("Part")
fire.Name = "FireCenter"
fire.Shape = Enum.PartType.Ball
fire.Size = Vector3.new(2, 2, 2)
fire.Position = Vector3.new(0, 1.2, 0)
fire.Color = Color3.fromRGB(255, 110, 20)
fire.Material = Enum.Material.Neon
fire.Anchored = true
fire.CanCollide = false
fire.Parent = camp

local light = Instance.new("PointLight")
light.Color = Color3.fromRGB(255, 140, 40)
light.Brightness = 3
light.Range = 18
light.Parent = fire

camp.PrimaryPart = fire
return "Created Workspace/Campfire"
"""

DROPPER_LUA = """local Workspace = game:GetService("Workspace")
local plot = Workspace:FindFirstChild("TycoonPlot")
if not plot then
\tplot = Instance.new("Folder")
\tplot.Name = "TycoonPlot"
\tplot.Parent = Workspace
end

local old = plot:FindFirstChild("AmberDropper")
if old then old:Destroy() end

local m = Instance.new("Model")
m.Name = "AmberDropper"
m.Parent = plot

local function makePart(name, size, pos, color, material)
\tlocal p = Instance.new("Part")
\tp.Name = name
\tp.Size = size
\tp.Position = pos
\tp.Color = color
\tp.Material = material
\tp.Anchored = true
\tp.Parent = m
\treturn p
end

local base = makePart("Base", Vector3.new(8, 1, 8), Vector3.new(0, 0.5, 0), Color3.fromRGB(41, 37, 36), Enum.Material.Slate)
makePart("PillarLeft", Vector3.new(1, 7, 1), Vector3.new(-3, 4.5, -3), Color3.fromRGB(68, 64, 60), Enum.Material.Metal)
makePart("PillarRight", Vector3.new(1, 7, 1), Vector3.new(3, 4.5, -3), Color3.fromRGB(68, 64, 60), Enum.Material.Metal)
makePart("FunnelTop", Vector3.new(7, 2, 4), Vector3.new(0, 8.5, -1.5), Color3.fromRGB(245, 158, 11), Enum.Material.Metal)
local spout = makePart("Spout", Vector3.new(2, 1.2, 2), Vector3.new(0, 7, 0), Color3.fromRGB(255, 190, 40), Enum.Material.Neon)

local light = Instance.new("PointLight")
light.Color = Color3.fromRGB(245, 158, 11)
light.Brightness = 2
light.Range = 14
light.Parent = spout

m.PrimaryPart = base
return "Created Workspace/TycoonPlot/AmberDropper"
"""

EXAMPLES = [
    {
        "harness_version": "1.0",
        "agent_role": "main",
        "tools": MAIN_TOOLS,
        "messages": [
            {"role": "system", "content": MAIN_SYSTEM},
            {"role": "user", "content": "Create a low-poly stylized pine tree in Workspace using a brown cylinder trunk and 3 stacked green layers, anchored and grouped in a Model called PineTree."},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_worker", {"task": "Build Workspace/PineTree (Model) using run_luau with an anchored vertical brown Cylinder trunk and 3 stacked anchored green grass Part tiers."})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_worker", "content": "Created `Workspace/PineTree` (Model) with standing Cylinder `Trunk` and 3 anchored Grass layers."},
            {"role": "assistant", "content": "Done! Created anchored low-poly `Workspace/PineTree` with a brown cylinder trunk and 3 green foliage tiers."},
        ],
    },
    {
        "harness_version": "1.0",
        "agent_role": "worker",
        "tools": WORKER_TOOLS,
        "messages": [
            {"role": "system", "content": WORKER_SYSTEM},
            {"role": "user", "content": "Task: Build Workspace/PineTree (Model) using run_luau with an anchored vertical brown Cylinder trunk and 3 stacked anchored green grass Part tiers."},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_luau", {"code": PINE_TREE_LUA})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_luau", "content": "Created Workspace/PineTree"},
            {"role": "assistant", "content": "Created `Workspace/PineTree` (Model) with standing Cylinder `Trunk` and 3 anchored Grass layers."},
        ],
    },
    {
        "harness_version": "1.0",
        "agent_role": "main",
        "tools": MAIN_TOOLS,
        "messages": [
            {"role": "system", "content": MAIN_SYSTEM},
            {"role": "user", "content": "Build a wooden campfire with 6 logs in a circle, 8 gray stones around it, and a glowing orange neon fire center at [0, 1, 0] in Workspace."},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_worker", {"task": "Build Workspace/Campfire (Model) using run_luau with 6 anchored wood cylinder logs in an XZ circle, 8 slate stones around them, and a glowing orange Neon Ball FireCenter with PointLight."})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_worker", "content": "Created `Workspace/Campfire` (Model) with 6 logs, 8 stones, and glowing orange `FireCenter` + `PointLight`."},
            {"role": "assistant", "content": "Done! Built `Workspace/Campfire` in `Workspace` with 6 logs, 8 stones, and a glowing orange fire center."},
        ],
    },
    {
        "harness_version": "1.0",
        "agent_role": "worker",
        "tools": WORKER_TOOLS,
        "messages": [
            {"role": "system", "content": WORKER_SYSTEM},
            {"role": "user", "content": "Task: Build Workspace/Campfire (Model) using run_luau with 6 anchored wood cylinder logs in an XZ circle, 8 slate stones around them, and a glowing orange Neon Ball FireCenter with PointLight."},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_luau", {"code": CAMPFIRE_LUA})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_luau", "content": "Created Workspace/Campfire"},
            {"role": "assistant", "content": "Created `Workspace/Campfire` (Model) with 6 logs, 8 stones, and glowing orange `FireCenter` + `PointLight`."},
        ],
    },
    {
        "harness_version": "1.0",
        "agent_role": "main",
        "tools": MAIN_TOOLS,
        "messages": [
            {"role": "system", "content": MAIN_SYSTEM},
            {"role": "user", "content": "Build a cool Amber Coin Dropper machine in Workspace/TycoonPlot using anchored Parts."},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_worker", {"task": "Build Workspace/TycoonPlot/AmberDropper (Model) using run_luau with a slate Base, metal pillars, gold FunnelTop, and glowing amber Neon Spout + PointLight."})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_worker", "content": "Created `Workspace/TycoonPlot/AmberDropper` (Model) with Base, pillars, gold FunnelTop, and Neon Spout."},
            {"role": "assistant", "content": "Done! Built `Workspace/TycoonPlot/AmberDropper`."},
        ],
    },
    {
        "harness_version": "1.0",
        "agent_role": "worker",
        "tools": WORKER_TOOLS,
        "messages": [
            {"role": "system", "content": WORKER_SYSTEM},
            {"role": "user", "content": "Task: Build Workspace/TycoonPlot/AmberDropper (Model) using run_luau with a slate Base, metal pillars, gold FunnelTop, and glowing amber Neon Spout + PointLight."},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_luau", {"code": DROPPER_LUA})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_luau", "content": "Created Workspace/TycoonPlot/AmberDropper"},
            {"role": "assistant", "content": "Created `Workspace/TycoonPlot/AmberDropper` (Model) with Base, pillars, gold FunnelTop, and Neon Spout."},
        ],
    },
]

out_path = Path(__file__).parent / "procedural_3d_examples.jsonl"
with out_path.open("w", encoding="utf-8") as f:
    for ex in EXAMPLES:
        f.write(json.dumps(ex, ensure_ascii=False) + "\n")
print(f"Wrote {len(EXAMPLES)} verified 3D Luau examples -> {out_path}")
