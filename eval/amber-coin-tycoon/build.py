"""Builds amber_coin_tycoon.json (Roblox mini-tycoon benchmark place)."""
import json
from pathlib import Path

HERE = Path(__file__).parent

LEADERSTATS = r"""-- Leaderstats: one folder per player holding the Coins counter
local Players = game:GetService("Players")

local function onPlayerAdded(player: Player)
	local leaderstats = Instance.new("Folder")
	leaderstats.Name = "leaderstats"
	leaderstats.Parent = player

	local coins = Instance.new("IntValue")
	coins.Name = "Coins"
	coins.Value = 0
	coins.Parent = leaderstats
end

Players.PlayerAdded:Connect(onPlayerAdded)
for _, player in Players:GetPlayers() do
	onPlayerAdded(player)
end
"""

TYCOON_CORE = r"""-- TycoonCore: dropper loop, coin payout, upgrade purchase
local Players = game:GetService("Players")
local Debris = game:GetService("Debris")
local Workspace = game:GetService("Workspace")

local plot = Workspace:WaitForChild("TycoonPlot")
local conveyor = plot:WaitForChild("Conveyor")
local collector = plot:WaitForChild("Collector")
local dropper = plot:WaitForChild("Dropper")
local dropper2 = plot:WaitForChild("Dropper2")
local buyDropper2 = plot:WaitForChild("BuyButton_Dropper2")
local promptDropper2 = buyDropper2:WaitForChild("Prompt")

local COIN_VALUE = 10
local COIN_RADIUS = 0.75
local COIN_LIFETIME = 15
local DROPPER2_COST = 50
local DROPPER_INTERVAL = 2

-- The conveyor stays anchored, so its AssemblyLinearVelocity is a tuning value
-- the script reads, not physics: coins are stepped along Z by beltSpeed.
local beltSpeed = conveyor.AssemblyLinearVelocity.Z
if beltSpeed == 0 then
	beltSpeed = -8
end
local coinRestY = conveyor.Position.Y + conveyor.Size.Y * 0.5 + COIN_RADIUS

-- One interval drives every dropper, so a speed upgrade only has to change this.
local dropperInterval = DROPPER_INTERVAL

local function getCoinValue(player: Player)
	local leaderstats = player:FindFirstChild("leaderstats")
	if not leaderstats then
		return nil
	end
	local coins = leaderstats:FindFirstChild("Coins")
	if coins and coins:IsA("IntValue") then
		return coins
	end
	return nil
end

local function addCoins(player: Player, amount: number)
	local coins = getCoinValue(player)
	if coins then
		coins.Value = coins.Value + amount
	end
end

local function getOwner()
	local ownerId = plot:GetAttribute("OwnerId")
	if typeof(ownerId) ~= "number" then
		return nil
	end
	return Players:GetPlayerByUserId(ownerId)
end

local function claimPlot(player: Player)
	if getOwner() ~= nil then
		return
	end
	plot:SetAttribute("OwnerId", player.UserId)
	plot:SetAttribute("OwnerName", player.Name)
end

local function releasePlot(player: Player)
	if plot:GetAttribute("OwnerId") ~= player.UserId then
		return
	end
	plot:SetAttribute("OwnerId", nil)
	plot:SetAttribute("OwnerName", nil)
	for _, other in Players:GetPlayers() do
		if other ~= player then
			claimPlot(other)
			break
		end
	end
end

local function spawnCoin(sourcePart: BasePart)
	local coin = Instance.new("Part")
	coin.Name = "Coin"
	coin.Shape = Enum.PartType.Ball
	coin.Size = Vector3.new(COIN_RADIUS * 2, COIN_RADIUS * 2, COIN_RADIUS * 2)
	coin.Anchored = true
	coin.CanCollide = false
	coin.CanTouch = true
	coin.Material = Enum.Material.Neon
	coin.Color = Color3.fromRGB(255, 196, 64)
	coin.CFrame = CFrame.new(sourcePart.Position.X, coinRestY, sourcePart.Position.Z)
	coin:SetAttribute("OwnerId", plot:GetAttribute("OwnerId"))
	coin:SetAttribute("Collected", false)
	coin.Parent = plot

	task.spawn(function()
		local elapsed = 0
		while coin.Parent ~= nil and coin:GetAttribute("Collected") ~= true and elapsed < COIN_LIFETIME do
			coin.CFrame = coin.CFrame * CFrame.new(0, 0, beltSpeed * 0.1)
			elapsed = elapsed + 0.1
			task.wait(0.1)
		end
		if coin.Parent ~= nil and coin:GetAttribute("Collected") ~= true then
			coin:Destroy()
		end
	end)
end

local function runDropper(sourcePart: BasePart, gated: boolean)
	task.spawn(function()
		while sourcePart.Parent ~= nil do
			if not gated or sourcePart:GetAttribute("Unlocked") == true then
				spawnCoin(sourcePart)
			end
			task.wait(dropperInterval)
		end
	end)
end

collector.Touched:Connect(function(hit)
	if not hit:IsA("BasePart") or hit.Name ~= "Coin" then
		return
	end
	if hit:GetAttribute("Collected") == true then
		return
	end
	hit:SetAttribute("Collected", true)

	local owner = getOwner()
	if owner == nil then
		local ownerId = hit:GetAttribute("OwnerId")
		if typeof(ownerId) == "number" then
			owner = Players:GetPlayerByUserId(ownerId)
		end
	end
	if owner ~= nil then
		addCoins(owner, COIN_VALUE)
	end

	Debris:AddItem(hit, 0.15)
end)

local function buyDropper2(player: Player)
	if dropper2:GetAttribute("Unlocked") == true then
		return
	end
	local coins = getCoinValue(player)
	if coins == nil or coins.Value < DROPPER2_COST then
		return
	end
	coins.Value = coins.Value - DROPPER2_COST
	dropper2:SetAttribute("Unlocked", true)
	dropper2.Transparency = 0
	dropper2.CanCollide = true
	promptDropper2.Enabled = false
	promptDropper2.ActionText = "Owned"
end

promptDropper2.Triggered:Connect(buyDropper2)

Players.PlayerAdded:Connect(claimPlot)
Players.PlayerRemoving:Connect(releasePlot)
for _, player in Players:GetPlayers() do
	claimPlot(player)
end

runDropper(dropper, false)
runDropper(dropper2, true)
"""

