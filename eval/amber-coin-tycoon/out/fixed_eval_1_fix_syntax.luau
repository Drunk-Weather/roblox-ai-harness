-- BrokenTests/MissingEnd: the award function body is left open on purpose
local Players = game:GetService("Players")

local function awardCoins(player: Player, amount: number)
	local leaderstats = player:FindFirstChild("leaderstats")
	if leaderstats then
		local coins = leaderstats:FindFirstChild("Coins")
		if coins then
			coins.Value = coins.Value + amount
		end
	end
end

Players.PlayerAdded:Connect(function(player)
	awardCoins(player, 5)
end)
