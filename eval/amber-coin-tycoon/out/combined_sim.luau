-- mock.luau: minimal offline Roblox runtime (instances, signals, scheduler)
-- Runs the benchmark scripts under plain `luau` so their logic can be exercised
-- without Studio. Only the surface the tycoon scripts touch is implemented.

H = {}
H.clock = 0
H.waiters = {}
H.logs = {}
H.services = {}
H.players = {}
H.localPlayer = nil

function H.log(line)
	table.insert(H.logs, string.format("[%6.2f] %s", H.clock, line))
end

-- ---------------------------------------------------------------- primitives
Vector3 = {}
function Vector3.new(x, y, z) return {X = x or 0, Y = y or 0, Z = z or 0} end
Vector2 = {}
function Vector2.new(x, y) return {X = x or 0, Y = y or 0} end
UDim = {}
function UDim.new(s, o) return {Scale = s or 0, Offset = o or 0} end
UDim2 = {}
function UDim2.new(xs, xo, ys, yo)
	return {X = UDim.new(xs, xo), Y = UDim.new(ys, yo)}
end
Color3 = {}
function Color3.fromRGB(r, g, b) return {R = r, G = g, B = b} end

local CFRAME_MUL = {__mul = function(a, b)
	if type(b) == "table" and b.p then
		return setmetatable({p = {X = a.p.X + b.p.X, Y = a.p.Y + b.p.Y, Z = a.p.Z + b.p.Z}}, getmetatable(a))
	end
	return {X = a.p.X + b.X, Y = a.p.Y + b.Y, Z = a.p.Z + b.Z}
end}
CFrame = {}
function CFrame.new(x, y, z)
	if type(x) == "table" then return setmetatable({p = {X = x.X, Y = x.Y, Z = x.Z}}, CFRAME_MUL) end
	return setmetatable({p = {X = x or 0, Y = y or 0, Z = z or 0}}, CFRAME_MUL)
end

Enum = setmetatable({}, {__index = function(_, kind)
	return setmetatable({}, {__index = function(_, item) return kind .. "." .. item end})
end})

-- -------------------------------------------------------------------- signals
local Signal = {}
Signal.__index = Signal
function Signal.new() return setmetatable({handlers = {}, name = "?"}, Signal) end
function Signal:Connect(fn)
	table.insert(self.handlers, fn)
	return {Disconnect = function() end}
end
function Signal:Fire(...)
	for _, fn in ipairs(self.handlers) do
		task.spawn(fn, ...)
	end
end

-- ------------------------------------------------------------------- task api
task = {}
function task.wait(t)
	local co = coroutine.running()
	if not co then error("task.wait called outside a coroutine") end
	table.insert(H.waiters, {co = co, wake = H.clock + (t or 0)})
	coroutine.yield()
end
function task.spawn(fn, ...)
	local co = coroutine.create(fn)
	local ok, err = coroutine.resume(co, ...)
	if not ok then error("task.spawn error: " .. tostring(err), 0) end
	return co
end
function task.delay(t, fn, ...)
	local args = {...}
	task.spawn(function()
		task.wait(t)
		fn(table.unpack(args))
	end)
end

function H.run(untilTime)
	while true do
		local best, bi = nil, nil
		for i, w in ipairs(H.waiters) do
			if w.wake <= untilTime and (best == nil or w.wake < best) then
				best = w.wake
				bi = i
			end
		end
		if bi == nil then break end
		local w = table.remove(H.waiters, bi)
		if w.wake > H.clock then H.clock = w.wake end
		local ok, err = coroutine.resume(w.co)
		if not ok then error("coroutine error at t=" .. H.clock .. ": " .. tostring(err), 0) end
	end
	H.clock = untilTime
end

-- ------------------------------------------------------------------ instances
local KNOWN = {
	Folder = true, IntValue = true, StringValue = true, Part = true, SpawnLocation = true,
	PointLight = true, ProximityPrompt = true, ScreenGui = true, Frame = true, TextLabel = true,
	UICorner = true, UIStroke = true, Model = true, Humanoid = true, Service = true, Player = true,
	DataStoreService = true, Debris = true, Workspace = true, Players = true, HttpService = true, PlayerGui = true,
	ReplicatedStorage = true, StarterPlayer = true, StarterGui = true, ServerScriptService = true,
}