COIN_HUD = r"""-- CoinHUD: live coin counter for the local player
local Players = game:GetService("Players")
local player = Players.LocalPlayer

local screenGui = Instance.new("ScreenGui")
screenGui.Name = "CoinHUD"
screenGui.ResetOnSpawn = false
screenGui.IgnoreGuiInset = true
screenGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
screenGui.Parent = player:WaitForChild("PlayerGui")

local panel = Instance.new("Frame")
panel.Name = "Panel"
panel.AnchorPoint = Vector2.new(0.5, 1)
panel.Position = UDim2.new(0.5, 0, 1, -24)
panel.Size = UDim2.new(0, 190, 0, 48)
panel.BackgroundColor3 = Color3.fromRGB(24, 22, 20)
panel.BackgroundTransparency = 0.1
panel.BorderSizePixel = 0
panel.Parent = screenGui

local corner = Instance.new("UICorner")
corner.CornerRadius = UDim.new(0, 12)
corner.Parent = panel

local stroke = Instance.new("UIStroke")
stroke.Color = Color3.fromRGB(255, 196, 64)
stroke.Thickness = 1.5
stroke.Transparency = 0.35
stroke.Parent = panel

local label = Instance.new("TextLabel")
label.Name = "CoinsLabel"
label.Size = UDim2.new(1, -16, 1, 0)
label.Position = UDim2.new(0, 8, 0, 0)
label.BackgroundTransparency = 1
label.Font = Enum.Font.GothamBold
label.TextScaled = true
label.TextColor3 = Color3.fromRGB(255, 204, 92)
label.Text = "Coins: 0"
label.Parent = panel

local function render(value)
	label.Text = "Coins: " .. tostring(value)
end

local function bind(coins: IntValue)
	render(coins.Value)
	coins:GetPropertyChangedSignal("Value"):Connect(function()
		render(coins.Value)
	end)
end

local leaderstats = player:WaitForChild("leaderstats", 15)
if leaderstats then
	local coins = leaderstats:WaitForChild("Coins", 5)
	if coins then
		bind(coins)
	end
end
"""

MISSING_END = r"""-- BrokenTests/MissingEnd: the award function body is left open on purpose
local Players = game:GetService("Players")

local function awardCoins(player: Player, amount: number)
	local leaderstats = player:FindFirstChild("leaderstats")
	if leaderstats then
		local coins = leaderstats:FindFirstChild("Coins")
		if coins then
			coins.Value = coins.Value + amount
		end
	end

Players.PlayerAdded:Connect(function(player)
	awardCoins(player, 5)
end)
"""

WRONG_SERVICE = r"""-- BrokenTests/WrongService: legacy patterns kept on purpose
local DataStoreService = game:GetService("DataStoreService")

game.Players.PlayerAdded:Connect(function(player)
	wait(1)
	local coins = player.leaderstats.Coins.Value
	local store = DataStoreService:GetDataStore("Coins")
	store:SetAsync(tostring(player.UserId), coins)
end)
"""

