-- BrokenTests/WrongService: modern service access, protected save
    local Players = game:GetService("Players")
    local DataStoreService = game:GetService("DataStoreService")

    Players.PlayerAdded:Connect(function(player)
    	task.wait(1)
    	local coins = player.leaderstats.Coins.Value
    	local ok, err = pcall(function()
    		local store = DataStoreService:GetDataStore("Coins")
    		store:UpdateAsync(tostring(player.UserId), function(old)
    			return coins
    		end)
    	end)
    	if not ok then
    		warn("coin save failed: " .. tostring(err))
    	end
    end)
    