local ISA = {
	Part = {"BasePart", "Instance"},
	SpawnLocation = {"Part", "BasePart", "Instance"},
	IntValue = {"ValueBase", "Instance"},
	StringValue = {"ValueBase", "Instance"},
	Folder = {"Instance"},
	PointLight = {"Instance"},
	ProximityPrompt = {"Instance"},
	ScreenGui = {"LayerCollector", "GuiBase2d", "Instance"},
	Frame = {"GuiObject", "Instance"},
	TextLabel = {"GuiObject", "GuiObjectBase", "Instance"},
	UICorner = {"UiBase", "Instance"},
	UIStroke = {"UiBase", "Instance"},
	Model = {"PVInstance", "Instance"},
	Player = {"Instance"},
	Service = {"Instance"},
}
local function isA(className, wanted)
	if className == wanted or wanted == "Instance" then return true end
	for _, parent in ipairs(ISA[className] or {}) do
		if parent == wanted then return true end
	end
	return false
end

local METHODS = {}
local INST = {}
INST.__index = function(t, k)
	if k == "LocalPlayer" then return H.localPlayer end
	local m = METHODS[k]
	if m then return m end
	local ev = rawget(t, "events")[k]
	if ev then return ev end
	local p = rawget(t, "props")[k]
	if p ~= nil then return p end
	-- child lookup by name, so dot indexing like player.leaderstats.Coins works
	for _, c in ipairs(rawget(t, "childList")) do
		if c.Name == k then return c end
	end
	return nil
end

INST.__newindex = function(t, k, v)
	if k == "Parent" then
		local old = rawget(t, "props").Parent
		if old then
			for i, c in ipairs(old.childList) do
				if c == t then table.remove(old.childList, i) break end
			end
		end
		rawget(t, "props").Parent = v
		if v then
			table.insert(v.childList, t)
		end
		return
	end
	if k == "Name" then
		rawget(t, "props").Name = v
		t.Name = v
		return
	end
	if k == "CFrame" then
		rawget(t, "props").CFrame = v
		rawget(t, "props").Position = {X = v.p.X, Y = v.p.Y, Z = v.p.Z}
		if H.onCFrame then H.onCFrame(t, v) end
		return
	end
	if k == "Value" then
		rawget(t, "props").Value = v
		local s = rawget(t, "pcs")["Value"]
		if s then s:Fire(v) end
		return
	end
	rawget(t, "props")[k] = v
end

function METHODS.FindFirstChild(self, name)
	for _, c in ipairs(self.childList) do
		if c.Name == name then return c end
	end
	return nil
end
function METHODS.WaitForChild(self, name, _timeout)
	local c = METHODS.FindFirstChild(self, name)
	if not c then H.log("WaitForChild MISSING: " .. self.Name .. "." .. name) end
	return c
end
function METHODS.IsA(self, cls) return isA(self.ClassName, cls) end
function METHODS.SetAttribute(self, k, v) self.attrs[k] = v end
function METHODS.GetAttribute(self, k) return self.attrs[k] end
function METHODS.GetChildren(self) return self.childList end
function METHODS.GetPropertyChangedSignal(self, k)
	local s = self.pcs[k]
	if not s then
		s = Signal.new()
		s.name = k
		self.pcs[k] = s
	end
	return s
end
function METHODS.Destroy(self)
	local parent = self.props.Parent
	if parent then
		for i, c in ipairs(parent.childList) do
			if c == self then table.remove(parent.childList, i) break end
		end
	end
	self.props.Parent = nil
	self.destroyed = true
	H.log("destroy " .. self.Name)
end

function H.make(className, name)
	assert(KNOWN[className], "Instance.new: '" .. tostring(className) .. "' is not a valid Roblox class")
	if className == "Part" then H.spawns = (H.spawns or 0) + 1 end
	local t = setmetatable({
		ClassName = className, Name = name or className, childList = {}, attrs = {},
		props = {}, pcs = {}, events = {}, destroyed = false,
	}, INST)
	if className == "Part" or className == "SpawnLocation" then
		t.events.Touched = Signal.new()
		t.props.Size = {X = 4, Y = 1, Z = 2}
		t.props.Position = {X = 0, Y = 0, Z = 0}
		t.props.CFrame = CFrame.new(0, 0, 0)
		t.props.Transparency = 0
		t.props.Anchored = false
		t.props.CanCollide = true
		t.props.CanTouch = true
		t.props.AssemblyLinearVelocity = {X = 0, Y = 0, Z = 0}
	elseif className == "ProximityPrompt" then
		t.events.Triggered = Signal.new()
		t.props.Enabled = true
	elseif className == "IntValue" or className == "StringValue" then
		t.props.Value = className == "IntValue" and 0 or ""
	elseif className == "Player" then
		t.events.CharacterAdded = Signal.new()
		t.events.ChildAdded = Signal.new()
	elseif className == "Service" or className == "Players" or className == "Workspace" then
		t.events.PlayerAdded = Signal.new()
		t.events.PlayerRemoving = Signal.new()
		t.events.ChildAdded = Signal.new()
	end
	return t