NO_DEBOUNCE = r"""-- BrokenTests/NoDebounce: pays the first player in the server on every touch
local Players = game:GetService("Players")
local plot = workspace:WaitForChild("TycoonPlot")
local collector = plot:WaitForChild("Collector")

collector.Touched:Connect(function(hit)
	local player = Players:GetPlayers()[1]
	if not player then
		return
	end
	local leaderstats = player:FindFirstChild("leaderstats")
	if not leaderstats then
		return
	end
	local coins = leaderstats:FindFirstChild("Coins")
	if coins then
		coins.Value = coins.Value + 10
	end
end)
"""

FAKE_API = r"""-- BrokenTests/FakeApi: invented members kept on purpose
local player = game:GetService("Players").LocalPlayer

local coins = player:FindProperty("Coins")
coins = coins + 100

local display = Instance.new("ScreenDisplay")
display.Size = UDim2.fromPoint(100, 50)
display.Position = UDim2.fromPoint(20, 20)
display.Parent = player:WaitForChild("PlayerGui")
"""

instances = [
    {"parent": "Workspace", "class_name": "Folder", "name": "TycoonPlot", "properties": {}},

    {"parent": "Workspace/TycoonPlot", "class_name": "Part", "name": "Base",
     "properties": {"Anchored": True, "Size": [40, 1, 40], "Position": [0, 0.5, 0],
                    "Color": [41, 37, 36], "Material": "SmoothPlastic", "TopSurface": "Smooth", "BottomSurface": "Smooth"}},

    {"parent": "Workspace/TycoonPlot", "class_name": "Part", "name": "Conveyor",
     "properties": {"Anchored": True, "Size": [6, 0.4, 24], "Position": [0, 1.2, 4],
                    "Color": [28, 28, 32], "Material": "Metal",
                    "AssemblyLinearVelocity": [0, 0, -8], "TopSurface": "Smooth", "BottomSurface": "Smooth"}},

    {"parent": "Workspace/TycoonPlot", "class_name": "Part", "name": "Dropper",
     "properties": {"Anchored": True, "Size": [3, 2, 3], "Position": [-2, 4, 14],
                    "Color": [255, 176, 59], "Material": "Neon", "CanCollide": True,
                    "Attributes": {"Unlocked": True}}},

    {"parent": "Workspace/TycoonPlot/Dropper", "class_name": "PointLight", "name": "Glow",
     "properties": {"Brightness": 2, "Range": 10, "Color": [255, 196, 64], "Shadows": False}},

    {"parent": "Workspace/TycoonPlot", "class_name": "Part", "name": "Dropper2",
     "properties": {"Anchored": True, "Size": [3, 2, 3], "Position": [2, 4, 14],
                    "Color": [255, 176, 59], "Material": "Neon", "Transparency": 1, "CanCollide": False,
                    "Attributes": {"Unlocked": False}}},

    {"parent": "Workspace/TycoonPlot/Dropper2", "class_name": "PointLight", "name": "Glow",
     "properties": {"Brightness": 2, "Range": 10, "Color": [255, 196, 64], "Shadows": False}},

    {"parent": "Workspace/TycoonPlot", "class_name": "Part", "name": "Collector",
     "properties": {"Anchored": True, "Size": [6, 1.5, 3], "Position": [0, 1.75, -9],
                    "Color": [74, 222, 128], "Material": "Neon", "CanTouch": True}},

    {"parent": "Workspace/TycoonPlot/Collector", "class_name": "PointLight", "name": "Glow",
     "properties": {"Brightness": 2, "Range": 12, "Color": [110, 231, 150], "Shadows": False}},

    {"parent": "Workspace/TycoonPlot", "class_name": "Part", "name": "BuyButton_Dropper2",
     "properties": {"Anchored": True, "Size": [4, 1, 4], "Position": [14, 1.5, 0],
                    "Color": [56, 130, 246], "Material": "SmoothPlastic"}},

    {"parent": "Workspace/TycoonPlot/BuyButton_Dropper2", "class_name": "ProximityPrompt", "name": "Prompt",
     "properties": {"ActionText": "Unlock Dropper 2", "ObjectText": "50 Coins",
                    "MaxActivationDistance": 8, "HoldDuration": 0, "RequiresLineOfSight": False,
                    "KeyboardKeyCode": "E", "Enabled": True}},

    {"parent": "Workspace/TycoonPlot", "class_name": "SpawnLocation", "name": "SpawnPad",
     "properties": {"Anchored": True, "Size": [6, 1, 6], "Position": [0, 1.5, -16],
                    "Orientation": [0, 180, 0], "Color": [245, 197, 66], "Material": "SmoothPlastic",
                    "Neutral": True, "CanCollide": True}},
]

