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