end

Instance = {}
function Instance.new(className, parent)
	local t = H.make(className)
	if parent then t.Parent = parent end
	return t
end

-- -------------------------------------------------------------------- services
H.services.Workspace = H.make("Workspace", "Workspace")
H.services.Players = H.make("Players", "Players")
H.services.Debris = H.make("Service", "Debris")
H.services.ReplicatedStorage = H.make("Service", "ReplicatedStorage")
H.services.ServerScriptService = H.make("Service", "ServerScriptService")
H.services.StarterGui = H.make("Service", "StarterGui")
H.services.HttpService = H.make("Service", "HttpService")
H.services.DataStoreService = H.make("Service", "DataStoreService")

local gameObj = setmetatable({}, {__index = function(_, k)
	if H.services[k] then return H.services[k] end
	error("game." .. tostring(k) .. " is not a service in this mock")
end})
game = gameObj
function gameObj.GetService(_, name)
	if not H.services[name] then
		error("GetService(" .. tostring(name) .. ") not mocked")
	end
	return H.services[name]
end
workspace = H.services.Workspace

function H.services.Debris:AddItem(inst, delayTime)
	task.spawn(function()
		task.wait(delayTime or 0)
		if not inst.destroyed then inst:Destroy() end
	end)
end

-- Players API
local PlayersService = H.services.Players
function PlayersService:GetPlayers() return H.players end
function PlayersService:GetPlayerByUserId(id)
	for _, p in ipairs(H.players) do
		if p.UserId == id then return p end
	end
	return nil
end
function PlayersService:GetPlayerFromCharacter(model)
	for _, p in ipairs(H.players) do
		if p.Character == model then return p end
	end
	return nil
end

local STORE_METHODS = {
	UpdateAsync = function(self, key, transform)
		local newValue = transform(self.data[key])
		self.data[key] = newValue
		H.writes = (H.writes or 0) + 1
		return newValue
	end,
	SetAsync = function(self, key, value)
		self.data[key] = value
		H.writes = (H.writes or 0) + 1
	end,
	GetAsync = function(self, key) return self.data[key] end,
}
H.stores = {}
function H.services.DataStoreService:GetDataStore(name)
	if H.throwOnStore then error("DataStore request failed") end
	if not H.stores[name] then
		H.stores[name] = setmetatable({data = {}, name = name}, {__index = STORE_METHODS})
	end
	return H.stores[name]
end

function warn(...)
	H.warns = (H.warns or 0) + 1
end

function H.addPlayer(name, userId)
	local p = H.make("Player", name)
	p.UserId = userId
	p.Parent = PlayersService
	p.Character = nil
	local gui = Instance.new("PlayerGui", p)
	gui.Name = "PlayerGui"
	table.insert(H.players, p)
	return p
end

-- ------------------------------------------------------------ place from JSON
function H.build(spec)
	local paths = {}
	for _, s in ipairs(spec) do
		local inst = Instance.new(s.class)
		inst.Name = s.name
		for k, v in pairs(s.props) do
			if k ~= "Attributes" then inst[k] = v end
		end
		if s.attrs then
			for k, v in pairs(s.attrs) do inst:SetAttribute(k, v) end
		end
		local parent
		if s.class == "Service" then
			parent = H.services[s.name]
		else
			parent = paths[s.parent] or (H.services[s.parent])
			assert(parent, "unresolved parent " .. tostring(s.parent))
		end
		inst.Parent = parent
		paths[(s.parent and (s.parent .. "/") or "") .. s.name] = inst
	end
	return paths
end

H.objects = {}

-- tiny AABB contact helper: a Coin that reaches a Collector fires Touched on it
H.onCFrame = function(part, cf)
	if part.Name ~= "Coin" then return end
	local plot = part.props.Parent
	if not plot then return end
	local half = part.props.Size or {X = 4, Y = 1, Z = 2}
	for _, c in ipairs(plot.childList) do
		if c.Name == "Collector" and c.ClassName == "Part" then
			local cp, cs = c.props.Position, c.props.Size
			local dx = math.abs(cf.p.X - cp.X)
			local dy = math.abs(cf.p.Y - cp.Y)
			local dz = math.abs(cf.p.Z - cp.Z)
			if dx <= cs.X / 2 + half.X / 2 and dy <= cs.Y / 2 + half.Y / 2
				and dz <= cs.Z / 2 + half.Z / 2 then
				c.events.Touched:Fire(part)
			end
		end
	end
