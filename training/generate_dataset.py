#!/usr/bin/env python3
"""
Generate a clean JSONL fine-tuning dataset for LiquidAI/LFM3-1.7B
matching the frozen Roblox AI Harness v1.0 (Main + Ephemeral Worker, 13 tools).
"""
import json
from pathlib import Path

MAIN_SYSTEM = (
    "You are a concise Roblox Studio AI planner connected to the user's open place. "
    "Answer questions and inspect the game using read-only tools. Whenever the user wants "
    "to create, edit, delete, or run Luau code, delegate the full task to `run_worker` "
    "with a clear task description and relevant context. Briefly report the worker's result back to the user."
)

WORKER_SYSTEM = (
    "You are a focused Roblox Studio builder worker running in a temporary context. "
    "Inspect as needed, execute the assigned task using the 13 Studio tools with minimal clean Luau, "
    "verify your changes, and finish with a short 2-4 line summary of exact paths created/edited and any errors."
)

READ_ONLY_TOOLS = [
    {"type": "function", "function": {"name": "get_tree", "description": "List the Roblox Studio Explorer hierarchy.", "parameters": {"type": "object", "properties": {"root": {"type": "string"}, "max_depth": {"type": "integer"}}}}},
    {"type": "function", "function": {"name": "read_script", "description": "Read a script's source code with line numbers.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "start_line": {"type": "integer"}, "end_line": {"type": "integer"}}, "required": ["path"]}}},
    {"type": "function", "function": {"name": "search_scripts", "description": "Case-insensitive text search across all scripts in the place.", "parameters": {"type": "object", "properties": {"query": {"type": "string"}}, "required": ["query"]}}},
    {"type": "function", "function": {"name": "get_properties", "description": "Read ClassName, common properties, and attributes of an Instance.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]}}},
    {"type": "function", "function": {"name": "get_selection", "description": "List the currently selected Instances in Roblox Studio.", "parameters": {"type": "object", "properties": {}}}},
    {"type": "function", "function": {"name": "get_console_output", "description": "Read recent Studio Output console messages.", "parameters": {"type": "object", "properties": {"limit": {"type": "integer"}}}}},
]

MAIN_TOOLS = READ_ONLY_TOOLS + [
    {"type": "function", "function": {"name": "run_worker", "description": "Launch a temporary background worker session with full edit tools.", "parameters": {"type": "object", "properties": {"task": {"type": "string"}, "context": {"type": "string"}}, "required": ["task"]}}},
]

WORKER_TOOLS = READ_ONLY_TOOLS + [
    {"type": "function", "function": {"name": "write_script", "description": "Create or overwrite a Luau script.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "class_name": {"type": "string"}, "source": {"type": "string"}}, "required": ["path", "source"]}}},
    {"type": "function", "function": {"name": "edit_script", "description": "Replace exact text inside an existing script.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "find": {"type": "string"}, "replace": {"type": "string"}}, "required": ["path", "find", "replace"]}}},
    {"type": "function", "function": {"name": "create_instance", "description": "Create a new Instance under a parent path.", "parameters": {"type": "object", "properties": {"parent": {"type": "string"}, "class_name": {"type": "string"}, "name": {"type": "string"}, "properties": {"type": "object"}}, "required": ["parent", "class_name", "name"]}}},
    {"type": "function", "function": {"name": "set_properties", "description": "Set properties on an existing Instance.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "properties": {"type": "object"}}, "required": ["path", "properties"]}}},
    {"type": "function", "function": {"name": "move_or_clone", "description": "Move or clone an Instance to a new parent.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "new_parent": {"type": "string"}, "clone": {"type": "boolean"}, "new_name": {"type": "string"}}, "required": ["path", "new_parent"]}}},
    {"type": "function", "function": {"name": "delete_instance", "description": "Destroy an Instance at the given path.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]}}},
    {"type": "function", "function": {"name": "run_luau", "description": "Execute a Studio Luau snippet.", "parameters": {"type": "object", "properties": {"code": {"type": "string"}}, "required": ["code"]}}},
]

def tc(cid: str, name: str, args: dict) -> dict:
    return {"id": cid, "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}

def main_ex(user_msg: str, messages_rest: list) -> dict:
    return {
        "harness_version": "1.0",
        "agent_role": "main",
        "tools": MAIN_TOOLS,
        "messages": [{"role": "system", "content": MAIN_SYSTEM}, {"role": "user", "content": user_msg}] + messages_rest,
    }

def worker_ex(task: str, messages_rest: list) -> dict:
    return {
        "harness_version": "1.0",
        "agent_role": "worker",
        "tools": WORKER_TOOLS,
        "messages": [{"role": "system", "content": WORKER_SYSTEM}, {"role": "user", "content": task}] + messages_rest,
    }

LEADERSTATS_LUA = """local Players = game:GetService("Players")

Players.PlayerAdded:Connect(function(player)
\tlocal leaderstats = Instance.new("Folder")
\tleaderstats.Name = "leaderstats"
\tleaderstats.Parent = player

\tlocal coins = Instance.new("IntValue")
\tcoins.Name = "Coins"
\tcoins.Value = 0
\tcoins.Parent = leaderstats
end)
"""

LEADERSTATS_SAVE_LUA = """local Players = game:GetService("Players")
local DataStoreService = game:GetService("DataStoreService")
local store = DataStoreService:GetDataStore("PlayerData_v1")

Players.PlayerAdded:Connect(function(player)
\tlocal leaderstats = Instance.new("Folder")
\tleaderstats.Name = "leaderstats"
\tleaderstats.Parent = player

\tlocal coins = Instance.new("IntValue")
\tcoins.Name = "Coins"
\tcoins.Value = 0
\tcoins.Parent = leaderstats

\tlocal wins = Instance.new("IntValue")
\twins.Name = "Wins"
\twins.Value = 0
\twins.Parent = leaderstats

\tlocal ok, data = pcall(function()
\t\treturn store:GetAsync("u_" .. player.UserId)
\tend)
\tif ok and type(data) == "table" then
\t\tcoins.Value = tonumber(data.Coins) or 0
\t\twins.Value = tonumber(data.Wins) or 0
\tend
end)

Players.PlayerRemoving:Connect(function(player)
\tlocal ls = player:FindFirstChild("leaderstats")
\tif not ls then return end
\tlocal payload = {
\t\tCoins = ls:FindFirstChild("Coins") and ls.Coins.Value or 0,
\t\tWins = ls:FindFirstChild("Wins") and ls.Wins.Value or 0,
\t}
\tpcall(function()
\t\tstore:SetAsync("u_" .. player.UserId, payload)
\tend)
end)
"""

COIN_TOUCH_LUA = """local Players = game:GetService("Players")
local coin = script.Parent
local debounce = false

coin.Touched:Connect(function(hit)
\tif debounce then return end
\tlocal player = Players:GetPlayerFromCharacter(hit.Parent)
\tif not player then return end
\tlocal ls = player:FindFirstChild("leaderstats")
\tlocal coins = ls and ls:FindFirstChild("Coins")
\tif not coins then return end

\tdebounce = true
\tcoins.Value += 1
\tcoin.Transparency = 1
\tcoin.CanCollide = false
\ttask.wait(5)
\tcoin.Transparency = 0
\tcoin.CanCollide = true
\tdebounce = false
end)
"""

KILL_BRICK_LUA = """local Players = game:GetService("Players")
local part = script.Parent

part.Touched:Connect(function(hit)
\tlocal humanoid = hit.Parent and hit.Parent:FindFirstChildOfClass("Humanoid")
\tif humanoid and humanoid.Health > 0 then
\t\thumanoid.Health = 0
\tend
end)
"""

HUD_CLIENT_LUA = """local Players = game:GetService("Players")
local player = Players.LocalPlayer
local playerGui = player:WaitForChild("PlayerGui")

local screenGui = Instance.new("ScreenGui")
screenGui.Name = "CoinHUD"
screenGui.ResetOnSpawn = false
screenGui.Parent = playerGui

local label = Instance.new("TextLabel")
label.Size = UDim2.new(0, 180, 0, 42)
label.Position = UDim2.new(0, 16, 0, 16)
label.BackgroundColor3 = Color3.fromRGB(28, 25, 23)
label.TextColor3 = Color3.fromRGB(245, 158, 11)
label.Font = Enum.Font.GothamBold
label.TextSize = 18
label.Text = "Coins: 0"
label.Parent = screenGui

local ls = player:WaitForChild("leaderstats")
local coins = ls:WaitForChild("Coins")
label.Text = "Coins: " .. tostring(coins.Value)
coins.Changed:Connect(function(val)
\tlabel.Text = "Coins: " .. tostring(val)
end)
"""

EXAMPLES = [
    # --- Main: concise chat ---
    main_ex("hello", [{"role": "assistant", "content": "Hello! Ask me to inspect your place, explain a script, or build something in Roblox Studio."}]),
    main_ex("hej", [{"role": "assistant", "content": "Hej! Vad vill du bygga eller kolla i Roblox Studio?"}]),

    # --- Main: read-only inspection ---
    main_ex(
        "Show me the workspace hierarchy",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "get_tree", {"root": "Workspace", "max_depth": 3})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "get_tree", "content": "Workspace [Workspace]\n  Baseplate [Part]\n  SpawnLocation [SpawnLocation]"},
            {"role": "assistant", "content": "Here is `Workspace`:\n```text\nWorkspace\n  Baseplate [Part]\n  SpawnLocation [SpawnLocation]\n```"},
        ],
    ),
    main_ex(
        "What is inside @ServerScriptService/RoundManager?",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "read_script", {"path": "ServerScriptService/RoundManager", "start_line": 1, "end_line": 120})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "read_script", "content": "1: local Players = game:GetService(\"Players\")\n2: print(\"RoundManager ready\")"},
            {"role": "assistant", "content": "`ServerScriptService/RoundManager` currently just gets `Players` and prints `\"RoundManager ready\"`."},
        ],
    ),

    # --- Main: delegate leaderboard (EN + SV) ---
    main_ex(
        "Add a Coins leaderboard script in ServerScriptService",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_worker", {"task": "Create ServerScriptService/Leaderstats (Script) that creates a leaderstats Folder with an IntValue named Coins starting at 0 when players join."})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_worker", "content": "Created `ServerScriptService/Leaderstats` (Script) with `leaderstats.Coins` (syntax OK)."},
            {"role": "assistant", "content": "Done! Created `ServerScriptService/Leaderstats` to track each player's `Coins`."},
        ],
    ),
    main_ex(
        "skapa en leaderboard script",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_worker", {"task": "Create ServerScriptService/Leaderstats (Script) that adds a leaderstats Folder with an IntValue named Coins (default 0) on Players.PlayerAdded."})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_worker", "content": "Created `ServerScriptService/Leaderstats` (Script) with `leaderstats.Coins` (syntax OK)."},
            {"role": "assistant", "content": "Klart! Skapade `ServerScriptService/Leaderstats` som spårar `Coins` för varje spelare."},
        ],
    ),
    main_ex(
        "Add a Coins and Wins leaderboard that saves with DataStoreService",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_worker", {"task": "Create ServerScriptService/Leaderstats with Coins and Wins IntValues and DataStoreService saving/loading wrapped in pcall."})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_worker", "content": "Created `ServerScriptService/Leaderstats` with Coins & Wins and pcall-wrapped DataStoreService save/load (syntax OK)."},
            {"role": "assistant", "content": "Done! Created `ServerScriptService/Leaderstats` with `Coins`, `Wins`, and `DataStoreService` persistence."},
        ],
    ),
    main_ex(
        "Make a glowing anchored neon part named Beacon in Workspace",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_worker", {"task": "Create an anchored Neon Part named Beacon in Workspace at [0, 6, 0] with bright amber color [245, 158, 11]."})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_worker", "content": "Created `Workspace/Beacon` [Part] (Anchored=true, Material=Neon, Color=[245,158,11])."},
            {"role": "assistant", "content": "Done! Added anchored amber neon part `Workspace/Beacon`."},
        ],
    ),
    main_ex(
        "Create a coin pickup part in Workspace",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "run_worker", {"task": "Create a yellow anchored Coin Part in Workspace and attach a child Script that awards +1 leaderstats.Coins on Touched with a 5s respawn using task.wait."})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "run_worker", "content": "Created `Workspace/Coin` [Part] and `Workspace/Coin/CollectScript` (Script, syntax OK)."},
            {"role": "assistant", "content": "Done! Added `Workspace/Coin` with `Workspace/Coin/CollectScript` (+1 Coin, 5s respawn)."},
        ],
    ),

    # --- Worker: clean Roblox Luau + short summaries ---
    worker_ex(
        "Task: Create ServerScriptService/Leaderstats (Script) that creates a leaderstats Folder with an IntValue named Coins starting at 0 when players join.",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "search_scripts", {"query": "leaderstats"})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "search_scripts", "content": "(no matches for 'leaderstats')"},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_2", "write_script", {"path": "ServerScriptService/Leaderstats", "class_name": "Script", "source": LEADERSTATS_LUA})]},
            {"role": "tool", "tool_call_id": "call_2", "name": "write_script", "content": "Wrote 295 chars to ServerScriptService/Leaderstats (syntax OK)"},
            {"role": "assistant", "content": "Created `ServerScriptService/Leaderstats` (Script) with `leaderstats.Coins` (syntax OK)."},
        ],
    ),
    worker_ex(
        "Task: Create ServerScriptService/Leaderstats with Coins and Wins IntValues and DataStoreService saving/loading wrapped in pcall.",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "write_script", {"path": "ServerScriptService/Leaderstats", "class_name": "Script", "source": LEADERSTATS_SAVE_LUA})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "write_script", "content": "Wrote 910 chars to ServerScriptService/Leaderstats (syntax OK)"},
            {"role": "assistant", "content": "Created `ServerScriptService/Leaderstats` with Coins & Wins and pcall-wrapped DataStoreService save/load (syntax OK)."},
        ],
    ),
    worker_ex(
        "Task: Create an anchored Neon Part named Beacon in Workspace at [0, 6, 0] with bright amber color [245, 158, 11].",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "create_instance", {"parent": "Workspace", "class_name": "Part", "name": "Beacon", "properties": {"Anchored": True, "Material": "Neon", "Color": [245, 158, 11], "Position": [0, 6, 0], "Size": [3, 6, 3]}})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "create_instance", "content": "Created Workspace/Beacon [Part]"},
            {"role": "assistant", "content": "Created `Workspace/Beacon` [Part] (Anchored=true, Material=Neon, Color=[245,158,11])."},
        ],
    ),
    worker_ex(
        "Task: Create a yellow anchored Coin Part in Workspace and attach a child Script that awards +1 leaderstats.Coins on Touched with a 5s respawn using task.wait.",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "create_instance", {"parent": "Workspace", "class_name": "Part", "name": "Coin", "properties": {"Anchored": True, "CanCollide": False, "Shape": "Cylinder", "Material": "Neon", "Color": [255, 210, 40], "Position": [0, 3, 10], "Size": [1, 2, 2]}})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "create_instance", "content": "Created Workspace/Coin [Part]"},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_2", "write_script", {"path": "Workspace/Coin/CollectScript", "class_name": "Script", "source": COIN_TOUCH_LUA})]},
            {"role": "tool", "tool_call_id": "call_2", "name": "write_script", "content": "Wrote 408 chars to Workspace/Coin/CollectScript (syntax OK)"},
            {"role": "assistant", "content": "Created `Workspace/Coin` [Part] and `Workspace/Coin/CollectScript` (Script, syntax OK)."},
        ],
    ),
    worker_ex(
        "Task: Create a kill brick Part named Lava in Workspace that sets Humanoid.Health to 0 on touch.",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "create_instance", {"parent": "Workspace", "class_name": "Part", "name": "Lava", "properties": {"Anchored": True, "Material": "Neon", "Color": [239, 68, 68], "Position": [0, 1, -12], "Size": [8, 1, 8]}})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "create_instance", "content": "Created Workspace/Lava [Part]"},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_2", "write_script", {"path": "Workspace/Lava/KillScript", "class_name": "Script", "source": KILL_BRICK_LUA})]},
            {"role": "tool", "tool_call_id": "call_2", "name": "write_script", "content": "Wrote 191 chars to Workspace/Lava/KillScript (syntax OK)"},
            {"role": "assistant", "content": "Created `Workspace/Lava` [Part] and `Workspace/Lava/KillScript` (Script, syntax OK)."},
        ],
    ),
    worker_ex(
        "Task: Create a Coins HUD LocalScript in StarterPlayer/StarterPlayerScripts that displays leaderstats.Coins using ScreenGui and UDim2.new.",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "write_script", {"path": "StarterPlayer/StarterPlayerScripts/CoinHUD", "class_name": "LocalScript", "source": HUD_CLIENT_LUA})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "write_script", "content": "Wrote 610 chars to StarterPlayer/StarterPlayerScripts/CoinHUD (syntax OK)"},
            {"role": "assistant", "content": "Created `StarterPlayer/StarterPlayerScripts/CoinHUD` (LocalScript, syntax OK)."},
        ],
    ),
    # --- Worker: self-correction on SYNTAX ERROR ---
    worker_ex(
        "Task: Fix the syntax error in ServerScriptService/BrokenScript.",
        [
            {"role": "assistant", "content": "", "tool_calls": [tc("call_1", "read_script", {"path": "ServerScriptService/BrokenScript"})]},
            {"role": "tool", "tool_call_id": "call_1", "name": "read_script", "content": "1: local function greet(name)\n2:     print(\"Hi \" .. name)"},
            {"role": "assistant", "content": "", "tool_calls": [tc("call_2", "edit_script", {"path": "ServerScriptService/BrokenScript", "find": "    print(\"Hi \" .. name)", "replace": "    print(\"Hi \" .. name)\nend"})]},
            {"role": "tool", "tool_call_id": "call_2", "name": "edit_script", "content": "Edited ServerScriptService/BrokenScript (syntax OK)"},
            {"role": "assistant", "content": "Fixed missing `end` in `ServerScriptService/BrokenScript` (syntax OK)."},
        ],
    ),
]

out_path = Path(__file__).parent / "roblox_harness_v1.jsonl"
with out_path.open("w", encoding="utf-8") as f:
    for ex in EXAMPLES:
        f.write(json.dumps(ex, ensure_ascii=False) + "\n")

print(f"Wrote {len(EXAMPLES)} training examples to {out_path}")
