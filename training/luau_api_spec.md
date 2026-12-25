# Roblox Luau API Spec Sheet (from `Roblox/luau_corpus`)

Analyzed **22,633** official Roblox train rows; kept **300** clean balanced `worker` examples in `luau_corpus_workers.jsonl`.

## Top Services Used
| Service | Occurrences |
|---|---:|
| `Players` | 952 |
| `RunService` | 768 |
| `ReplicatedStorage` | 496 |
| `UserInputService` | 491 |
| `Debris` | 402 |
| `TweenService` | 399 |
| `Workspace` | 257 |
| `StarterGui` | 105 |
| `Chat` | 105 |
| `MarketplaceService` | 85 |
| `GuiService` | 74 |
| `ServerStorage` | 73 |
| `ServerScriptService` | 70 |
| `ContextActionService` | 66 |
| `HttpService` | 63 |
| `PathfindingService` | 59 |
| `CollectionService` | 58 |
| `DataStoreService` | 57 |
| `Lighting` | 51 |
| `VRService` | 45 |

## Target API Coverage
| API / Symbol | Occurrences |
|---|---:|
| `Humanoid` | 3,320 |
| `Players` | 3,205 |
| `FindFirstChild` | 3,017 |
| `WaitForChild` | 2,614 |
| `game:GetService` | 2,597 |
| `Instance.new` | 2,578 |
| `Vector3.new` | 2,504 |
| `CFrame.new` | 1,682 |
| `RunService` | 1,233 |
| `UDim2.new` | 1,174 |
| `pcall` | 1,028 |
| `UserInputService` | 920 |
| `Touched` | 813 |
| `Color3.fromRGB` | 588 |
| `TweenService` | 518 |
| `CharacterAdded` | 504 |
| `TextLabel` | 429 |
| `PlayerAdded` | 404 |
| `task.wait` | 338 |
| `ScreenGui` | 307 |
| `RemoteEvent` | 306 |
| `ClickDetector` | 294 |
| `TextButton` | 182 |
| `RemoteFunction` | 180 |
| `task.spawn` | 169 |
| `leaderstats` | 153 |
| `IntValue` | 143 |
| `PlayerRemoving` | 137 |
| `CollectionService` | 135 |
| `NumberValue` | 105 |
| `DataStoreService` | 97 |
| `task.delay` | 89 |
| `ProximityPrompt` | 64 |
