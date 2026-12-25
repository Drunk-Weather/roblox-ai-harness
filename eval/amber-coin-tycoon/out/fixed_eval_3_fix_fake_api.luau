-- BrokenTests/FakeApi: rewritten with real APIs
local Players = game:GetService("Players")
local player = Players.LocalPlayer

local leaderstats = player:WaitForChild("leaderstats")
local coins = leaderstats:WaitForChild("Coins")
coins.Value = coins.Value + 100

local screenGui = Instance.new("ScreenGui")
screenGui.Name = "CoinsDisplay"
screenGui.Parent = player:WaitForChild("PlayerGui")

local label = Instance.new("TextLabel")
label.Size = UDim2.new(0, 200, 0, 50)
label.Position = UDim2.new(0, 20, 0, 20)
label.Text = "Coins: " .. tostring(coins.Value)
label.Parent = screenGui
