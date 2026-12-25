"""Reference fixes for every eval task, shared by validate.py and run_fixes.py.

baseline is injected by the caller so the fixes track the emitted place.
"""

place_src = None
baseline = {}


def build_refs(baseline):
    FIX = {}
    FIX["eval_1_fix_syntax"] = baseline["ServerScriptService/BrokenTests/MissingEnd"].replace(
        "\t\t\tcoins.Value = coins.Value + amount\n\t\tend\n\tend\n\nPlayers.PlayerAdded",
        "\t\t\tcoins.Value = coins.Value + amount\n\t\tend\n\tend\nend\n\nPlayers.PlayerAdded")

    FIX["eval_2_fix_debounce"] = r"""-- BrokenTests/NoDebounce: pays the player whose character touched it, once per burst
    local Players = game:GetService("Players")
    local plot = workspace:WaitForChild("TycoonPlot")
    local collector = plot:WaitForChild("Collector")

    local debounce = {}

    collector.Touched:Connect(function(hit)
    	local player = Players:GetPlayerFromCharacter(hit.Parent)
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
    """

    FIX["eval_3_fix_fake_api"] = r"""-- BrokenTests/FakeApi: real APIs, server-side player lookup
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
    """

    FIX["eval_4_upgrade_tycoon"] = baseline["ServerScriptService/TycoonCore"].replace(
        "promptDropper2.Triggered:Connect(buyDropper2)",
        '''promptDropper2.Triggered:Connect(buyDropper2)

    local buyButtonSpeed = plot:WaitForChild("BuyButton_Speed")
    local promptSpeed = buyButtonSpeed:WaitForChild("Prompt")
    local SPEED_COST = 100
    local speedOwned = false

    promptSpeed.Triggered:Connect(function(player)
    	if speedOwned then
    		return
    	end
    	local owned = getCoinValue(player)
    	if owned == nil or owned.Value < SPEED_COST then
    		return
    	end
    	owned.Value = owned.Value - SPEED_COST
    	speedOwned = true
    	dropperInterval = dropperInterval / 2
    	promptSpeed.Enabled = false
    end)''')

    FIX["eval_5_fix_storage"] = r"""-- BrokenTests/WrongService: modern service access, protected save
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
    """

    # the instance eval_4's reference solution adds
    FIX_EXTRA_INSTANCES = {
        "eval_4_upgrade_tycoon": [
            {"parent": "Workspace/TycoonPlot", "class_name": "Part", "name": "BuyButton_Speed",
             "properties": {"Anchored": True, "Size": [4, 1, 4], "Position": [14, 1.5, -8],
                            "Color": [236, 72, 153], "Material": "SmoothPlastic"}},
            {"parent": "Workspace/TycoonPlot/BuyButton_Speed", "class_name": "ProximityPrompt", "name": "Prompt",
             "properties": {"ActionText": "Double Dropper Speed", "ObjectText": "100 Coins",
                            "MaxActivationDistance": 8, "HoldDuration": 0, "Enabled": True}},
        ],
    }

    return FIX, FIX_EXTRA_INSTANCES
