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

    local buyButtonSpeed = plot:WaitForChild("BuyButton_Speed")
    local promptSpeed = buyButtonSpeed:WaitForChild("Prompt")
    local SPEED_COST = 100
    local speedOwned = false

    promptSpeed.Triggered:Connect(function(player)
    	if speedOwned then
    		return
    	end
    	local owned = getCoinValue(player)
    	if owned == nil or owned.Value < SPEED_COST then
    		return
    	end
    	owned.Value = owned.Value - SPEED_COST
    	speedOwned = true
    	dropperInterval = dropperInterval / 2
    	promptSpeed.Enabled = false
    end)

Players.PlayerAdded:Connect(claimPlot)
Players.PlayerRemoving:Connect(releasePlot)
for _, player in Players:GetPlayers() do
	claimPlot(player)
end

runDropper(dropper, false)
runDropper(dropper2, true)
