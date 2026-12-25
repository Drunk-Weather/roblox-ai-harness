-- RobloxAIHarness.lua
-- Embedded auto-installed Studio plugin for Roblox AI Harness (Warm Amber Workbench)
-- Connects to the local harness HTTP bridge at http://localhost:28842

local HttpService = game:GetService("HttpService")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
local Selection = game:GetService("Selection")
local LogService = game:GetService("LogService")

local BRIDGE_URL = "http://localhost:28842"

-- Warm Amber Workbench palette
local C_BG       = Color3.fromRGB(28, 25, 23)    -- #1C1917
local C_CARD     = Color3.fromRGB(41, 37, 36)    -- #292524
local C_BORDER   = Color3.fromRGB(68, 64, 60)    -- #44403C
local C_AMBER    = Color3.fromRGB(245, 158, 11)  -- #F59E0B
local C_CREAM    = Color3.fromRGB(245, 245, 244) -- #F5F5F4
local C_MUTED    = Color3.fromRGB(168, 162, 158) -- #A8A29E
local C_GREEN    = Color3.fromRGB(16, 185, 129)  -- #10B981
local C_RED      = Color3.fromRGB(239, 68, 68)   -- #EF4444
local C_USER_BG  = Color3.fromRGB(55, 48, 43)
local C_TOOL_BG  = Color3.fromRGB(66, 48, 20)

-- Console log ring buffer
local consoleBuffer = {}
local MAX_CONSOLE = 100
LogService.MessageOut:Connect(function(msg, msgType)
	table.insert(consoleBuffer, "[" .. tostring(msgType.Name) .. "] " .. tostring(msg))
	if #consoleBuffer > MAX_CONSOLE then
		table.remove(consoleBuffer, 1)
	end
end)

-- Toolbar & DockWidget
local toolbar = plugin:CreateToolbar("AI Harness")
local toggleBtn = toolbar:CreateButton(
	"AI Chat",
	"Toggle Roblox AI Harness Warm Amber Chat",
	"rbxassetid://6031075938"
)
toggleBtn.ClickableWhenViewportHidden = true

local widgetInfo = DockWidgetPluginGuiInfo.new(
	Enum.InitialDockState.Right,
	true,
	false,
	360,
	520,
	280,
	320
)
local widget = plugin:CreateDockWidgetPluginGui("RobloxAIHarnessChat", widgetInfo)
widget.Title = "Roblox AI Harness"

toggleBtn.Click:Connect(function()
	widget.Enabled = not widget.Enabled
end)

-- Root Frame
local root = Instance.new("Frame")
root.Size = UDim2.new(1, 0, 1, 0)
root.BackgroundColor3 = C_BG
root.BorderSizePixel = 0
root.Parent = widget

-- Top Status Bar
local topBar = Instance.new("Frame")
topBar.Size = UDim2.new(1, 0, 0, 38)
topBar.BackgroundColor3 = C_CARD
topBar.BorderSizePixel = 0
topBar.Parent = root

local topBorder = Instance.new("Frame")
topBorder.Size = UDim2.new(1, 0, 0, 2)
topBorder.Position = UDim2.new(0, 0, 1, -2)
topBorder.BackgroundColor3 = C_AMBER
topBorder.BorderSizePixel = 0
topBorder.Parent = topBar

local ledDot = Instance.new("Frame")
ledDot.Size = UDim2.new(0, 10, 0, 10)
ledDot.Position = UDim2.new(0, 12, 0.5, -5)
ledDot.BackgroundColor3 = C_RED
ledDot.BorderSizePixel = 0
ledDot.Parent = topBar
local ledCorner = Instance.new("UICorner")
ledCorner.CornerRadius = UDim.new(1, 0)
ledCorner.Parent = ledDot

local statusLabel = Instance.new("TextLabel")
statusLabel.Size = UDim2.new(1, -158, 1, 0)
statusLabel.Position = UDim2.new(0, 30, 0, 0)
statusLabel.BackgroundTransparency = 1
statusLabel.Font = Enum.Font.GothamSemibold
statusLabel.TextSize = 12
statusLabel.TextColor3 = C_CREAM
statusLabel.TextXAlignment = Enum.TextXAlignment.Left
statusLabel.TextTruncate = Enum.TextTruncate.AtEnd
statusLabel.Text = "Connecting..."
statusLabel.Parent = topBar

local retryBtn = Instance.new("TextButton")
retryBtn.Size = UDim2.new(0, 50, 0, 24)
retryBtn.Position = UDim2.new(1, -122, 0.5, -12)
retryBtn.BackgroundColor3 = C_AMBER
retryBtn.TextColor3 = C_BG
retryBtn.Font = Enum.Font.GothamBold
retryBtn.TextSize = 11
retryBtn.Text = "Retry"
retryBtn.AutoButtonColor = true
retryBtn.Parent = topBar
local retryCorner = Instance.new("UICorner")
retryCorner.CornerRadius = UDim.new(0, 4)
retryCorner.Parent = retryBtn

local clearBtn = Instance.new("TextButton")
clearBtn.Size = UDim2.new(0, 56, 0, 24)
clearBtn.Position = UDim2.new(1, -66, 0.5, -12)
clearBtn.BackgroundColor3 = C_BORDER
clearBtn.TextColor3 = C_CREAM
clearBtn.Font = Enum.Font.GothamMedium
clearBtn.TextSize = 11
clearBtn.Text = "Clear"
clearBtn.AutoButtonColor = true
clearBtn.Parent = topBar
local clearCorner = Instance.new("UICorner")
clearCorner.CornerRadius = UDim.new(0, 4)
clearCorner.Parent = clearBtn

