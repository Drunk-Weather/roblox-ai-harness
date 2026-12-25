/// Compact offline Roblox Luau API quick-reference (from Roblox/luau_corpus spec sheet).
/// Runs locally in Rust (<1 ms, zero Studio round-trip, zero prompt bloat until called).

const ENTRIES: &[(&str, &str)] = &[
    (
        "players",
        "Players = game:GetService(\"Players\")\n- Events: Players.PlayerAdded(player), Players.PlayerRemoving(player), player.CharacterAdded(char)\n- Helpers: Players:GetPlayers(), Players:GetPlayerFromCharacter(model), Players.LocalPlayer (LocalScript only)\n- Children: player:FindFirstChild(\"leaderstats\"), player:WaitForChild(\"PlayerGui\")",
    ),
    (
        "leaderstats",
        "Standard Roblox Leaderboard (Server Script in ServerScriptService):\nlocal Players = game:GetService(\"Players\")\nPlayers.PlayerAdded:Connect(function(player)\n  local ls = Instance.new(\"Folder\"); ls.Name = \"leaderstats\"; ls.Parent = player\n  local coins = Instance.new(\"IntValue\"); coins.Name = \"Coins\"; coins.Value = 0; coins.Parent = ls\nend)",
    ),
    (
        "datastoreservice",
        "DataStoreService = game:GetService(\"DataStoreService\")\nlocal store = DataStoreService:GetDataStore(\"PlayerData_v1\")\n- Always wrap in pcall: local ok, data = pcall(function() return store:GetAsync(\"u_\"..player.UserId) end)\n- Save: pcall(function() store:SetAsync(\"u_\"..player.UserId, {Coins=0}) end)\n- Note: Server Script only; Enable Studio Access to API Services in Game Settings.",
    ),
    (
        "remoteevent",
        "RemoteEvent (put in ReplicatedStorage):\n- Client->Server: remote:FireServer(arg) | Server: remote.OnServerEvent:Connect(function(player, arg) end)\n- Server->Client: remote:FireClient(player, arg) or :FireAllClients(arg) | Client: remote.OnClientEvent:Connect(function(arg) end)\n- Always validate client inputs on the server.",
    ),
    (
        "remotefunction",
        "RemoteFunction (put in ReplicatedStorage):\n- Client calls Server: local res = rf:InvokeServer(arg)\n- Server handles: rf.OnServerInvoke = function(player, arg) return result end",
    ),
    (
        "tweenservice",
        "TweenService = game:GetService(\"TweenService\")\nlocal info = TweenInfo.new(0.5, Enum.EasingStyle.Quad, Enum.EasingDirection.Out)\nlocal tween = TweenService:Create(part, info, {Position = Vector3.new(0,10,0), Transparency = 0.5})\ntween:Play()",
    ),
    (
        "userinputservice",
        "UserInputService = game:GetService(\"UserInputService\") (LocalScript only)\nUserInputService.InputBegan:Connect(function(input, gameProcessed)\n  if gameProcessed then return end\n  if input.KeyCode == Enum.KeyCode.E then ... end\nend)",
    ),
    (
        "runservice",
        "RunService = game:GetService(\"RunService\")\n- Server/Client loop: RunService.Heartbeat:Connect(function(dt) end)\n- Client pre-render: RunService.RenderStepped:Connect(function(dt) end)\n- Helpers: RunService:IsServer(), RunService:IsClient()",
    ),
    (
        "collectionservice",
        "CollectionService = game:GetService(\"CollectionService\")\n- Tag: CollectionService:AddTag(inst, \"Coin\")\n- Query: CollectionService:GetTagged(\"Coin\")\n- Watch: CollectionService:GetInstanceAddedSignal(\"Coin\"):Connect(function(inst) end)",
    ),
    (
        "proximityprompt",
        "ProximityPrompt (parent to a BasePart or Attachment):\nlocal p = Instance.new(\"ProximityPrompt\"); p.ActionText = \"Interact\"; p.ObjectText = \"Door\"; p.Parent = part\np.Triggered:Connect(function(player) end)",
    ),
    (
        "clickdetector",
        "ClickDetector (parent to a BasePart):\nlocal cd = Instance.new(\"ClickDetector\"); cd.MaxActivationDistance = 32; cd.Parent = part\ncd.MouseClick:Connect(function(player) end)",
    ),
    (
        "screengui",
        "ScreenGui (LocalScript in StarterPlayer/StarterPlayerScripts or put in StarterGui):\nlocal sg = Instance.new(\"ScreenGui\"); sg.ResetOnSpawn = false; sg.Parent = player:WaitForChild(\"PlayerGui\")\nlocal lbl = Instance.new(\"TextLabel\"); lbl.Size = UDim2.new(0,180,0,42); lbl.Position = UDim2.new(0,16,0,16)\nlbl.BackgroundColor3 = Color3.fromRGB(28,25,23); lbl.TextColor3 = Color3.fromRGB(245,158,11); lbl.Parent = sg",
    ),
    (
        "udim2",
        "UDim2 (GUI sizes/positions): UDim2.new(xScale, xOffset, yScale, yOffset) or UDim2.fromScale(0.5, 0.5) / UDim2.fromOffset(200, 50). Never use UDim2.fromPoint or Vector2NewSize.",
    ),
    (
        "color3",
        "Color3: Color3.fromRGB(255, 160, 20), Color3.fromHex(\"#F59E0B\"), Color3.new(1, 0.5, 0).",
    ),
    (
        "vector3",
        "Vector3: Vector3.new(x, y, z). Properties: part.Position, part.Size, part.AssemblyLinearVelocity.",
    ),
    (
        "cframe",
        "CFrame: CFrame.new(x, y, z) * CFrame.Angles(0, math.rad(90), 0). Pivot model: model:PivotTo(cframe).",
    ),
    (
        "humanoid",
        "Humanoid (inside character Model):\nlocal hum = char:FindFirstChildOfClass(\"Humanoid\")\nProperties: hum.Health, hum.MaxHealth, hum.WalkSpeed, hum.JumpPower (or JumpHeight)\nEvents: hum.Died:Connect(function() end)",
    ),
    (
        "touched",
        "BasePart.Touched (use debounce!):\nlocal debounce = false\npart.Touched:Connect(function(hit)\n  if debounce then return end\n  local plr = game:GetService(\"Players\"):GetPlayerFromCharacter(hit.Parent)\n  if not plr then return end\n  debounce = true; task.wait(1); debounce = false\nend)",
    ),
    (
        "task",
        "Modern task library (always prefer over deprecated wait/spawn/delay):\n- task.wait(seconds)\n- task.spawn(function() ... end)\n- task.delay(seconds, function() ... end)",
    ),
    (
        "debris",
        "Debris = game:GetService(\"Debris\")\nDebris:AddItem(instance, 3) -- auto-destroys after 3 seconds without yielding.",
    ),
    (
        "pathfindingservice",
        "PathfindingService = game:GetService(\"PathfindingService\")\nlocal path = PathfindingService:CreatePath()\nlocal ok = pcall(function() path:ComputeAsync(startPos, endPos) end)\nif ok and path.Status == Enum.PathStatus.Success then\n  for _, wp in ipairs(path:GetWaypoints()) do hum:MoveTo(wp.Position); hum.MoveToFinished:Wait() end\nend",
    ),
    (
        "instance",
        "Instance helpers:\n- inst:FindFirstChild(\"Name\") (safe, nil if missing)\n- inst:FindFirstChildOfClass(\"Humanoid\")\n- inst:WaitForChild(\"Name\", 5)\n- inst:GetChildren(), inst:GetDescendants(), inst:IsA(\"BasePart\"), inst:Clone(), inst:Destroy()",
    ),
    (
        "harness",
        "Harness tips: create Scripts in ServerScriptService, LocalScripts in StarterPlayer/StarterPlayerScripts, shared RemoteEvents/Modules in ReplicatedStorage. Write/edit scripts automatically run a loadstring syntax check.",
    ),
];

pub fn lookup(query: &str) -> String {
    let q = query.trim().to_lowercase();
    if q.is_empty() || q == "list" || q == "help" {
        let names: Vec<&str> = ENTRIES.iter().map(|(k, _)| *k).collect();
        return format!("Available api_help topics: {}", names.join(", "));
    }

    let mut matches = Vec::new();
    for (key, doc) in ENTRIES {
        if key.contains(&q) || q.contains(key) || doc.to_lowercase().contains(&q) {
            matches.push(*doc);
            if matches.len() >= 3 {
                break;
            }
        }
    }

    if matches.is_empty() {
        let names: Vec<&str> = ENTRIES.iter().map(|(k, _)| *k).collect();
        format!(
            "No exact match for '{query}'. Available topics: {}",
            names.join(", ")
        )
    } else {
        matches.join("\n\n---\n")
    }
}