end

H.build({
{parent = "Workspace", class = "Folder", name = "TycoonPlot", props = {}},
{parent = "Workspace/TycoonPlot", class = "Part", name = "Base", props = {Anchored = true, Size = Vector3.new(40, 1, 40), Position = Vector3.new(0, 0.5, 0), Color = Color3.fromRGB(41, 37, 36), Material = "SmoothPlastic", TopSurface = "Smooth", BottomSurface = "Smooth"}},
{parent = "Workspace/TycoonPlot", class = "Part", name = "Conveyor", props = {Anchored = true, Size = Vector3.new(6, 0.4, 24), Position = Vector3.new(0, 1.2, 4), Color = Color3.fromRGB(28, 28, 32), Material = "Metal", AssemblyLinearVelocity = Vector3.new(0, 0, -8), TopSurface = "Smooth", BottomSurface = "Smooth"}},
{parent = "Workspace/TycoonPlot", class = "Part", name = "Dropper", props = {Anchored = true, Size = Vector3.new(3, 2, 3), Position = Vector3.new(-2, 4, 14), Color = Color3.fromRGB(255, 176, 59), Material = "Neon", CanCollide = true}, attrs = {Unlocked = true}},
{parent = "Workspace/TycoonPlot/Dropper", class = "PointLight", name = "Glow", props = {Brightness = 2, Range = 10, Color = Color3.fromRGB(255, 196, 64), Shadows = false}},
{parent = "Workspace/TycoonPlot", class = "Part", name = "Dropper2", props = {Anchored = true, Size = Vector3.new(3, 2, 3), Position = Vector3.new(2, 4, 14), Color = Color3.fromRGB(255, 176, 59), Material = "Neon", Transparency = 1, CanCollide = false}, attrs = {Unlocked = false}},
{parent = "Workspace/TycoonPlot/Dropper2", class = "PointLight", name = "Glow", props = {Brightness = 2, Range = 10, Color = Color3.fromRGB(255, 196, 64), Shadows = false}},
{parent = "Workspace/TycoonPlot", class = "Part", name = "Collector", props = {Anchored = true, Size = Vector3.new(6, 1.5, 3), Position = Vector3.new(0, 1.75, -9), Color = Color3.fromRGB(74, 222, 128), Material = "Neon", CanTouch = true}},
{parent = "Workspace/TycoonPlot/Collector", class = "PointLight", name = "Glow", props = {Brightness = 2, Range = 12, Color = Color3.fromRGB(110, 231, 150), Shadows = false}},
{parent = "Workspace/TycoonPlot", class = "Part", name = "BuyButton_Dropper2", props = {Anchored = true, Size = Vector3.new(4, 1, 4), Position = Vector3.new(14, 1.5, 0), Color = Color3.fromRGB(56, 130, 246), Material = "SmoothPlastic"}},
{parent = "Workspace/TycoonPlot/BuyButton_Dropper2", class = "ProximityPrompt", name = "Prompt", props = {ActionText = "Unlock Dropper 2", ObjectText = "50 Coins", MaxActivationDistance = 8, HoldDuration = 0, RequiresLineOfSight = false, KeyboardKeyCode = "E", Enabled = true}},
{parent = "Workspace/TycoonPlot", class = "SpawnLocation", name = "SpawnPad", props = {Anchored = true, Size = Vector3.new(6, 1, 6), Position = Vector3.new(0, 1.5, -16), Orientation = {0, 180, 0}, Color = Color3.fromRGB(245, 197, 66), Material = "SmoothPlastic", Neutral = true, CanCollide = true}}
})

H.primaryPlayer = H.addPlayer("Tester", 1001)
H.localPlayer = H.primaryPlayer


-- ==== ServerScriptService/Leaderstats ====
-- Leaderstats: one folder per player holding the Coins counter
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



-- ==== ServerScriptService/TycoonCore ====
-- TycoonCore: dropper loop, coin payout, upgrade purchase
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



-- ==== StarterPlayer/StarterPlayerScripts/CoinHUD ====
-- CoinHUD: live coin counter for the local player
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