-- Message Feed
local scroll = Instance.new("ScrollingFrame")
scroll.Size = UDim2.new(1, -16, 1, -104)
scroll.Position = UDim2.new(0, 8, 0, 46)
scroll.BackgroundTransparency = 1
scroll.BorderSizePixel = 0
scroll.ScrollBarThickness = 5
scroll.ScrollBarImageColor3 = C_AMBER
scroll.AutomaticCanvasSize = Enum.AutomaticSize.Y
scroll.CanvasSize = UDim2.new(0, 0, 0, 0)
scroll.Parent = root

local listLayout = Instance.new("UIListLayout")
listLayout.Padding = UDim.new(0, 8)
listLayout.SortOrder = Enum.SortOrder.LayoutOrder
listLayout.Parent = scroll

local pad = Instance.new("UIPadding")
pad.PaddingBottom = UDim.new(0, 8)
pad.PaddingRight = UDim.new(0, 6)
pad.Parent = scroll

-- @Mention autocomplete popup (sits directly above inputBar)
local mentionPopup = Instance.new("Frame")
mentionPopup.Size = UDim2.new(1, -16, 0, 0)
mentionPopup.Position = UDim2.new(0, 8, 1, -56)
mentionPopup.AnchorPoint = Vector2.new(0, 1)
mentionPopup.AutomaticSize = Enum.AutomaticSize.Y
mentionPopup.BackgroundColor3 = C_CARD
mentionPopup.BorderSizePixel = 0
mentionPopup.Visible = false
mentionPopup.ZIndex = 10
mentionPopup.Parent = root
local mpCorner = Instance.new("UICorner")
mpCorner.CornerRadius = UDim.new(0, 6)
mpCorner.Parent = mentionPopup
local mpStroke = Instance.new("UIStroke")
mpStroke.Color = C_AMBER
mpStroke.Thickness = 1
mpStroke.Parent = mentionPopup
local mpLayout = Instance.new("UIListLayout")
mpLayout.Padding = UDim.new(0, 2)
mpLayout.SortOrder = Enum.SortOrder.LayoutOrder
mpLayout.Parent = mentionPopup
local mpPad = Instance.new("UIPadding")
mpPad.PaddingTop = UDim.new(0, 4)
mpPad.PaddingBottom = UDim.new(0, 4)
mpPad.PaddingLeft = UDim.new(0, 4)
mpPad.PaddingRight = UDim.new(0, 4)
mpPad.Parent = mentionPopup

-- Bottom Input Bar
local inputBar = Instance.new("Frame")
inputBar.Size = UDim2.new(1, -16, 0, 44)
inputBar.Position = UDim2.new(0, 8, 1, -52)
inputBar.BackgroundColor3 = C_CARD
inputBar.BorderSizePixel = 0
inputBar.Parent = root
local inputCorner = Instance.new("UICorner")
inputCorner.CornerRadius = UDim.new(0, 6)
inputCorner.Parent = inputBar
local inputStroke = Instance.new("UIStroke")
inputStroke.Color = C_BORDER
inputStroke.Thickness = 1
inputStroke.Parent = inputBar

local inputBox = Instance.new("TextBox")
inputBox.Size = UDim2.new(1, -76, 1, -8)
inputBox.Position = UDim2.new(0, 10, 0, 4)
inputBox.BackgroundTransparency = 1
inputBox.TextColor3 = C_CREAM
inputBox.PlaceholderColor3 = C_MUTED
inputBox.PlaceholderText = "Ask AI or type /tree, /ping..."
inputBox.Font = Enum.Font.Gotham
inputBox.TextSize = 13
inputBox.TextXAlignment = Enum.TextXAlignment.Left
inputBox.ClearTextOnFocus = false
inputBox.TextWrapped = true
inputBox.Text = ""
inputBox.Parent = inputBar

local sendBtn = Instance.new("TextButton")
sendBtn.Size = UDim2.new(0, 56, 0, 30)
sendBtn.Position = UDim2.new(1, -62, 0.5, -15)
sendBtn.BackgroundColor3 = C_AMBER
sendBtn.TextColor3 = C_BG
sendBtn.Font = Enum.Font.GothamBold
sendBtn.TextSize = 12
sendBtn.Text = "Send"
sendBtn.Parent = inputBar
local sendCorner = Instance.new("UICorner")
sendCorner.CornerRadius = UDim.new(0, 5)
sendCorner.Parent = sendBtn

local resolveInstance -- forward declaration for clickable chat links

-- Helper: Escape RichText special chars
local function escapeRichText(s)
	s = string.gsub(s, "&", "&amp;")
	s = string.gsub(s, "<", "&lt;")
	s = string.gsub(s, ">", "&gt;")
	return s
end

