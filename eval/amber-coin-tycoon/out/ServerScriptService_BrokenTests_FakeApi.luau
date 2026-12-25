-- BrokenTests/FakeApi: invented members kept on purpose
local player = game:GetService("Players").LocalPlayer

local coins = player:FindProperty("Coins")
coins = coins + 100

local display = Instance.new("ScreenDisplay")
display.Size = UDim2.fromPoint(100, 50)
display.Position = UDim2.fromPoint(20, 20)
display.Parent = player:WaitForChild("PlayerGui")
