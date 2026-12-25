-- BrokenTests/FakeApi: real APIs, server-side player lookup
    local Players = game:GetService("Players")

    local player = Players:GetPlayers()[1]
    if not player then
    	return
    end

    local leaderstats = player:WaitForChild("leaderstats")
    local coins = leaderstats:WaitForChild("Coins")

    local screenGui = Instance.new("ScreenGui")
    screenGui.Name = "CoinDisplay"
    screenGui.Parent = player:WaitForChild("PlayerGui")

    local label = Instance.new("TextLabel")
    label.Name = "CoinsLabel"
    label.Size = UDim2.new(0, 180, 0, 44)
    label.Position = UDim2.new(0, 20, 0, 20)
    label.Text = "Coins: " .. tostring(coins.Value)
    label.Parent = screenGui
    