-- Helper: Convert basic inline markdown (**bold**, `code`, # headings) to Roblox RichText
local function mdProseToRichText(text)
	local outLines = {}
	for line in string.gmatch(text .. "\n", "([^\n]*)\n") do
		local esc = escapeRichText(line)
		local h3 = string.match(esc, "^###%s+(.+)$")
		local h2 = string.match(esc, "^##%s+(.+)$")
		local h1 = string.match(esc, "^#%s+(.+)$")
		if h3 then
			table.insert(outLines, "<b><font color='#F59E0B'>" .. h3 .. "</font></b>")
		elseif h2 then
			table.insert(outLines, "<b><font size='14' color='#F59E0B'>" .. h2 .. "</font></b>")
		elseif h1 then
			table.insert(outLines, "<b><font size='15' color='#F5F5F4'>" .. h1 .. "</font></b>")
		else
			esc = string.gsub(esc, "%*%*(.-)%*%*", "<b>%1</b>")
			esc = string.gsub(esc, "`([^`]+)`", "<font face='Code' color='#F59E0B'>%1</font>")
			esc = string.gsub(esc, "^%s*[-*]%s+", "• ")
			table.insert(outLines, esc)
		end
	end
	return table.concat(outLines, "\n")
end

-- Helper: Split message into { { kind="prose"|"code", lang="", text="" }, ... }
local function splitMarkdownBlocks(content)
	local blocks = {}
	local inCode = false
	local lang = ""
	local buf = {}
	for line in string.gmatch(content .. "\n", "([^\n]*)\n") do
		local fence = string.match(line, "^%s*```(.*)$")
		if fence ~= nil then
			if not inCode then
				local prose = table.concat(buf, "\n")
				if prose:match("%S") then
					table.insert(blocks, { kind = "prose", lang = "", text = prose })
				end
				buf = {}
				lang = fence:match("^%s*(.-)%s*$") or ""
				inCode = true
			else
				table.insert(blocks, { kind = "code", lang = lang, text = table.concat(buf, "\n") })
				buf = {}
				lang = ""
				inCode = false
			end
		else
			table.insert(buf, line)
		end
	end
	local tail = table.concat(buf, "\n")
	if inCode then
		table.insert(blocks, { kind = "code", lang = lang, text = tail })
	elseif tail:match("%S") then
		table.insert(blocks, { kind = "prose", lang = "", text = tail })
	end
	return blocks
end

-- Helper: Render messages
local function renderMessages(messages)
	for _, child in ipairs(scroll:GetChildren()) do
		if child:IsA("Frame") then
			child:Destroy()
		end
	end
	local C_CODE_BG = Color3.fromRGB(20, 18, 16)
	for idx, msg in ipairs(messages) do
		local role = msg.role or "assistant"
		local content = tostring(msg.content or "")

		local bubble = Instance.new("Frame")
		bubble.LayoutOrder = idx
		bubble.Size = UDim2.new(1, 0, 0, 0)
		bubble.AutomaticSize = Enum.AutomaticSize.Y
		bubble.BorderSizePixel = 0

		local corner = Instance.new("UICorner")
		corner.CornerRadius = UDim.new(0, 6)
		corner.Parent = bubble

		local bp = Instance.new("UIPadding")
		bp.PaddingTop = UDim.new(0, 6)
		bp.PaddingBottom = UDim.new(0, 6)
		bp.PaddingLeft = UDim.new(0, 9)
		bp.PaddingRight = UDim.new(0, 9)
		bp.Parent = bubble

		if role == "user" then
			bubble.BackgroundColor3 = C_USER_BG
			local lbl = Instance.new("TextLabel")
			lbl.Size = UDim2.new(1, 0, 0, 0)
			lbl.AutomaticSize = Enum.AutomaticSize.Y
			lbl.BackgroundTransparency = 1
			lbl.TextWrapped = true
			lbl.TextXAlignment = Enum.TextXAlignment.Left
			lbl.TextYAlignment = Enum.TextYAlignment.Top
			lbl.Font = Enum.Font.GothamSemibold
			lbl.TextSize = 13
			lbl.TextColor3 = C_CREAM
			lbl.Text = content
			lbl.Parent = bubble
		elseif role == "tool" then
			bubble.BackgroundColor3 = C_TOOL_BG
			local st = Instance.new("UIStroke")
			st.Color = C_AMBER
			st.Thickness = 1
			st.Transparency = 0.5
			st.Parent = bubble
			local lbl = Instance.new("TextLabel")
			lbl.Size = UDim2.new(1, 0, 0, 0)
			lbl.AutomaticSize = Enum.AutomaticSize.Y
			lbl.BackgroundTransparency = 1
			lbl.TextWrapped = true
			lbl.TextXAlignment = Enum.TextXAlignment.Left
			lbl.TextYAlignment = Enum.TextYAlignment.Top
			lbl.Font = Enum.Font.Code
			lbl.TextSize = 11
			lbl.TextColor3 = C_AMBER
			lbl.Text = content
			lbl.Parent = bubble
		else
			bubble.BackgroundColor3 = C_CARD
			local layout = Instance.new("UIListLayout")
			layout.Padding = UDim.new(0, 4)
			layout.SortOrder = Enum.SortOrder.LayoutOrder
			layout.Parent = bubble

			local blocks = splitMarkdownBlocks(content)
			for bIdx, b in ipairs(blocks) do
				if b.kind == "code" then
					local codeBox = Instance.new("Frame")
					codeBox.LayoutOrder = bIdx * 100
					codeBox.Size = UDim2.new(1, 0, 0, 0)
					codeBox.AutomaticSize = Enum.AutomaticSize.Y
					codeBox.BackgroundColor3 = C_CODE_BG
					codeBox.BorderSizePixel = 0
					local cc = Instance.new("UICorner")
					cc.CornerRadius = UDim.new(0, 5)
					cc.Parent = codeBox
					local cs = Instance.new("UIStroke")
					cs.Color = C_BORDER
					cs.Thickness = 1
					cs.Parent = codeBox
					local cp = Instance.new("UIPadding")
					cp.PaddingTop = UDim.new(0, 5)
					cp.PaddingBottom = UDim.new(0, 5)
					cp.PaddingLeft = UDim.new(0, 7)
					cp.PaddingRight = UDim.new(0, 7)
					cp.Parent = codeBox
					local cl = Instance.new("UIListLayout")
					cl.Padding = UDim.new(0, 2)
					cl.SortOrder = Enum.SortOrder.LayoutOrder
					cl.Parent = codeBox

					if b.lang ~= "" then
						local langLbl = Instance.new("TextLabel")
						langLbl.LayoutOrder = 1
						langLbl.Size = UDim2.new(1, 0, 0, 12)
						langLbl.BackgroundTransparency = 1
						langLbl.Font = Enum.Font.Code
						langLbl.TextSize = 9
						langLbl.TextColor3 = C_AMBER
						langLbl.TextXAlignment = Enum.TextXAlignment.Left
						langLbl.Text = string.upper(b.lang)
						langLbl.Parent = codeBox
					end

					local codeLbl = Instance.new("TextLabel")
					codeLbl.LayoutOrder = 2
					codeLbl.Size = UDim2.new(1, 0, 0, 0)
					codeLbl.AutomaticSize = Enum.AutomaticSize.Y
					codeLbl.BackgroundTransparency = 1
					codeLbl.Font = Enum.Font.Code
					codeLbl.TextSize = 11
					codeLbl.TextColor3 = C_CREAM
					codeLbl.TextXAlignment = Enum.TextXAlignment.Left
					codeLbl.TextYAlignment = Enum.TextYAlignment.Top
					codeLbl.TextWrapped = true
					codeLbl.RichText = false
					codeLbl.Text = b.text
					codeLbl.Parent = codeBox

					codeBox.Parent = bubble
				else
					local lbl = Instance.new("TextLabel")
					lbl.LayoutOrder = bIdx * 100
					lbl.Size = UDim2.new(1, 0, 0, 0)
					lbl.AutomaticSize = Enum.AutomaticSize.Y
					lbl.BackgroundTransparency = 1
					lbl.TextWrapped = true
					lbl.TextXAlignment = Enum.TextXAlignment.Left
					lbl.TextYAlignment = Enum.TextYAlignment.Top
					lbl.Font = Enum.Font.Gotham
					lbl.TextSize = 13
					lbl.TextColor3 = C_CREAM
					lbl.RichText = true
					lbl.Text = mdProseToRichText(b.text)
					lbl.Parent = bubble

					-- Auto-add clickable pills for any backticked `path/name` that exists in Studio
					local foundLinks = {}
					local seen = {}
					for token in string.gmatch(b.text, "`([^`]+)`") do
						if not seen[token] and #foundLinks < 6 then
							seen[token] = true
							local inst = nil
							if resolveInstance then
								inst = resolveInstance(token)
								if not inst and not string.find(token, "/", 1, true) then
									-- Check common nested services like StarterPlayerScripts
									local sp = game:FindFirstChild("StarterPlayer")
									if sp then
										inst = sp:FindFirstChild(token)
									end
								end
							end
							if inst and inst ~= game then
								table.insert(foundLinks, { label = token, inst = inst })
							end
						end
					end

					if #foundLinks > 0 then
						local linkRow = Instance.new("Frame")
						linkRow.LayoutOrder = bIdx * 100 + 1
						linkRow.Size = UDim2.new(1, 0, 0, 0)
						linkRow.AutomaticSize = Enum.AutomaticSize.Y
						linkRow.BackgroundTransparency = 1
						local rl = Instance.new("UIListLayout")
						rl.FillDirection = Enum.FillDirection.Horizontal
						rl.Wraps = true
						rl.Padding = UDim.new(0, 5)
						rl.Parent = linkRow

						for _, link in ipairs(foundLinks) do
							local isScript = link.inst:IsA("LuaSourceContainer")
							local pill = Instance.new("TextButton")
							pill.Size = UDim2.new(0, 0, 0, 20)
							pill.AutomaticSize = Enum.AutomaticSize.X
							pill.BackgroundColor3 = Color3.fromRGB(56, 42, 22)
							pill.BorderSizePixel = 0
							pill.Font = Enum.Font.Code
							pill.TextSize = 10
							pill.TextColor3 = C_AMBER
							pill.Text = (isScript and "Open " or "Select ") .. link.label
							pill.AutoButtonColor = true
							local pc = Instance.new("UICorner")
							pc.CornerRadius = UDim.new(0, 4)
							pc.Parent = pill
							local ps = Instance.new("UIStroke")
							ps.Color = C_AMBER
							ps.Thickness = 1
							ps.Transparency = 0.45
							ps.Parent = pill
							local pp = Instance.new("UIPadding")
							pp.PaddingLeft = UDim.new(0, 6)
							pp.PaddingRight = UDim.new(0, 6)
							pp.Parent = pill
							pill.MouseButton1Click:Connect(function()
								pcall(function()
									Selection:Set({ link.inst })
									if isScript then
										plugin:OpenScript(link.inst)
									end
								end)
							end)
							pill.Parent = linkRow
						end
						linkRow.Parent = bubble
					end
				end
			end
		end

		bubble.Parent = scroll
	end

	task.defer(function()
		scroll.CanvasPosition = Vector2.new(0, math.max(0, scroll.AbsoluteCanvasSize.Y))
	end)
end

-- Helper: HTTP POST JSON -> (data, err_msg)
local function postJson(path, payload)
	local ok, res = pcall(function()
		return HttpService:RequestAsync({
			Url = BRIDGE_URL .. path,
			Method = "POST",
			Headers = { ["Content-Type"] = "application/json" },
			Body = HttpService:JSONEncode(payload),
		})
	end)
	if not ok then
		return nil, tostring(res)
	end
	if not res then
		return nil, "Empty response"
	end
	if not res.Success then
		return nil, "HTTP " .. tostring(res.StatusCode)
	end
	local decOk, data = pcall(function()
		return HttpService:JSONDecode(res.Body)
	end)
	if not decOk then
		return nil, "Bad JSON"
	end
	return data, nil
end

-- @Mention search helper
local MENTION_ROOTS = { "ServerScriptService", "ReplicatedStorage", "StarterPlayer", "StarterGui", "ServerStorage", "Workspace", "Lighting" }

local function buildMentionPath(inst)
	local parts = {}
	local cur = inst
	while cur and cur ~= game do
		table.insert(parts, 1, cur.Name)
		cur = cur.Parent
	end
	return table.concat(parts, "/")
end

local function searchMentionMatches(query)
	local q = string.lower(query or "")
	local scripts = {}
	local others = {}
	for _, rootName in ipairs(MENTION_ROOTS) do
		local r = game:FindFirstChild(rootName)
		if r then
			for _, desc in ipairs(r:GetDescendants()) do
				if #scripts >= 8 and #others >= 8 then break end
				local nameLower = string.lower(desc.Name)
				local path = buildMentionPath(desc)
				local pathLower = string.lower(path)
				if q == "" or string.find(nameLower, q, 1, true) or string.find(pathLower, q, 1, true) then
					local isScript = desc:IsA("LuaSourceContainer")
					if isScript and #scripts < 8 then
						table.insert(scripts, { name = desc.Name, className = desc.ClassName, path = path, isScript = true })
					elseif not isScript and (desc:IsA("Folder") or desc:IsA("Model") or desc:IsA("ScreenGui") or desc:IsA("BasePart")) and #others < 6 then
						table.insert(others, { name = desc.Name, className = desc.ClassName, path = path, isScript = false })
					end
				end
			end
		end
	end
	local out = {}
	for _, s in ipairs(scripts) do table.insert(out, s) end
	for _, o in ipairs(others) do
		if #out >= 8 then break end
		table.insert(out, o)
	end
	return out
end

local function updateMentionPopup()
	for _, child in ipairs(mentionPopup:GetChildren()) do
		if child:IsA("TextButton") then
			child:Destroy()
		end
	end

	local txt = inputBox.Text or ""
	local atQuery = string.match(txt, "@([^%s]*)$")
	if not atQuery then
		mentionPopup.Visible = false
		return
	end

	local matches = searchMentionMatches(atQuery)
	if #matches == 0 then
		mentionPopup.Visible = false
		return
	end

	for idx, m in ipairs(matches) do
		local row = Instance.new("TextButton")
		row.LayoutOrder = idx
		row.Size = UDim2.new(1, 0, 0, 26)
		row.BackgroundColor3 = C_BG
		row.BorderSizePixel = 0
		row.AutoButtonColor = true
		row.Text = ""
		row.ZIndex = 11
		local rc = Instance.new("UICorner")
		rc.CornerRadius = UDim.new(0, 4)
		rc.Parent = row

		local label = Instance.new("TextLabel")
		label.Size = UDim2.new(1, -12, 1, 0)
		label.Position = UDim2.new(0, 6, 0, 0)
		label.BackgroundTransparency = 1
		label.Font = Enum.Font.Code
		label.TextSize = 11
		label.TextXAlignment = Enum.TextXAlignment.Left
		label.TextTruncate = Enum.TextTruncate.AtEnd
		label.RichText = true
		label.ZIndex = 12
		local color = m.isScript and "#F59E0B" or "#A8A29E"
		label.Text = "<font color='" .. color .. "'>" .. escapeRichText(m.name) .. "</font> <font color='#78716C'>[" .. escapeRichText(m.className) .. "]</font>  " .. escapeRichText(m.path)
		label.Parent = row

		row.MouseButton1Click:Connect(function()
			local current = inputBox.Text or ""
			local replaced = string.gsub(current, "@([^%s]*)$", "@" .. m.path .. " ")
			inputBox.Text = replaced
			mentionPopup.Visible = false
			inputBox:CaptureFocus()
			inputBox.CursorPosition = #replaced + 1
		end)

		row.Parent = mentionPopup
	end

	mentionPopup.Visible = true
end

inputBox:GetPropertyChangedSignal("Text"):Connect(updateMentionPopup)

-- Send message handlers
local function sendCurrentMessage()
	mentionPopup.Visible = false
	local txt = inputBox.Text
	if not txt or txt:match("^%s*$") then
		return
	end
	inputBox.Text = ""
	task.spawn(function()
		postJson("/chat/send", { text = txt })
	end)
end

sendBtn.MouseButton1Click:Connect(sendCurrentMessage)
inputBox.FocusLost:Connect(function(enterPressed)
	if enterPressed then
		sendCurrentMessage()
	end
end)

clearBtn.MouseButton1Click:Connect(function()
	task.spawn(function()
		postJson("/chat/clear", {})
	end)
end)

-- Helper: Clamp tool output so KV cache never overflows on 4 GB VRAM
local function clampOutput(str, maxChars)
	maxChars = maxChars or 8000
	if #str > maxChars then
		return string.sub(str, 1, maxChars) .. "\n... (truncated at " .. maxChars .. " chars)"
	end
	return str
end

-- Case-insensitive path resolver (e.g. "workspace" or "ServerScriptService/RoundManager")
resolveInstance = function(path)
	if not path or path == "" or string.lower(path) == "game" then
		return game
	end
	local current = game
	for segment in string.gmatch(path, "[^/]+") do
		if string.lower(segment) ~= "game" then
			local nextObj = current:FindFirstChild(segment)
			if not nextObj then
				local lowerSeg = string.lower(segment)
				for _, child in ipairs(current:GetChildren()) do
					if string.lower(child.Name) == lowerSeg then
						nextObj = child
						break
					end
				end
			end
			if not nextObj and current == game then
				local ok, svc = pcall(function() return game:GetService(segment) end)
				if ok and svc then
					nextObj = svc
				end
			end
			if not nextObj then
				return nil, "Not found: " .. path .. " (missing '" .. segment .. "')"
			end
			current = nextObj
		end
	end
	return current
end

local function fullPathOf(inst)
	local parts = {}
	local cur = inst
	while cur and cur ~= game do
		table.insert(parts, 1, cur.Name)
		cur = cur.Parent
	end
	return table.concat(parts, "/")
end

local ENUM_MAPS = {
	Material = Enum.Material,
	Font = Enum.Font,
	Shape = Enum.PartType,
	TextXAlignment = Enum.TextXAlignment,
	TextYAlignment = Enum.TextYAlignment,
	HorizontalAlignment = Enum.HorizontalAlignment,
	VerticalAlignment = Enum.VerticalAlignment,
}

local function applyProperties(inst, props)
	if type(props) ~= "table" then return {} end
	local skipped = {}
	for k, v in pairs(props) do
		local ok = false
		if type(v) == "table" and #v == 3 then
			if k == "Color" or k == "BackgroundColor3" or k == "TextColor3" or k == "BorderColor3" then
				ok = pcall(function() inst[k] = Color3.fromRGB(v[1], v[2], v[3]) end)
			else
				ok = pcall(function() inst[k] = Vector3.new(v[1], v[2], v[3]) end)
			end
		elseif type(v) == "table" and #v == 4 then
			ok = pcall(function() inst[k] = UDim2.new(v[1], v[2], v[3], v[4]) end)
		elseif type(v) == "table" and (v.R ~= nil or v.r ~= nil) then
			local r = v.R or v.r or 0
			local g = v.G or v.g or 0
			local b = v.B or v.b or 0
			if r <= 1 and g <= 1 and b <= 1 then
				ok = pcall(function() inst[k] = Color3.new(r, g, b) end)
			else
				ok = pcall(function() inst[k] = Color3.fromRGB(r, g, b) end)
			end
		elseif type(v) == "table" and (v.X ~= nil or v.x ~= nil) then
			local x = v.X or v.x or 0
			local y = v.Y or v.y or 0
			local z = v.Z or v.z or 0
			ok = pcall(function() inst[k] = Vector3.new(x, y, z) end)
		elseif type(v) == "string" and ENUM_MAPS[k] then
			local enumItem = ENUM_MAPS[k][v]
			if enumItem then
				ok = pcall(function() inst[k] = enumItem end)
			end
		else
			ok = pcall(function() inst[k] = v end)
		end
		if not ok then
			table.insert(skipped, tostring(k))
		end
	end
	return skipped
end

-- Helper: Compile-only Luau syntax check (never executes) + quick deprecation hints
local function validateLuau(source)
	local fn, compileErr = loadstring(source)
	if not fn then
		return "SYNTAX ERROR: " .. tostring(compileErr)
	end
	local hints = {}
	if string.find(source, "[^%w_]wait%s*%(") or string.find(source, "^wait%s*%(") then
		table.insert(hints, "prefer task.wait()")
	end
	if string.find(source, "[^%w_]spawn%s*%(") or string.find(source, "^spawn%s*%(") then
		table.insert(hints, "prefer task.spawn()")
	end
	if string.find(source, "[^%w_]delay%s*%(") or string.find(source, "^delay%s*%(") then
		table.insert(hints, "prefer task.delay()")
	end
	if #hints > 0 then
		return "syntax OK (note: " .. table.concat(hints, ", ") .. ")"
	end
	return "syntax OK"
end

-- Execute fixed harness tools
local function executeTool(tool, args)
	args = args or {}
	if tool == "get_tree" then
		local rootInst, err = resolveInstance(args.root or "")
		if not rootInst then return false, err end
		local maxDepth = tonumber(args.max_depth) or 3
		local lines = {}
		local function walk(inst, depth)
			if depth > maxDepth or #lines > 200 then return end
			local indent = string.rep("  ", depth)
			if inst ~= game then
				table.insert(lines, indent .. inst.Name .. " [" .. inst.ClassName .. "]")
			end
			for _, child in ipairs(inst:GetChildren()) do
				if inst == game then
					local name = child.Name
					if name == "Workspace" or name == "ServerScriptService" or name == "ReplicatedStorage"
						or name == "StarterGui" or name == "StarterPlayer" or name == "Lighting" or name == "ServerStorage" then
						walk(child, depth + 1)
					end
				else
					walk(child, depth + 1)
				end
			end
		end
		walk(rootInst, 0)
		return true, clampOutput(table.concat(lines, "\n"), 8000)

	elseif tool == "read_script" then
		local inst, err = resolveInstance(args.path)
		if not inst then return false, err end
		if not inst:IsA("LuaSourceContainer") then
			return false, "Instance is not a script: " .. inst.ClassName
		end
		local startLine = math.max(1, tonumber(args.start_line) or 1)
		local endLine = tonumber(args.end_line) or (startLine + 249)
		local lines = {}
		local idx = 0
		for line in string.gmatch(inst.Source .. "\n", "([^\n]*)\n") do
			idx = idx + 1
			if idx >= startLine and idx <= endLine then
				table.insert(lines, idx .. ": " .. line)
			end
			if idx > endLine then break end
		end
		return true, clampOutput(table.concat(lines, "\n"), 8000)

	elseif tool == "write_script" then
		local path = tostring(args.path or "")
		local source = tostring(args.source or "")
		local className = tostring(args.class_name or "Script")
		local parts = {}
		for seg in string.gmatch(path, "[^/]+") do table.insert(parts, seg) end
		if #parts < 2 then return false, "Provide path like ServerScriptService/MyScript" end
		local name = table.remove(parts, #parts)
		local parent = game
		for _, seg in ipairs(parts) do
			local child = parent:FindFirstChild(seg)
			if not child then
				child = Instance.new("Folder")
				child.Name = seg
				child.Parent = parent
			end
			parent = child
		end
		local scriptInst = parent:FindFirstChild(name)
		if not scriptInst then
			scriptInst = Instance.new(className)
			scriptInst.Name = name
			scriptInst.Parent = parent
		end
		if not scriptInst:IsA("LuaSourceContainer") then
			return false, "Existing instance is not a script: " .. scriptInst.ClassName
		end
		scriptInst.Source = source
		local check = validateLuau(scriptInst.Source)
		ChangeHistoryService:SetWaypoint("AI Harness: write_script " .. path)
		return true, "Wrote " .. #source .. " chars to " .. fullPathOf(scriptInst) .. " (" .. check .. ")"

	elseif tool == "edit_script" then
		local inst, err = resolveInstance(args.path)
		if not inst then return false, err end
		if not inst:IsA("LuaSourceContainer") then
			return false, "Instance is not a script: " .. inst.ClassName
		end
		local findStr = tostring(args.find or "")
		local replaceStr = tostring(args.replace or "")
		local s, e = string.find(inst.Source, findStr, 1, true)
		if not s then
			return false, "Text not found in " .. args.path
		end
		inst.Source = string.sub(inst.Source, 1, s - 1) .. replaceStr .. string.sub(inst.Source, e + 1)
		local check = validateLuau(inst.Source)
		ChangeHistoryService:SetWaypoint("AI Harness: edit_script " .. args.path)
		return true, "Edited " .. args.path .. " (" .. check .. ")"

	elseif tool == "create_instance" then
		local parent, err = resolveInstance(args.parent)
		if not parent then return false, err end
		local requestedClass = tostring(args.class_name or "Part")
		local autoShape = nil
		local lowerCls = string.lower(requestedClass)
		if lowerCls == "cylinder" then
			requestedClass = "Part"
			autoShape = Enum.PartType.Cylinder
		elseif lowerCls == "ball" or lowerCls == "sphere" then
			requestedClass = "Part"
			autoShape = Enum.PartType.Ball
		elseif lowerCls == "cone" or lowerCls == "pyramid" or lowerCls == "triangleprism" then
			return false, "Roblox has no '" .. requestedClass .. "' Instance. Use class_name 'WedgePart' or 'Part' (with Shape='Block'/'Cylinder'/'Ball'), or build it with run_luau."
		end
		local okNew, instOrErr = pcall(function() return Instance.new(requestedClass) end)
		if not okNew then
			return false, "Invalid class_name '" .. requestedClass .. "'. Common classes: Part, WedgePart, Model, Folder, Script, LocalScript, RemoteEvent, ScreenGui, Frame, TextLabel, TextButton, PointLight."
		end
		local inst = instOrErr
		if autoShape then
			pcall(function() inst.Shape = autoShape end)
		end
		inst.Name = tostring(args.name or inst.ClassName)
		local skipped = applyProperties(inst, args.properties)
		inst.Parent = parent
		ChangeHistoryService:SetWaypoint("AI Harness: create_instance " .. inst.Name)
		local msg = "Created " .. fullPathOf(inst) .. " [" .. inst.ClassName .. "]"
		if #skipped > 0 then
			msg = msg .. " (ignored invalid props: " .. table.concat(skipped, ", ") .. "; use Color=[r,g,b], Size=[x,y,z], Position=[x,y,z], Material='Neon'|'Slate'|'Wood')"
		end
		return true, msg

	elseif tool == "set_properties" then
		local inst, err = resolveInstance(args.path)
		if not inst then return false, err end
		local skipped = applyProperties(inst, args.properties)
		ChangeHistoryService:SetWaypoint("AI Harness: set_properties " .. args.path)
		local msg = "Updated properties on " .. fullPathOf(inst)
		if #skipped > 0 then
			msg = msg .. " (ignored invalid props: " .. table.concat(skipped, ", ") .. "; use Color=[r,g,b], Size=[x,y,z], Position=[x,y,z], Material='Neon'|'Slate'|'Wood')"
		end
		return true, msg

	elseif tool == "delete_instance" then
		local inst, err = resolveInstance(args.path)
		if not inst then return false, err end
		local p = fullPathOf(inst)
		inst:Destroy()
		ChangeHistoryService:SetWaypoint("AI Harness: delete_instance " .. p)
		return true, "Deleted " .. p

	elseif tool == "get_selection" then
		local sel = Selection:Get()
		if #sel == 0 then return true, "(nothing selected)" end
		local out = {}
		for _, inst in ipairs(sel) do
			table.insert(out, fullPathOf(inst) .. " [" .. inst.ClassName .. "]")
		end
		return true, table.concat(out, "\n")

	elseif tool == "get_properties" then
		local inst, err = resolveInstance(args.path)
		if not inst then return false, err end
		local out = { "ClassName: " .. inst.ClassName, "Path: " .. fullPathOf(inst) }
		local propNames = {
			"Position", "Size", "Color", "Anchored", "CanCollide",
			"Transparency", "Material", "Text", "Visible", "Value", "Enabled"
		}
		for _, prop in ipairs(propNames) do
			local ok, val = pcall(function() return inst[prop] end)
			if ok and val ~= nil then
				table.insert(out, prop .. ": " .. tostring(val))
			end
		end
		local attrs = inst:GetAttributes()
		for k, v in pairs(attrs) do
			table.insert(out, "Attr." .. tostring(k) .. ": " .. tostring(v))
		end
		return true, table.concat(out, "\n")

	elseif tool == "search_scripts" then
		local query = string.lower(tostring(args.query or ""))
		if query == "" then return false, "Provide a non-empty query" end
		local matches = {}
		local roots = { "Workspace", "ServerScriptService", "ReplicatedStorage", "StarterGui", "StarterPlayer", "ServerStorage" }
		for _, rootName in ipairs(roots) do
			local rootInst = game:FindFirstChild(rootName)
			if rootInst then
				for _, desc in ipairs(rootInst:GetDescendants()) do
					if desc:IsA("LuaSourceContainer") then
						local lineNo = 0
						for line in string.gmatch(desc.Source .. "\n", "([^\n]*)\n") do
							lineNo = lineNo + 1
							if string.find(string.lower(line), query, 1, true) then
								table.insert(matches, fullPathOf(desc) .. ":" .. lineNo .. ": " .. string.sub(line, 1, 120))
								if #matches >= 40 then
									return true, table.concat(matches, "\n")
								end
							end
						end
					end
				end
			end
		end
		if #matches == 0 then return true, "(no matches for '" .. tostring(args.query) .. "')" end
		return true, clampOutput(table.concat(matches, "\n"), 8000)

	elseif tool == "move_or_clone" then
		local inst, err = resolveInstance(args.path)
		if not inst then return false, err end
		local newParent, pErr = resolveInstance(args.new_parent)
		if not newParent then return false, pErr end
		local target = inst
		if args.clone then
			target = inst:Clone()
		end
		if args.new_name and tostring(args.new_name) ~= "" then
			target.Name = tostring(args.new_name)
		end
		target.Parent = newParent
		ChangeHistoryService:SetWaypoint("AI Harness: move_or_clone " .. target.Name)
		return true, (args.clone and "Cloned to " or "Moved to ") .. fullPathOf(target)

	elseif tool == "run_luau" then
		local code = tostring(args.code or "")
		if code == "" then return false, "Empty Luau code" end
		local fn, compileErr = loadstring(code)
		if not fn then
			return false, "Compile error: " .. tostring(compileErr)
		end
		local ok, ret = pcall(fn)
		if not ok then
			return false, "Runtime error: " .. tostring(ret)
		end
		ChangeHistoryService:SetWaypoint("AI Harness: run_luau")
		return true, clampOutput(ret ~= nil and tostring(ret) or "OK", 8000)

	elseif tool == "get_console_output" then
		local limit = tonumber(args.limit) or 30
		local startIdx = math.max(1, #consoleBuffer - limit + 1)
		local out = {}
		for i = startIdx, #consoleBuffer do
			table.insert(out, consoleBuffer[i])
		end
		if #out == 0 then return true, "(no console output captured yet)" end
		return true, clampOutput(table.concat(out, "\n"), 8000)

	else
		return false, "Unknown tool: " .. tostring(tool)
	end
end

-- Main Bridge Poll Loop
local lastChatVersion = 0
local lastErrMsg = nil

local function doPollOnce()
	local data, errMsg = postJson("/studio/poll", {
		place_name = game.Name,
		place_id = game.PlaceId,
		last_version = lastChatVersion,
	})

	if data then
		lastErrMsg = nil
		ledDot.BackgroundColor3 = C_GREEN
		local modelLabel = tostring(data.model_name or "local-model")
		if data.busy then
			statusLabel.Text = "Thinking... (" .. modelLabel .. ")"
		else
			statusLabel.Text = "Connected · " .. modelLabel
		end

		if data.chat_version and data.chat_version ~= lastChatVersion and data.messages then
			lastChatVersion = data.chat_version
			renderMessages(data.messages)
		end

		if data.pending_tool then
			local pt = data.pending_tool
			local ok, resOrErr = pcall(function()
				local tOk, tRes = executeTool(pt.tool, pt.args)
				return { tOk, tRes }
			end)
			if ok then
				postJson("/studio/tool_result", {
					id = pt.id,
					ok = resOrErr[1],
					result = resOrErr[1] and tostring(resOrErr[2]) or "",
					error = (not resOrErr[1]) and tostring(resOrErr[2]) or "",
				})
			else
				postJson("/studio/tool_result", {
					id = pt.id,
					ok = false,
					result = "",
					error = tostring(resOrErr),
				})
			end
		end
		return true
	else
		ledDot.BackgroundColor3 = C_RED
		local errStr = tostring(errMsg or "offline")
		if errStr ~= lastErrMsg then
			lastErrMsg = errStr
			warn("[Roblox AI Harness] Bridge connection failed: " .. errStr)
		end
		local lower = string.lower(errStr)
		if string.find(lower, "http", 1, true)
			or string.find(lower, "permission", 1, true)
			or string.find(lower, "enabled", 1, true)
			or string.find(lower, "trust", 1, true) then
			statusLabel.Text = "Allow HTTP in Manage Plugins -> Retry"
		else
			local shortErr = string.sub(errStr, 1, 32)
			statusLabel.Text = "Offline: " .. shortErr
		end
		return false
	end
end

retryBtn.MouseButton1Click:Connect(function()
	statusLabel.Text = "Retrying..."
	lastErrMsg = nil
	task.spawn(doPollOnce)
end)

task.spawn(function()
	while true do
		local ok = doPollOnce()
		task.wait(ok and 0.25 or 1.5)
	end
end)
