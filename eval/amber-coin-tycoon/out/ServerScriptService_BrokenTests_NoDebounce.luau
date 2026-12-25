-- BrokenTests/NoDebounce: pays the first player in the server on every touch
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