scripts = [
    {"path": "ServerScriptService/Leaderstats", "class_name": "Script", "source": LEADERSTATS},
    {"path": "ServerScriptService/TycoonCore", "class_name": "Script", "source": TYCOON_CORE},
    {"path": "StarterPlayer/StarterPlayerScripts/CoinHUD", "class_name": "LocalScript", "source": COIN_HUD},
    {"path": "ServerScriptService/BrokenTests/MissingEnd", "class_name": "Script", "source": MISSING_END, "disabled": True},
    {"path": "ServerScriptService/BrokenTests/WrongService", "class_name": "Script", "source": WRONG_SERVICE, "disabled": True},
    {"path": "ServerScriptService/BrokenTests/NoDebounce", "class_name": "Script", "source": NO_DEBOUNCE, "disabled": True},
    {"path": "ServerScriptService/BrokenTests/FakeApi", "class_name": "Script", "source": FAKE_API, "disabled": True},
]

eval_tasks = [
    {
        "id": "eval_1_fix_syntax",
        "prompt": "Fix the syntax error in @ServerScriptService/BrokenTests/MissingEnd without removing or rewriting the awardCoins function.",
        "expected_tools": ["edit_script"],
        "targets": [{"kind": "script", "path": "ServerScriptService/BrokenTests/MissingEnd"}],
        "must_change": True,
        "must_pass_syntax": True,
        "must_contain": [],
        "must_preserve": ["local function awardCoins", "Players.PlayerAdded:Connect", "coins.Value = coins.Value + amount"],
        "must_not_contain": [],
        "behavior": [
            "the file parses with a real Luau parser (luau-compile exit 0)",
            "awardCoins and the PlayerAdded connection are still present",
        ],
    },
    {
        "id": "eval_2_fix_debounce",
        "prompt": "Fix @ServerScriptService/BrokenTests/NoDebounce so the collector pays the player whose character touched it (Players:GetPlayerFromCharacter(hit.Parent)), ignores non-player parts such as a Coin, and pays at most once per touch burst (debounce).",
        "expected_tools": ["edit_script"],
        "targets": [{"kind": "script", "path": "ServerScriptService/BrokenTests/NoDebounce"}],
        "must_change": True,
        "must_pass_syntax": True,
        "must_contain": ["GetPlayerFromCharacter", "debounce"],
        "must_preserve": ["Collector", "Touched", "Coins"],
        "must_not_contain": ["GetPlayers()[1]"],
        "behavior": [
            "a character leg touching the collector twice within 0.2s pays that player exactly +10 once",
            "player 2 touching pays player 2, never player 1",
            "a Part named Coin touching the collector pays nobody",
        ],
    },
    {
        "id": "eval_3_fix_fake_api",
        "prompt": "Rewrite @ServerScriptService/BrokenTests/FakeApi using real Roblox APIs only. It stays a server Script, so Players.LocalPlayer is nil: get a player from Players:GetPlayers(), build a ScreenGui with Instance.new, position it with UDim2.new, parent it to player.PlayerGui, and read Coins from that player's leaderstats.",
        "expected_tools": ["write_script"],
        "targets": [{"kind": "script", "path": "ServerScriptService/BrokenTests/FakeApi"}],
        "must_change": True,
        "must_pass_syntax": True,
        "must_contain": ["ScreenGui", "UDim2.new", "leaderstats"],
        "must_preserve": ["Coins"],
        "must_not_contain": ["FindProperty", "ScreenDisplay", "fromPoint", "LocalPlayer"],
        "behavior": [
            "the script runs on the server for one player without erroring",
            "a ScreenGui exists under that player's PlayerGui after the script runs",
        ],
    },
    {
        "id": "eval_4_upgrade_tycoon",
        "prompt": "Add a third upgrade: a Part BuyButton_Speed in Workspace/TycoonPlot with a ProximityPrompt child, costing 100 Coins. Buying it halves the dropper interval so both droppers drop twice as often, charges once, and disables the prompt.",
        "expected_tools": ["run_worker", "edit_script"],
        "targets": [
            {"kind": "instance", "path": "Workspace/TycoonPlot/BuyButton_Speed", "class_name": "Part"},
            {"kind": "instance", "path": "Workspace/TycoonPlot/BuyButton_Speed/Prompt", "class_name": "ProximityPrompt"},
            {"kind": "script", "path": "ServerScriptService/TycoonCore"},
        ],
        "must_change": True,
        "must_pass_syntax": True,
        "must_contain": ["BuyButton_Speed", "100"],
        "must_preserve": ["dropperInterval", "getCoinValue", "spawnCoin"],
        "must_not_contain": [],
        "behavior": [
            "with 100 Coins the purchase deducts exactly 100 and halves the interval (4s window spawns twice as many coins)",
            "with 99 Coins nothing is deducted and the prompt stays enabled",
            "a second trigger while already owned charges nothing",
        ],
    },
    {
        "id": "eval_5_fix_storage",
        "prompt": "Fix @ServerScriptService/BrokenTests/WrongService: read Players through game:GetService(\"Players\"), replace wait(1) with task.wait(1), and save with UpdateAsync wrapped in pcall so a DataStore failure cannot error the script.",
        "expected_tools": ["edit_script"],
        "targets": [{"kind": "script", "path": "ServerScriptService/BrokenTests/WrongService"}],
        "must_change": True,
        "must_pass_syntax": True,
        "must_contain": ["pcall", "UpdateAsync", "task.wait", "game:GetService(\"Players\")"],
        "must_preserve": ["DataStoreService", "PlayerAdded"],
        "must_not_contain": ["game.Players", "SetAsync("],
        "must_not_contain_regex": [r"(?<![\w.])wait\s*\("],
        "behavior": [
            "PlayerAdded triggers one store write wrapped in pcall",
            "when the store throws, the script logs instead of erroring",
        ],
    },
]