-- scenario.luau: drive the tycoon under the mock runtime and assert behaviour
local Players = game:GetService("Players")
local plot = workspace:WaitForChild("TycoonPlot")
local collector = plot:WaitForChild("Collector")
local dropper2 = plot:WaitForChild("Dropper2")
local prompt = plot:WaitForChild("BuyButton_Dropper2"):WaitForChild("Prompt")
local player = H.primaryPlayer

local failures = 0
local function check(cond, msg)
	print((cond and "PASS  " or "FAIL  ") .. msg)
	if not cond then failures = failures + 1 end
end

local leaderstats = player:FindFirstChild("leaderstats")
local coins = leaderstats and leaderstats:FindFirstChild("Coins")
check(coins ~= nil and coins:IsA("IntValue"), "leaderstats.Coins exists for the first player")
check(coins ~= nil and coins.Value == 0, "Coins starts at 0")

local payouts = {}
coins:GetPropertyChangedSignal("Value"):Connect(function(v)
	table.insert(payouts, {t = H.clock, v = v})
end)
H.spawns = 0

H.run(12)
print(string.format("        t=12 coins=%d spawned=%d payouts=%d", coins.Value, H.spawns, #payouts))
check(H.spawns >= 6, "dropper spawned coins every 2s (>=6 in 12s)")
check(coins.Value == 50, "50 coins earned in 12s (5 payouts x 10)")
local perPayout = true
for i = 2, #payouts do
	if payouts[i].v - payouts[i - 1].v ~= 10 then perPayout = false end
end
check(perPayout, "every payout is exactly +10")

-- purchase the second dropper
local vBefore = coins.Value
prompt.Triggered:Fire(player)
check(coins.Value == vBefore - 50, "dropper2 purchase deducted 50 coins")
H.run(12.5)
check(dropper2:GetAttribute("Unlocked") == true, "dropper2 flipped to Unlocked")
check(dropper2.Transparency == 0, "dropper2 became visible")
check(prompt.Enabled == false, "prompt disabled after purchase")

-- buying again must not charge twice
local before = coins.Value
prompt.Triggered:Fire(player)
H.run(13)
if coins.Value == before then
	check(true, "second prompt trigger does not charge again")
else
	check(before - coins.Value == 50 and false, "second prompt trigger charged again")
end

-- double trigger on one coin must pay once
H.run(20)
local liveCoin = nil
for _, c in ipairs(plot:GetChildren()) do
	if c.Name == "Coin" then liveCoin = c break end
end
check(liveCoin ~= nil, "a live Coin part exists on the plot")
if liveCoin then
	local v0 = coins.Value
	collector.Touched:Fire(liveCoin)
	collector.Touched:Fire(liveCoin)
	check(coins.Value == v0 + 10, "collector debounce: one coin pays exactly once (+10)")
end

-- a character part touching the collector must not pay
local leg = H.make("Part", "LeftLeg")
local legV0 = coins.Value
collector.Touched:Fire(leg)
check(coins.Value == legV0, "non-coin part touching the collector pays nothing")

-- second player late-joins
local player2 = H.addPlayer("Second", 1002)
Players.PlayerAdded:Fire(player2)
H.run(21)
check(player2:FindFirstChild("leaderstats") ~= nil, "PlayerAdded handler built leaderstats for player 2")
local plotOwner = plot:GetAttribute("OwnerId")
check(plotOwner == player.UserId, "plot stays with the first owner while they are in the server")

H.run(40)
print(string.format("        t=40 coins=%d spawned=%d", coins.Value, H.spawns))
check(H.spawns >= 12, "two droppers running after purchase (>=12 spawns by t=40)")
check(coins.Value > 150, "income rate roughly doubled after dropper2")

-- HUD picked up the live value
local gui = player:WaitForChild("PlayerGui")
local hud = gui and gui:FindFirstChild("CoinHUD")
local panel = hud and hud:FindFirstChild("Panel")
local label = panel and panel:FindFirstChild("CoinsLabel")
check(label ~= nil, "CoinHUD built ScreenGui/Panel/CoinsLabel inside PlayerGui")
if label then
	print("        HUD text: " .. tostring(label.Text))
	check(label.Text == "Coins: " .. tostring(coins.Value), "HUD label matches live coin count")
end

-- leaving player releases the plot
Players.PlayerRemoving:Fire(player)
H.run(41)
check(plot:GetAttribute("OwnerId") == player2.UserId, "plot re-claims to the remaining player on leave")

print("")
print("failures=" .. tostring(failures))
if failures > 0 then error("scenario failed", 0) end
