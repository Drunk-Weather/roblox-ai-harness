-- BrokenTests/NoDebounce: fixed with a per-character debounce and a real player lookup
local Players = game:GetService("Players")
local plot = workspace:WaitForChild("TycoonPlot")
local collector = plot:WaitForChild("Collector")

local debounce = {}

collector.Touched:Connect(function(hit)
	local character = hit.Parent
	local player = Players:GetPlayerFromCharacter(character)
	if not player then
		return
	end
	if debounce[player] then
		return
	end
	debounce[player] = true
	local leaderstats = player:FindFirstChild("leaderstats")
	local coins = leaderstats and leaderstats:FindFirstChild("Coins")
	if coins then
		coins.Value = coins.Value + 10
	end
	task.wait(0.25)
	debounce[player] = nil
end)