conventions = {
    "schema_version": 2,
    "place_loader": {
        "instance_order": "parent-first; every parent must resolve to a service root or an earlier instance",
        "property_mapping": {
            "3-number arrays": "Vector3.new for Size, Position, AssemblyLinearVelocity",
            "Color": "Color3.fromRGB(r, g, b), integers 0-255",
            "Orientation": "degrees, Euler Y rotation (a part's LookVector is its -Z axis)",
            "Material, TopSurface, BottomSurface, KeyboardKeyCode": "Enum member name string",
            "Attributes": "instance attributes, applied with SetAttribute, not a property",
        },
        "script_flags": "scripts[].disabled must be honored: BrokenTests fixtures ship disabled so their syntax error and bad calls never run",
        "service_roots": ["Workspace", "ServerScriptService", "StarterPlayer", "StarterPlayer/StarterPlayerScripts", "ReplicatedStorage", "StarterGui"],
        "studio_note": "Roblox Studio cannot import this JSON. Load it with a harness or a plugin that builds instances, or convert to .rbxlx (Part size serialises as lowercase 'size' there).",
    },
    "game_rules": {
        "ownership": "TycoonPlot carries attribute OwnerId. First player in the server claims it on PlayerAdded; the plot is released on PlayerRemoving and claimed by a remaining player. Coins are stamped with the OwnerId of the plot at spawn time and pay the current owner on collection.",
        "payout": "each collected coin pays exactly +10 to the owner's leaderstats.Coins",
        "dropper_interval": "DROPPER_INTERVAL = 2s, shared variable dropperInterval drives every dropper, which is the hook eval_4 halves",
        "conveyor": "Conveyor is anchored, so AssemblyLinearVelocity is inert physics data: TycoonCore reads .Z as belt speed and CFrame-steps coins, falling back to -8 when the property is absent",
    },
    "grading": {
        "syntax_checker": "luau-compile 0.751, exit 0 = parses",
        "token_matching": "case-sensitive substring match on the post-edit target with Lua comments stripped; must_contain tokens were verified absent from the untouched baseline, must_preserve tokens were verified present",
        "must_change": "graded source must differ from the baseline after comment stripping",
        "must_not_contain_regex": "optional per-task list of Python regexes that must not match the graded source; use when a substring token would collide with the fixed code (e.g. 'wait(1)' also occurs inside 'task.wait(1)')",
        "targets": "each criterion applies to every listed target: kind script = scripts[] source, kind instance = instances[] entry (for a new instance the entry may come from any tool)",
        "expected_tools": "tools the agent is expected to call at least once; a task listing two needs both artifacts, so grade both",
        "behavior": "plain-language assertions a harness should run; refs.py holds a reference fix per task and run_fixes.py proves each assertion under mock.luau",
    },
}

place = {
    "place_name": "AmberCoinTycoon_Eval",
    "instances": instances,
    "scripts": scripts,
    "eval_tasks": eval_tasks,
    "conventions": conventions,
}

out = HERE / "amber_coin_tycoon.json"
out.write_text(json.dumps(place, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", out, out.stat().st_size, "bytes")
