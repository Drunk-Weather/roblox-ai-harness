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
