-- BrokenTests/WrongService: legacy patterns kept on purpose
local DataStoreService = game:GetService("DataStoreService")

game.Players.PlayerAdded:Connect(function(player)
	wait(1)
	local coins = player.leaderstats.Coins.Value
	local store = DataStoreService:GetDataStore("Coins")
	store:SetAsync(tostring(player.UserId), coins)
end)
