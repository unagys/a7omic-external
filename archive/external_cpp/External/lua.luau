local Players = game:GetService("Players")
local function KickPlayer(reason)
    if Players.LocalPlayer then
        local title = "Achaotic CDN"
        local content = string.format("Authentication Failed!\n%s\n\nSupport:\nhttps://discord.gg/StHxFntQjW", tostring(reason))

        spawn(function()
            pcall(function()
                game.CoreGui:WaitForChild("RobloxPromptGui", 10):WaitForChild("promptOverlay",10):WaitForChild("ErrorPrompt",10):WaitForChild("TitleFrame",10):WaitForChild("ErrorTitle", 10).Text = title
                game.CoreGui:WaitForChild("RobloxPromptGui", 10):WaitForChild("promptOverlay", 10):WaitForChild("ErrorPrompt",10):WaitForChild("MessageArea",10):WaitForChild("ErrorFrame",10):WaitForChild("ErrorMessage",10).Text = content
            end)
        end)

        Players.LocalPlayer:Kick("Disconnected by Achaotic CDN, Content was loading.")
    end
    while true do task.wait() end
end

local userId = Players.LocalPlayer and Players.LocalPlayer.UserId or 0
if userId == 0 then
    KickPlayer("Failed to verify User ID.")
end

local req = request or http_request or (syn and syn.request)
if not req then
    KickPlayer("Executor does not support HTTP requests")
end

local nonce = math.random(1000000, 9999999)

local sessionToken = getgenv().SessionToken or "NO_TOKEN"
local verifyUrl = "https://altheris.xyz/v4/verify?session_token=" .. sessionToken .. "&userid=" .. tostring(userId) .. "&nonce=" .. tostring(nonce)

local response = req({
    Url = verifyUrl,
    Method = "GET"
})
local expectedAuthKey = "ALTHERIS_AUTH:" .. tostring((nonce * 3) + userId + 777)

if not response or response.Body ~= expectedAuthKey then
    KickPlayer("Server Verification Failed or Spy Tool Detected. " .. tostring(response and response.Body or ""))
end

getgenv().AltherisUser = userId

repeat
    task.wait()
until game:IsLoaded()

local IsSupported = true

if not setfflag or 
    not hookmetamethod or 
    not newcclosure or 
    not islclosure or 
    not getconnections or 
    not debug.getupvalues or 
    not checkcaller or 
    not setthreadidentity or 
    not getthreadidentity then
    IsSupported = false
end

pcall(setthreadidentity, 5)

local NeverZen = {
    Version = '1.3'
};

local ReplicatedStorage = cloneref(game:GetService("ReplicatedStorage"))
local Players = cloneref(game:GetService("Players"))
local Stats = cloneref(game:GetService("Stats"))
local UserInputService = cloneref(game:GetService("UserInputService"))
local RunService = cloneref(game:GetService("RunService"))
local TweenService = cloneref(game:GetService("TweenService"))
local CollectionService = cloneref(game:GetService("CollectionService"))
local CoreGui = cloneref(game:GetService("CoreGui"))
local Workspace = cloneref(game:GetService("Workspace"))
local TextService = cloneref(game:GetService('TextService'));
local Debris = cloneref(game:GetService("Debris"))
local HttpService = cloneref(game:GetService("HttpService"))

do
    local CurrentCamera = workspace.CurrentCamera;

    local LocalPlayer = Players.LocalPlayer;
    local Mouse = LocalPlayer:GetMouse();

    NeverZen.ProtectGui = protect_gui or protectgui or (syn and syn.protect_gui) or function() end;
    NeverZen.MinimumTabSize = 600;

    NeverZen.Connections = {};
    NeverZen.Guis = {};
    NeverZen.Cleanups = {};
    NeverZen.Flags = {};
    NeverZen.Items = {};
    NeverZen.MainFolderName = "AchaoticDATA";
    NeverZen.FolderName = NeverZen.MainFolderName .. "/Configs";
    NeverZen.AutoloadFile = NeverZen.FolderName .. "/autoload.txt";

    function NeverZen:Track(conn)
        table.insert(NeverZen.Connections, conn);
        return conn;
    end;

    function NeverZen:IsMouseOverFrame(Frame)
        local AbsPos, AbsSize = Frame.AbsolutePosition, Frame.AbsoluteSize;

        if Mouse.X >= AbsPos.X and Mouse.X <= AbsPos.X + AbsSize.X and Mouse.Y >= AbsPos.Y and Mouse.Y <= AbsPos.Y + AbsSize.Y then
            return true;
        end;
    end;

    function NeverZen:NewInput(frame, call)
        local Bth = Instance.new('TextButton',frame);

        Bth.ZIndex = frame.ZIndex + 10;
        Bth.Size = UDim2.fromScale(1,1);
        Bth.BackgroundTransparency = 1;
        Bth.TextTransparency = 1;

        if call then
            Bth.MouseButton1Click:Connect(call)
        end

        return Bth;
    end;

    NeverZen.Lucide = {}
    local success, lucideIconsSrc = pcall(game.HttpGet, game, "https://raw.githubusercontent.com/Footagesus/Icons/refs/heads/main/lucide/dist/Icons.lua")
    if success and lucideIconsSrc then
        local success, lucideIcons = pcall(loadstring, lucideIconsSrc)
        if success and lucideIcons and typeof(lucideIcons) == "table" then
            NeverZen.Lucide = lucideIcons
        end
    end
    
    local function Fixed(planePos, planeNormal, rayOrigin, rayDirection)
        local n = planeNormal
        local d = rayDirection
        local v = rayOrigin - planePos

        local num = (n.x*v.x) + (n.y*v.y) + (n.z*v.z)
        local den = (n.x*d.x) + (n.y*d.y) + (n.z*d.z)
        local a = -num / den

        return rayOrigin + (a * rayDirection), a;
    end;

    function NeverZen:SetBlur(frame, NoAutoBackground)
        local Part = Instance.new('Part',workspace.Camera);
        local DepthOfField = Instance.new('DepthOfFieldEffect',cloneref(game:GetService('Lighting')));
        local SurfaceGui = Instance.new('SurfaceGui',Part);
        local BlockMesh = Instance.new("BlockMesh");

        BlockMesh.Parent = Part;

        Part.Material = Enum.Material.Glass;
        Part.Transparency = 1;
        Part.Reflectance = 1;
        Part.CastShadow = false;
        Part.Anchored = true;
        Part.CanCollide = false;
        Part.CanQuery = false;
        Part.CollisionGroup = NeverZen:RandomString();
        Part.Size = Vector3.new(1, 1, 1) * 0.01;
        Part.Color = Color3.fromRGB(0,0,0);

        TweenService:Create(Part,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.In),{
            Transparency = 0.8;
        }):Play()

        DepthOfField.Enabled = true;
        DepthOfField.FarIntensity = 1;
        DepthOfField.FocusDistance = 0;
        DepthOfField.InFocusRadius = 500;
        DepthOfField.NearIntensity = 1;

        SurfaceGui.AlwaysOnTop = true;
        SurfaceGui.Adornee = Part;
        SurfaceGui.Active = true;
        SurfaceGui.Face = Enum.NormalId.Front;
        SurfaceGui.ZIndexBehavior = Enum.ZIndexBehavior.Global;

        DepthOfField.Name = NeverZen:RandomString();
        Part.Name = NeverZen:RandomString();
        SurfaceGui.Name = NeverZen:RandomString();

        local C4 = {
            Update = nil,
            Collection = SurfaceGui,
            Enabled = true,
            Instances = {
                BlockMesh = BlockMesh,
                Part = Part,
                DepthOfField = DepthOfField,
                SurfaceGui = SurfaceGui,
            },
            Signal = nil
        };

        local Update = function()
            local _,updatec = pcall(function()
                local userSettings = UserSettings():GetService("UserGameSettings")
                local qualityLevel = userSettings.SavedQualityLevel.Value

                if not NoAutoBackground then
                    if qualityLevel < 8 then
                        TweenService:Create(Part,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.Out),{
                            Transparency = 1;
                        }):Play()

                        frame.BackgroundTransparency = 0.01
                    else
                        TweenService:Create(Part,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.Out),{
                            Transparency = 0.8;
                        }):Play()

                        frame.BackgroundTransparency = 0.075
                    end;
                end;
            end)

            local corner0 = frame.AbsolutePosition;
            local corner1 = corner0 + frame.AbsoluteSize;

            local ray0 = CurrentCamera.ScreenPointToRay(CurrentCamera,corner0.X, corner0.Y, 1);
            local ray1 = CurrentCamera.ScreenPointToRay(CurrentCamera,corner1.X, corner1.Y, 1);

            local planeOrigin = CurrentCamera.CFrame.Position + CurrentCamera.CFrame.LookVector * (0.05 - CurrentCamera.NearPlaneZ);

            local planeNormal = CurrentCamera.CFrame.LookVector;

            local pos0 = Fixed(planeOrigin, planeNormal, ray0.Origin, ray0.Direction);
            local pos1 = Fixed(planeOrigin, planeNormal, ray1.Origin, ray1.Direction);

            pos0 = CurrentCamera.CFrame:PointToObjectSpace(pos0);
            pos1 = CurrentCamera.CFrame:PointToObjectSpace(pos1);

            local size   = pos1 - pos0;
            local center = (pos0 + pos1) / 2;

            BlockMesh.Offset = center
            BlockMesh.Scale  = size / 0.0101;
            Part.CFrame = CurrentCamera.CFrame;
        end

        C4.Update = Update;
        C4.Signal = NeverZen:Track(RunService.RenderStepped:Connect(Update));

        pcall(function()
            C4.Signal2 = NeverZen:Track(CurrentCamera:GetPropertyChangedSignal('CFrame'):Connect(function()
                Part.CFrame = CurrentCamera.CFrame;
            end));
        end)

        C4.Destroy = function()
            C4.Signal:Disconnect();
            C4.Signal2:Disconnect();
            C4.Update = function()

            end;

            TweenService:Create(Part,TweenInfo.new(1),{
                Transparency = 1
            }):Play();

            DepthOfField:Destroy();
            Part:Destroy()
        end;

        return C4;
    end;

    function NeverZen:GetIcon(name)
        return NeverZen.Lucide['lucide-'..tostring(name)] or NeverZen.Lucide[name] or NeverZen.Lucide[tostring(name)] or "";
    end;

    function NeverZen:RandomString()
        return string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))..string.char(math.random(60,120))
    end;

    function NeverZen:Rounding(num, numDecimalPlaces)
        local mult = 10^(numDecimalPlaces or 0)
        return math.floor(num * mult + 0.5) / mult
    end;

    local function SafeWriteFile(name, data)
        if not isfolder(NeverZen.FolderName) then
            makefolder(NeverZen.FolderName)
        end;

        local SerializedData = {};

        for k, v in pairs(data) do
            if typeof(v) == "Color3" then
                SerializedData[k] = { R = v.R, G = v.G, B = v.B, Type = "Color3" }
            elseif typeof(v) == "EnumItem" then
                SerializedData[k] = { Name = v.Name, EnumType = tostring(v.EnumType), Type = "Enum" }
            elseif type(v) == "table" then
                SerializedData[k] = { Values = v, Type = "Table" }
            elseif typeof(v) ~= "Instance" then
                SerializedData[k] = v
            end;
        end;

        writefile(NeverZen.FolderName .. "/" .. name .. ".json", HttpService:JSONEncode(SerializedData))
    end;

    local function SafeReadFile(name)
        if not isfolder(NeverZen.FolderName) then
            return nil
        end;

        if not isfile(NeverZen.FolderName .. "/" .. name .. ".json") then
            return nil
        end;

        local success, result = pcall(function()
            return HttpService:JSONDecode(readfile(NeverZen.FolderName .. "/" .. name .. ".json"))
        end)

        if not success then
            return nil
        end;

        local ParsedData = {};

        for k, v in pairs(result) do
            if type(v) == "table" and v.Type == "Color3" then
                ParsedData[k] = Color3.new(v.R, v.G, v.B)
            elseif type(v) == "table" and v.Type == "Enum" then
                ParsedData[k] = Enum.KeyCode[v.Name] or v.Name
            elseif type(v) == "table" and v.Type == "Table" then
                ParsedData[k] = v.Values
            else
                ParsedData[k] = v
            end;
        end;

        return ParsedData
    end;

    function NeverZen:GetConfigs()
        local list = {};

        if isfolder(NeverZen.FolderName) then
            for _, file in ipairs(listfiles(NeverZen.FolderName)) do
                if file:match("%.json$") then
                    local name = file:match("([^/\\]+)%.json$")

                    if name then
                        table.insert(list, name)
                    end;
                end;
            end;
        end;

        return list
    end;

    function NeverZen:SaveConfig(name)
        SafeWriteFile(name, NeverZen.Flags)
    end;

    function NeverZen:LoadConfig(name)
        local data = SafeReadFile(name)

        if data then
            for flag, value in pairs(data) do
                if NeverZen.Items[flag] and NeverZen.Items[flag].Set then
                    pcall(function()
                        NeverZen.Items[flag].Set(value)
                    end)
                else
                    NeverZen.Flags[flag] = value
                end;
            end;
        end;
    end;

    function NeverZen:DeleteConfig(name)
        local path = NeverZen.FolderName .. "/" .. name .. ".json"

        if isfile(path) then
            delfile(path)
        end;
    end;

    function NeverZen:SetAutoload(name)
        if not isfolder(NeverZen.FolderName) then
            makefolder(NeverZen.FolderName)
        end;

        writefile(NeverZen.AutoloadFile, name)
    end;

    function NeverZen:RemoveAutoload()
        if isfile(NeverZen.AutoloadFile) then
            delfile(NeverZen.AutoloadFile)
        end;
    end;

    function NeverZen:GetAutoload()
        if isfile(NeverZen.AutoloadFile) then
            return readfile(NeverZen.AutoloadFile)
        end;

        return nil
    end;

    NeverZen.Theme = {
        WindowBackgroundColor = Color3.fromRGB(12, 12, 12),
        HeadText = Color3.fromRGB(209, 209, 209),
        LineColor = Color3.fromRGB(35, 35, 35),
        BackgroundColor = Color3.fromRGB(32, 32, 32),
        SectionColor = Color3.fromRGB(23, 23, 23),
        Hightlight = Color3.fromRGB(161, 208, 42),
        StrokeColor = Color3.fromRGB(40, 40, 40),
        StrokeColor2 = Color3.fromRGB(136, 136, 136),
        BackgroundColor2 = Color3.fromRGB(20, 20, 20),
        IconColor = Color3.fromRGB(255, 255, 255),
    }

    function NeverZen:SetTheme(name)
        if name == "Default" or name == "Gamesense" or name == "Skeet" then
            NeverZen.Theme = {
                WindowBackgroundColor = Color3.fromRGB(12, 12, 12),
                HeadText = Color3.fromRGB(209, 209, 209),
                LineColor = Color3.fromRGB(35, 35, 35),
                BackgroundColor = Color3.fromRGB(32, 32, 32),
                SectionColor = Color3.fromRGB(23, 23, 23),
                Hightlight = Color3.fromRGB(161, 208, 42),
                StrokeColor = Color3.fromRGB(40, 40, 40),
                StrokeColor2 = Color3.fromRGB(136, 136, 136),
                BackgroundColor2 = Color3.fromRGB(20, 20, 20),
                IconColor = Color3.fromRGB(255, 255, 255),
            }
        elseif name == "Neverlose" then
            NeverZen.Theme = {
                WindowBackgroundColor = Color3.fromRGB(6,8,5),
                HeadText = Color3.fromRGB(233,239,237),
                LineColor = Color3.fromRGB(18,20,19),
                BackgroundColor = Color3.fromRGB(6,8,5),
                SectionColor = Color3.fromRGB(9,11,10),
                Hightlight = Color3.fromRGB(0,169,239),
                StrokeColor = Color3.fromRGB(18,20,19),
                StrokeColor2 = Color3.fromRGB(77,90,92),
                BackgroundColor2 = Color3.fromRGB(10,14,13),
                IconColor = Color3.fromRGB(5,164,233),
            };
        elseif name == "Fatality" then
            NeverZen.Theme = {
                WindowBackgroundColor = Color3.fromRGB(8, 7, 20),
                HeadText = Color3.fromRGB(245,245,245),
                LineColor = Color3.fromRGB(54,47,86),
                BackgroundColor = Color3.fromRGB(11,10,26),
                SectionColor = Color3.fromRGB(17, 14, 36),
                Hightlight = Color3.fromRGB(198,9,85),
                StrokeColor = Color3.fromRGB(54,47,86),
                StrokeColor2 = Color3.fromRGB(54,47,86),
                BackgroundColor2 = Color3.fromRGB(21,18,45),
                IconColor = Color3.fromRGB(233,5,89),
            };
        elseif name == "Anyx" then
            NeverZen.Theme = {
                WindowBackgroundColor = Color3.fromRGB(17, 17, 17),
                HeadText = Color3.fromRGB(245,245,245),
                LineColor = Color3.fromRGB(42, 42, 42),
                BackgroundColor = Color3.fromRGB(20, 20, 20),
                SectionColor = Color3.fromRGB(20,20,20),
                Hightlight = Color3.fromRGB(81,195,206),
                StrokeColor = Color3.fromRGB(29,35,38),
                StrokeColor2 = Color3.fromRGB(29,35,38),
                BackgroundColor2 = Color3.fromRGB(31,31,31),
                IconColor = Color3.fromRGB(128,174,172),
            };
        elseif name == "Hyperion" then
            NeverZen.Theme = {
                WindowBackgroundColor = Color3.fromRGB(23, 26, 29),
                HeadText = Color3.fromRGB(211,34,35),
                LineColor = Color3.fromRGB(52,55,60),
                BackgroundColor = Color3.fromRGB(38, 43, 49),
                SectionColor = Color3.fromRGB(38,42,48),
                Hightlight = Color3.fromRGB(197,29,29),
                StrokeColor = Color3.fromRGB(48,51,56),
                StrokeColor2 = Color3.fromRGB(54, 58, 63),
                BackgroundColor2 = Color3.fromRGB(43,48,55),
                IconColor = Color3.fromRGB(220,221,222),
            };
        elseif name == "Airflow" then
            NeverZen.Theme = {
                WindowBackgroundColor = Color3.fromRGB(41,40,38),
                HeadText = Color3.fromRGB(229,229,228),
                LineColor = Color3.fromRGB(49,49,48),
                BackgroundColor = Color3.fromRGB(69,66,63),
                SectionColor = Color3.fromRGB(42,41,40),
                Hightlight = Color3.fromRGB(143,107,190),
                StrokeColor = Color3.fromRGB(49,49,48),
                StrokeColor2 = Color3.fromRGB(36, 36, 35),
                BackgroundColor2 = Color3.fromRGB(46,46,44),
                IconColor = Color3.fromRGB(143,107,190),
            };
        end;
    end;

    function NeverZen.new(config)
        config = config or {};

        config.Name = config.Name or "NEVERZEN";
        config.Keybind = config.Keybind or Enum.KeyCode.LeftControl;
        config.Scale = config.Scale or UDim2.new(0, 611, 0, 396);
        config.Resizable = config.Resizable;
        config.Shadow = config.Shadow or false;
        config.ShowProfile = config.ShowProfile or false;
        config.Acrylic = config.Acrylic or false;

        NeverZen.WindowSignal = {};

        NeverZen.WindowSignal.SelectedTab = nil;
        NeverZen.WindowSignal.Tabs = {};
        NeverZen.WindowSignal.Config = config;
        NeverZen.WindowSignal.Toggle = true;
        NeverZen.WindowSignal.ActiveDialogs = {};
        NeverZen.WindowSignal.DialogQueue = {};
        NeverZen.WindowSignal.DialogActive = false;
        NeverZen.WindowSignal.FrameMemory = {
            WindowBackgroundColor = {},
            HeadText = {},
            LineColor = {},
        };

        local Content = Instance.new("ScreenGui")
        local WindowFrame = Instance.new("Frame")
        local UICorner = Instance.new("UICorner")
        local UIStroke = Instance.new("UIStroke")
        local Header = Instance.new("Frame")
        local HeaderText = Instance.new("TextLabel")
        local SubTitleText = Instance.new("TextLabel")
        local Line = Instance.new("Frame")
        local Frame = Instance.new("Frame")
        local UIListLayout = Instance.new("UIListLayout")
        local SearchFrame = Instance.new("Frame")
        local SearchButton = Instance.new("ImageButton")
        local UIStroke_2 = Instance.new("UIStroke")
        local UICorner_2 = Instance.new("UICorner")
        local TextBox = Instance.new("TextBox")
        local MinButton = Instance.new("ImageButton")
        local Line_2 = Instance.new("Frame")
        local BthFrames = Instance.new("Frame")
        local InformationFrame = Instance.new("Frame")
        local ProfileIcon = Instance.new("ImageLabel")
        local UICorner_3 = Instance.new("UICorner")
        local UIStroke_3 = Instance.new("UIStroke")
        local UsernameText = Instance.new("TextLabel")
        local UIGradient = Instance.new("UIGradient")
        local TabButtons = Instance.new("Frame")
        local TBSFrame = Instance.new("ScrollingFrame")
        local UIListLayout_2 = Instance.new("UIListLayout")
        local Line_3 = Instance.new("Frame")
        local TabWin = Instance.new("Frame")

        Content.Name = NeverZen:RandomString()
        Content.Parent = CoreGui;
        Content.ResetOnSpawn = false
        Content.IgnoreGuiInset = true
        Content.ZIndexBehavior = Enum.ZIndexBehavior.Global;

        table.insert(NeverZen.Guis, Content);

        NeverZen.ProtectGui(Content);

        WindowFrame.Name = NeverZen:RandomString()
        WindowFrame.Parent = Content
        WindowFrame.BackgroundColor3 = NeverZen.Theme.WindowBackgroundColor
        WindowFrame.BackgroundTransparency = 0.1
        WindowFrame.BorderColor3 = Color3.fromRGB(0, 0, 0)
        WindowFrame.BorderSizePixel = 0
        WindowFrame.ClipsDescendants = true
        WindowFrame.Position = UDim2.new(0, 177, 0, 177)
        WindowFrame.Size = UDim2.new(0,0,0,0)
        WindowFrame.Active = true

        table.insert(NeverZen.WindowSignal.FrameMemory.WindowBackgroundColor , WindowFrame)


        if config.Shadow then
            local DropShadow = Instance.new("ImageLabel")

            DropShadow.Name = NeverZen:RandomString()
            DropShadow.Parent = WindowFrame
            DropShadow.AnchorPoint = Vector2.new(0.5, 0.5)
            DropShadow.BackgroundTransparency = 1.000
            DropShadow.BorderSizePixel = 0
            DropShadow.Position = UDim2.new(0.5, 0, 0.5, 0)
            DropShadow.Rotation = 0.01
            DropShadow.Size = UDim2.new(1, 47, 1, 47)
            DropShadow.ZIndex = -1
            DropShadow.Image = "rbxassetid://6015897843"
            DropShadow.ImageColor3 = Color3.fromRGB(0, 0, 0)
            DropShadow.ImageTransparency = 1
            DropShadow.ScaleType = Enum.ScaleType.Slice
            DropShadow.SliceCenter = Rect.new(49, 49, 450, 450)

            task.delay(1,function()
                TweenService:Create(DropShadow,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    ImageTransparency = 0.75
                }):Play()
            end)
        end

        TweenService:Create(WindowFrame,TweenInfo.new(1,Enum.EasingStyle.Back,Enum.EasingDirection.Out),{
            Size = config.Scale,
            Position = UDim2.new(0, 75, 0, 75)
        }):Play()

        if config.Acrylic == nil then
            config.Acrylic = true
        end

        if config.Acrylic then
            local Blur = NeverZen:SetBlur(WindowFrame)
            table.insert(NeverZen.Cleanups, Blur.Destroy);
        end;

        function NeverZen.WindowSignal:SetScale(new)
            NeverZen.WindowSignal.Config.Scale = new;
            TweenService:Create(WindowFrame,TweenInfo.new(0.4,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Size = new,
            }):Play()
        end;

        function NeverZen.WindowSignal:SetSubTitle(text)
            SubTitleText.Text = text or ""
        end;

        UICorner.CornerRadius = UDim.new(0, 4)
        UICorner.Parent = WindowFrame

        UIStroke.Transparency = 0.850
        UIStroke.Color = Color3.fromRGB(0, 25, 34)
        UIStroke.Parent = WindowFrame

        Header.Name = NeverZen:RandomString()
        Header.Parent = WindowFrame
        Header.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        Header.BackgroundTransparency = 1.000
        Header.BorderColor3 = Color3.fromRGB(0, 0, 0)
        Header.BorderSizePixel = 0
        Header.ClipsDescendants = true
        Header.Size = UDim2.new(1, 0, 0, 45)
        Header.Position = UDim2.new(0,0,0,-50)
        Header.Active = true

        task.delay(0.2,function()
            TweenService:Create(Header,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.new(0,0,0,0)
            }):Play()
        end)

        HeaderText.Name = NeverZen:RandomString()
        HeaderText.Parent = Header
        HeaderText.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        HeaderText.BackgroundTransparency = 1.000
        HeaderText.BorderColor3 = Color3.fromRGB(0, 0, 0)
        HeaderText.BorderSizePixel = 0
        HeaderText.Position = UDim2.new(0, 10, 0, 3)
        HeaderText.Size = UDim2.new(0, 160, 1, -20)
        HeaderText.Font = Enum.Font.GothamBold
        HeaderText.Text = config.Name;
        HeaderText.TextColor3 = NeverZen.Theme.HeadText
        HeaderText.TextScaled = false
        HeaderText.TextXAlignment = Enum.TextXAlignment.Left
        HeaderText.TextSize = 25.000
        HeaderText.TextWrapped = true

        table.insert(NeverZen.WindowSignal.FrameMemory.HeadText , HeaderText)

        task.delay(0.4,function()
            TweenService:Create(HeaderText,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.new(0, 10, 0, 5)
            }):Play()
        end)

        Line.Name = NeverZen:RandomString()
        Line.Parent = Header
        Line.AnchorPoint = Vector2.new(0, 1)
        Line.BackgroundColor3 =NeverZen.Theme.LineColor
        Line.BorderColor3 = Color3.fromRGB(0, 0, 0)
        Line.BorderSizePixel = 0
        Line.Position = UDim2.new(0, 170, 1, 0)
        Line.Size = UDim2.new(1, -170, 0, 1)

        SubTitleText.Name = NeverZen:RandomString()
        SubTitleText.Parent = Header
        SubTitleText.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        SubTitleText.BackgroundTransparency = 1.000
        SubTitleText.BorderColor3 = Color3.fromRGB(0, 0, 0)
        SubTitleText.BorderSizePixel = 0
        SubTitleText.AnchorPoint = Vector2.new(0, 0.5)
        SubTitleText.Position = UDim2.new(0, 10, 0.7, 0)
        SubTitleText.Size = UDim2.new(0, 160, 0, 15)
        SubTitleText.Font = Enum.Font.GothamMedium
        SubTitleText.Text = config.SubTitle or ""
        SubTitleText.TextColor3 = NeverZen.Theme.HeadText
        SubTitleText.TextSize = 12.000
        SubTitleText.TextTransparency = 0.500
        SubTitleText.TextXAlignment = Enum.TextXAlignment.Left
        SubTitleText.ClipsDescendants = true

        Frame.Parent = Header
        Frame.AnchorPoint = Vector2.new(1, 0.5)
        Frame.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        Frame.BackgroundTransparency = 1.000
        Frame.BorderColor3 = Color3.fromRGB(0, 0, 0)
        Frame.BorderSizePixel = 0
        Frame.Position = UDim2.new(1, -10, -0.5, 0)
        Frame.Size = UDim2.new(0, 150, 0.5, 0)
        Frame.ZIndex = 5

        task.delay(0.6,function()
            TweenService:Create(Frame,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.new(1, -10, 0.5, 0)
            }):Play()
        end)

        UIListLayout.Parent = Frame
        UIListLayout.FillDirection = Enum.FillDirection.Horizontal
        UIListLayout.HorizontalAlignment = Enum.HorizontalAlignment.Right
        UIListLayout.SortOrder = Enum.SortOrder.LayoutOrder
        UIListLayout.VerticalAlignment = Enum.VerticalAlignment.Center
        UIListLayout.Padding = UDim.new(0, 5)

        SearchFrame.Name = NeverZen:RandomString()
        SearchFrame.Parent = Frame
        SearchFrame.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        SearchFrame.BackgroundTransparency = 1.000
        SearchFrame.BorderColor3 = Color3.fromRGB(0, 0, 0)
        SearchFrame.BorderSizePixel = 0
        SearchFrame.ClipsDescendants = true
        SearchFrame.Size = UDim2.new(0, 140, 0, 22)

        SearchButton.Name = NeverZen:RandomString()
        SearchButton.Parent = SearchFrame
        SearchButton.AnchorPoint = Vector2.new(1, 0.5)
        SearchButton.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        SearchButton.BackgroundTransparency = 1.000
        SearchButton.BorderColor3 = Color3.fromRGB(0, 0, 0)
        SearchButton.BorderSizePixel = 0
        SearchButton.Position = UDim2.new(1, -2, 0.5, 0)
        SearchButton.Size = UDim2.new(0.800000012, 0, 0.800000012, 0)
        SearchButton.SizeConstraint = Enum.SizeConstraint.RelativeYY
        SearchButton.Image = "rbxassetid://10734943674"
        SearchButton.ImageTransparency = 0.200

        UIStroke_2.Color = NeverZen.Theme.LineColor;
        UIStroke_2.Parent = SearchFrame

        UICorner_2.CornerRadius = UDim.new(0, 4)
        UICorner_2.Parent = SearchFrame

        TextBox.Parent = SearchFrame
        TextBox.AnchorPoint = Vector2.new(0, 0.5)
        TextBox.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        TextBox.BackgroundTransparency = 1.000
        TextBox.BorderColor3 = Color3.fromRGB(0, 0, 0)
        TextBox.BorderSizePixel = 0
        TextBox.Position = UDim2.new(0, 5, 0.5, 0)
        TextBox.Size = UDim2.new(1, -27, 0.649999976, 0)
        TextBox.ClearTextOnFocus = false
        TextBox.Font = Enum.Font.GothamMedium
        TextBox.PlaceholderText = "Search"
        TextBox.Text = ""
        TextBox.TextColor3 = Color3.fromRGB(255, 255, 255)
        TextBox.TextSize = 14.000
        TextBox.TextTransparency = 0.200
        TextBox.TextXAlignment = Enum.TextXAlignment.Left

        TextBox:GetPropertyChangedSignal('Text'):Connect(function()

            if NeverZen.WindowSignal.SelectedTab then
                if TextBox.Text:byte() then
                    NeverZen.WindowSignal.SelectedTab.Search(TextBox.Text);
                else
                    NeverZen.WindowSignal.SelectedTab.Search(nil);
                end
            end;
        end)

        MinButton.Name = NeverZen:RandomString()
        MinButton.Parent = Frame
        MinButton.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        MinButton.BackgroundTransparency = 1.000
        MinButton.BorderColor3 = Color3.fromRGB(0, 0, 0)
        MinButton.BorderSizePixel = 0
        MinButton.Size = UDim2.new(1, 0, 1, 0)
        MinButton.SizeConstraint = Enum.SizeConstraint.RelativeYY
        MinButton.Image = NeverZen:GetIcon('scan')
        MinButton.ImageTransparency = 0.200

        Line_2.Name = NeverZen:RandomString()
        Line_2.Parent = WindowFrame
        Line_2.BackgroundColor3 =NeverZen.Theme.LineColor
        Line_2.BorderColor3 = Color3.fromRGB(0, 0, 0)
        Line_2.BorderSizePixel = 0
        Line_2.Position = UDim2.new(0, 170, 0, 0)
        Line_2.Size = UDim2.new(0, 1, 1, 0)

        BthFrames.Name = NeverZen:RandomString()
        BthFrames.Parent = WindowFrame
        BthFrames.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        BthFrames.BackgroundTransparency = 1.000
        BthFrames.BorderColor3 = Color3.fromRGB(0, 0, 0)
        BthFrames.BorderSizePixel = 0
        BthFrames.Position = UDim2.new(-1, 0, 0, 45)
        BthFrames.Size = UDim2.new(0, 170, 1, -45)

        task.delay(0.3,function()
            TweenService:Create(BthFrames,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.new(0, 0, 0, 45)
            }):Play()
        end)

        InformationFrame.Name = NeverZen:RandomString()
        InformationFrame.Parent = BthFrames
        InformationFrame.AnchorPoint = Vector2.new(0, 1)
        InformationFrame.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        InformationFrame.BackgroundTransparency = 1.000
        InformationFrame.BorderColor3 = Color3.fromRGB(0, 0, 0)
        InformationFrame.BorderSizePixel = 0
        InformationFrame.Position = UDim2.new(0, 0, 1, 55)
        InformationFrame.Size = UDim2.new(1, 0, 0, 45)
        InformationFrame.Visible = config.ShowProfile

        task.delay(0.3,function()
            TweenService:Create(InformationFrame,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.new(0, 0, 1, 0)
            }):Play()
        end)

        ProfileIcon.Name = NeverZen:RandomString()
        ProfileIcon.Parent = InformationFrame
        ProfileIcon.Active = true
        ProfileIcon.AnchorPoint = Vector2.new(0, 0.5)
        ProfileIcon.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        ProfileIcon.BackgroundTransparency = 1.000
        ProfileIcon.BorderColor3 = Color3.fromRGB(0, 0, 0)
        ProfileIcon.BorderSizePixel = 0
        ProfileIcon.Position = UDim2.new(0, 5, 1.3, 0)
        ProfileIcon.Size = UDim2.new(0, 35, 0, 35)
        pcall(function()
            ProfileIcon.Image = Players:GetUserThumbnailAsync(LocalPlayer.UserId,Enum.ThumbnailType.HeadShot,Enum.ThumbnailSize.Size150x150)
        end)
        task.delay(0.45,function()
            TweenService:Create(ProfileIcon,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.new(0, 5, 0.5, 0)
            }):Play()
        end)

        UICorner_3.CornerRadius = UDim.new(1, 0)
        UICorner_3.Parent = ProfileIcon

        UIStroke_3.Thickness = 2.000
        UIStroke_3.Color =NeverZen.Theme.LineColor
        UIStroke_3.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
        UIStroke_3.Parent = ProfileIcon

        UsernameText.Name = NeverZen:RandomString()
        UsernameText.Parent = InformationFrame
        UsernameText.AnchorPoint = Vector2.new(0, 0.5)
        UsernameText.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        UsernameText.BackgroundTransparency = 1.000
        UsernameText.BorderColor3 = Color3.fromRGB(0, 0, 0)
        UsernameText.BorderSizePixel = 0
        UsernameText.Position = UDim2.new(0, 47, 1.4, 0)
        UsernameText.Size = UDim2.new(1, -35, 0, -25)
        UsernameText.Font = Enum.Font.GothamBold
        UsernameText.Text = string.sub(LocalPlayer.DisplayName , 0, math.round(#LocalPlayer.DisplayName / 2))..string.rep("*",math.round(#LocalPlayer.DisplayName / 2));
        UsernameText.TextColor3 = Color3.fromRGB(206, 206, 206)
        UsernameText.TextSize = 14.000
        UsernameText.TextXAlignment = Enum.TextXAlignment.Left

        task.delay(0.5,function()
            TweenService:Create(UsernameText,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.new(0, 47, 0.5, 0)
            }):Play()
        end)

        UIGradient.Rotation = 90
        UIGradient.Transparency = NumberSequence.new{NumberSequenceKeypoint.new(0.00, 1.00), NumberSequenceKeypoint.new(0.20, 0.24), NumberSequenceKeypoint.new(0.50, 0.00), NumberSequenceKeypoint.new(0.80, 0.24), NumberSequenceKeypoint.new(1.00, 1.00)}
        UIGradient.Parent = UsernameText

        TabButtons.Name = NeverZen:RandomString()
        TabButtons.Parent = BthFrames
        TabButtons.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        TabButtons.BackgroundTransparency = 1.000
        TabButtons.BorderColor3 = Color3.fromRGB(0, 0, 0)
        TabButtons.BorderSizePixel = 0
        TabButtons.ClipsDescendants = true
        TabButtons.Size = UDim2.new(0, 170, 1.13661206, -100)

        TBSFrame.Name = NeverZen:RandomString()
        TBSFrame.Parent = TabButtons
        TBSFrame.Active = true
        TBSFrame.AnchorPoint = Vector2.new(0.5, 0.5)
        TBSFrame.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        TBSFrame.BackgroundTransparency = 1.000
        TBSFrame.BorderColor3 = Color3.fromRGB(0, 0, 0)
        TBSFrame.BorderSizePixel = 0
        TBSFrame.ClipsDescendants = false
        TBSFrame.Position = UDim2.new(-0.4, 0, 0.5, 0)
        TBSFrame.Size = UDim2.new(1, -5, 1, -5)
        TBSFrame.ZIndex = 2
        TBSFrame.BottomImage = ""
        TBSFrame.ScrollBarThickness = 0
        TBSFrame.TopImage = ""

        task.delay(0.3,function()
            TweenService:Create(TBSFrame,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.new(0.5, 0, 0.5, 0)
            }):Play()
        end)

        UIListLayout_2.Parent = TBSFrame
        UIListLayout_2.HorizontalAlignment = Enum.HorizontalAlignment.Center
        UIListLayout_2.SortOrder = Enum.SortOrder.LayoutOrder
        UIListLayout_2.Padding = UDim.new(0, 3)

        UIListLayout_2:GetPropertyChangedSignal('AbsoluteContentSize'):Connect(function()
            TBSFrame.CanvasSize = UDim2.fromOffset(0,UIListLayout_2.AbsoluteContentSize.Y + 5)
        end)

        Line_3.Name = NeverZen:RandomString()
        Line_3.Parent = BthFrames
        Line_3.AnchorPoint = Vector2.new(0, 1)
        Line_3.BackgroundColor3 =NeverZen.Theme.LineColor
        Line_3.BorderColor3 = Color3.fromRGB(0, 0, 0)
        Line_3.BorderSizePixel = 0
        Line_3.Position = UDim2.new(0, 0, 1, -45)
        Line_3.Size = UDim2.new(0, 170, 0, 1)
        Line_3.Visible = config.ShowProfile

        TabWin.Name = NeverZen:RandomString()
        TabWin.Parent = WindowFrame
        TabWin.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        TabWin.BackgroundTransparency = 1.000
        TabWin.BorderColor3 = Color3.fromRGB(0, 0, 0)
        TabWin.BorderSizePixel = 0
        TabWin.Position = UDim2.new(0, 170, 1, 45)
        TabWin.Size = UDim2.new(1, -170, 1, -45)
        TabWin.ZIndex = 2

        task.delay(0.3,function()
            TweenService:Create(TabWin,TweenInfo.new(0.8,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.new(0, 170, 0, 45)
            }):Play()
        end);

        function NeverZen.WindowSignal:StatusBar()

            local Statusbar = Instance.new("Frame")
            local UIListLayout = Instance.new("UIListLayout")

            Statusbar.Name = NeverZen:RandomString();
            Statusbar.Parent = Content;
            Statusbar.AnchorPoint = Vector2.new(1, 0)
            Statusbar.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            Statusbar.BackgroundTransparency = 1.000
            Statusbar.BorderColor3 = Color3.fromRGB(0, 0, 0)
            Statusbar.BorderSizePixel = 0
            Statusbar.Position = UDim2.new(1, -5, 0, 5)
            Statusbar.Size = UDim2.new(0, 150, 0, 1)

            UIListLayout.Parent = Statusbar
            UIListLayout.HorizontalAlignment = Enum.HorizontalAlignment.Right
            UIListLayout.SortOrder = Enum.SortOrder.LayoutOrder
            UIListLayout.Padding = UDim.new(0, 3);

            return {
                create = function(name)
                    local Frame = Instance.new("Frame")
                    local UICorner = Instance.new("UICorner")
                    local Label = Instance.new("TextLabel")

                    Frame.Parent = Statusbar
                    Frame.BackgroundColor3 = NeverZen.Theme.WindowBackgroundColor
                    Frame.BackgroundTransparency = 0.100
                    Frame.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Frame.BorderSizePixel = 0
                    Frame.Size = UDim2.new(0, 250, 0, 20)

                    UICorner.CornerRadius = UDim.new(0, 4)
                    UICorner.Parent = Frame

                    Label.Name = NeverZen:RandomString()
                    Label.Parent = Frame
                    Label.AnchorPoint = Vector2.new(0.5, 0.5)
                    Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Label.BackgroundTransparency = 1.000
                    Label.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Label.BorderSizePixel = 0
                    Label.Position = UDim2.new(0.5, 0, 0.5, 0)
                    Label.Size = UDim2.new(1, -10, 0.699999988, 0)
                    Label.Font = Enum.Font.GothamMedium
                    Label.Text = name or ""
                    Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                    Label.TextSize = 14.000
                    Label.TextXAlignment = Enum.TextXAlignment.Left

                    return {
                        Visible = function(self,a)
                            if a then
                                Frame.Visible = true
                            else
                                Frame.Visible = false
                            end
                        end,

                        Text = function(self , name)
                            Label.Text = name or ""
                        end,
                    }
                end,
            };
        end;

        function NeverZen.WindowSignal:AddLabel(name)
            local TBSTitle = Instance.new("TextLabel")

            TBSTitle.Name = NeverZen:RandomString()
            TBSTitle.Parent = TBSFrame
            TBSTitle.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            TBSTitle.BackgroundTransparency = 1.000
            TBSTitle.BorderColor3 = Color3.fromRGB(0, 0, 0)
            TBSTitle.BorderSizePixel = 0
            TBSTitle.Size = UDim2.new(1, -17, 0, 15)
            TBSTitle.ZIndex = 5
            TBSTitle.Font = Enum.Font.GothamBold
            TBSTitle.Text = name
            TBSTitle.TextColor3 = Color3.fromRGB(255, 255, 255)
            TBSTitle.TextSize = 14.000
            TBSTitle.TextTransparency = 1
            TBSTitle.TextXAlignment = Enum.TextXAlignment.Left

            task.delay(#NeverZen.WindowSignal.Tabs / 5,function()
                TweenService:Create(TBSTitle,TweenInfo.new(0.45),{
                    TextTransparency = 0.75
                }):Play()
            end)

            table.insert(NeverZen.WindowSignal.Tabs,{TBSTitle});
        end;

        function NeverZen.WindowSignal:Dialog(config)
            local Handle = {
                Close = function() end,
            };

            table.insert(NeverZen.WindowSignal.DialogQueue , {Config = config , Handle = Handle});

            NeverZen.WindowSignal:ProcessDialogQueue()

            return Handle;
        end;

        function NeverZen.WindowSignal:ProcessDialogQueue()
            if NeverZen.WindowSignal.DialogActive then
                return;
            end;

            local Item = table.remove(NeverZen.WindowSignal.DialogQueue , 1);

            if not Item then
                return;
            end;

            NeverZen.WindowSignal.DialogActive = true;

            local Built = NeverZen.WindowSignal:BuildDialog(Item.Config);

            Item.Handle.Close = Built.Close;
        end;

        function NeverZen.WindowSignal:BuildDialog(config)
            config = config or {};
            config.Title = config.Title or "Dialog";
            config.Description = config.Description or "";
            config.Buttons = config.Buttons or {};

            local Overlay = Instance.new("Frame")
            local DialogFrame = Instance.new("CanvasGroup")
            local UICorner = Instance.new("UICorner")
            local UIStroke = Instance.new("UIStroke")
            local TitleLabel = Instance.new("TextLabel")
            local DescLabel = Instance.new("TextLabel")
            local ButtonHolder = Instance.new("Frame")
            local UIListLayout = Instance.new("UIListLayout")

            Overlay.Name = NeverZen:RandomString()
            Overlay.Parent = WindowFrame
            Overlay.BackgroundColor3 = Color3.fromRGB(0, 0, 0)
            Overlay.BackgroundTransparency = 1
            Overlay.BorderSizePixel = 0
            Overlay.Size = UDim2.fromScale(1, 1)
            Overlay.ZIndex = 300
            Overlay.Active = true

            TweenService:Create(Overlay,TweenInfo.new(0.2),{
                BackgroundTransparency = 0.5
            }):Play()

            DialogFrame.Name = NeverZen:RandomString()
            DialogFrame.Parent = Overlay
            DialogFrame.AnchorPoint = Vector2.new(0.5, 0.5)
            DialogFrame.BackgroundColor3 = NeverZen.Theme.WindowBackgroundColor
            DialogFrame.BackgroundTransparency = 0.05
            DialogFrame.BorderSizePixel = 0
            DialogFrame.Position = UDim2.new(0.5, 0, 0.45, 0)
            DialogFrame.Size = UDim2.new(0, 260, 0, 0)
            DialogFrame.ClipsDescendants = true
            DialogFrame.ZIndex = 301

            table.insert(NeverZen.WindowSignal.ActiveDialogs , {Overlay = Overlay , DialogFrame = DialogFrame , CurrentTween = nil , GroupTween = nil , State = true})

            UICorner.CornerRadius = UDim.new(0, 5)
            UICorner.Parent = DialogFrame

            UIStroke.Color = NeverZen.Theme.BackgroundColor
            UIStroke.Parent = DialogFrame

            TitleLabel.Name = NeverZen:RandomString()
            TitleLabel.Parent = DialogFrame
            TitleLabel.BackgroundTransparency = 1
            TitleLabel.BorderSizePixel = 0
            TitleLabel.Position = UDim2.new(0, 12, 0, 10)
            TitleLabel.Size = UDim2.new(1, -24, 0, 20)
            TitleLabel.Font = Enum.Font.GothamBold
            TitleLabel.Text = config.Title
            TitleLabel.TextColor3 = NeverZen.Theme.HeadText
            TitleLabel.TextSize = 15
            TitleLabel.TextXAlignment = Enum.TextXAlignment.Left
            TitleLabel.ZIndex = 302

            DescLabel.Name = NeverZen:RandomString()
            DescLabel.Parent = DialogFrame
            DescLabel.BackgroundTransparency = 1
            DescLabel.BorderSizePixel = 0
            DescLabel.Position = UDim2.new(0, 12, 0, 32)
            DescLabel.Font = Enum.Font.GothamMedium
            DescLabel.Text = config.Description
            DescLabel.TextColor3 = Color3.fromRGB(255, 255, 255)
            DescLabel.TextTransparency = 0.25
            DescLabel.TextSize = 13
            DescLabel.TextWrapped = true
            DescLabel.TextXAlignment = Enum.TextXAlignment.Left
            DescLabel.TextYAlignment = Enum.TextYAlignment.Top
            DescLabel.ZIndex = 302

            local descWidth = 260 - 24
            local descTextSize = TextService:GetTextSize(config.Description , DescLabel.TextSize , DescLabel.Font , Vector2.new(descWidth , math.huge))

            DescLabel.Size = UDim2.new(1, -24, 0, descTextSize.Y)

            ButtonHolder.Name = NeverZen:RandomString()
            ButtonHolder.Parent = DialogFrame
            ButtonHolder.BackgroundTransparency = 1
            ButtonHolder.BorderSizePixel = 0
            ButtonHolder.Size = UDim2.new(1, -24, 0, 25)
            ButtonHolder.ZIndex = 302

            UIListLayout.Parent = ButtonHolder
            UIListLayout.FillDirection = Enum.FillDirection.Horizontal
            UIListLayout.HorizontalAlignment = Enum.HorizontalAlignment.Right
            UIListLayout.SortOrder = Enum.SortOrder.LayoutOrder
            UIListLayout.Padding = UDim.new(0, 6)

            local function Close()
                TweenService:Create(Overlay,TweenInfo.new(0.2),{
                    BackgroundTransparency = 1
                }):Play()

                TweenService:Create(DialogFrame,TweenInfo.new(0.2),{
                    Size = UDim2.new(0, 260, 0, 0)
                }):Play()

                task.wait(0.2)
                local idx;

                for i,v2 in next , NeverZen.WindowSignal.ActiveDialogs do
                    if v2.Overlay == Overlay then
                        idx = i;
                        break;
                    end;
                end;

                if idx then
                    table.remove(NeverZen.WindowSignal.ActiveDialogs , idx)
                end;

                Overlay:Destroy()

                NeverZen.WindowSignal.DialogActive = false;
                NeverZen.WindowSignal:ProcessDialogQueue()
            end;

            for i,v in next , config.Buttons do
                local Bth = Instance.new("Frame")
                local UICorner_b = Instance.new("UICorner")
                local UIStroke_b = Instance.new("UIStroke")
                local Label = Instance.new("TextLabel")

                Bth.Name = NeverZen:RandomString()
                Bth.Parent = ButtonHolder
                Bth.BackgroundColor3 = NeverZen.Theme.BackgroundColor
                Bth.BorderSizePixel = 0
                Bth.Size = UDim2.new(0, 80, 1, 0)
                Bth.ZIndex = 302

                UICorner_b.CornerRadius = UDim.new(0, 4)
                UICorner_b.Parent = Bth

                UIStroke_b.Color = NeverZen.Theme.StrokeColor
                UIStroke_b.Parent = Bth

                Label.Parent = Bth
                Label.AnchorPoint = Vector2.new(0.5, 0.5)
                Label.BackgroundTransparency = 1
                Label.BorderSizePixel = 0
                Label.Position = UDim2.new(0.5, 0, 0.5, 0)
                Label.Size = UDim2.new(1, -10, 0.65, 0)
                Label.Font = Enum.Font.GothamMedium
                Label.Text = v.Name or "Button"
                Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                Label.TextTransparency = 0.1
                Label.TextSize = 13
                Label.ZIndex = 303

                local button = NeverZen:NewInput(Bth,function()
                    if not Content.Enabled or not Content.Parent then
                        return;
                    end;

                    if v.Callback then
                        v.Callback()
                    end;

                    Close()
                end);

                button.MouseEnter:Connect(function()
                    TweenService:Create(Bth,TweenInfo.new(0.1),{
                        BackgroundColor3 = NeverZen.Theme.Hightlight
                    }):Play()
                end)

                button.MouseLeave:Connect(function()
                    TweenService:Create(Bth,TweenInfo.new(0.1),{
                        BackgroundColor3 = NeverZen.Theme.BackgroundColor
                    }):Play()
                end)
            end;

            task.wait()

            local totalHeight = 32 + descTextSize.Y + 10 + 25 + 12

            ButtonHolder.Position = UDim2.new(0, 12, 0, totalHeight - 37)

            TweenService:Create(DialogFrame,TweenInfo.new(0.3,Enum.EasingStyle.Back,Enum.EasingDirection.Out),{
                Size = UDim2.new(0, 260, 0, totalHeight)
            }):Play()

            return {
                Close = Close,
            };
        end;

        function NeverZen.WindowSignal:AddTab(config)
            config = config or {};
            config.Name = config.Name or 'Example';
            config.Icon = config.Icon or "target";
            config.SingleMode = config.SingleMode or false;

            local TabSignal = {};
            local TabButton = Instance.new("Frame")
            local UICorner = Instance.new("UICorner")
            local TabIcon = Instance.new("ImageLabel")
            local TabName = Instance.new("TextLabel")

            TabButton.Name = NeverZen:RandomString()
            TabButton.Parent = TBSFrame
            TabButton.BackgroundColor3 = NeverZen.Theme.BackgroundColor2
            TabButton.BorderColor3 = Color3.fromRGB(0, 0, 0)
            TabButton.BorderSizePixel = 0
            TabButton.Size = UDim2.new(0, 0, 0, 35)
            TabButton.ZIndex = 5

            UICorner.CornerRadius = UDim.new(0, 4)
            UICorner.Parent = TabButton

            TabIcon.Name = NeverZen:RandomString()
            TabIcon.Parent = TabButton
            TabIcon.AnchorPoint = Vector2.new(0, 0.5)
            TabIcon.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            TabIcon.BackgroundTransparency = 1.000
            TabIcon.BorderColor3 = Color3.fromRGB(0, 0, 0)
            TabIcon.BorderSizePixel = 0
            TabIcon.Position = UDim2.new(0, 7, 0.5, 0)
            TabIcon.Size = UDim2.new(0, 20, 0, 20)
            TabIcon.ZIndex = 5
            TabIcon.Image = NeverZen:GetIcon(config.Icon);
            TabIcon.ImageTransparency = 1
            TabIcon.ImageColor3 = NeverZen.Theme.IconColor

            TabName.Name = NeverZen:RandomString()
            TabName.Parent = TabButton
            TabName.AnchorPoint = Vector2.new(0, 0.5)
            TabName.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            TabName.BackgroundTransparency = 1.000
            TabName.BorderColor3 = Color3.fromRGB(0, 0, 0)
            TabName.BorderSizePixel = 0
            TabName.Position = UDim2.new(0, 37, 0.5, 0)
            TabName.Size = UDim2.new(1, -45, 0, 15)
            TabName.ZIndex = 5
            TabName.Font = Enum.Font.GothamMedium
            TabName.Text = config.Name
            TabName.TextColor3 = Color3.fromRGB(255, 255, 255)
            TabName.TextScaled = true
            TabName.TextSize = 14.000
            TabName.TextTransparency = 1
            TabName.TextWrapped = true
            TabName.TextXAlignment = Enum.TextXAlignment.Left


            local TabFrame = Instance.new("Frame")
            local LeftFrame = Instance.new("ScrollingFrame")
            local UIListLayout = Instance.new("UIListLayout")
            local RightFrame = Instance.new("ScrollingFrame")
            local UIListLayout_2 = Instance.new("UIListLayout")
            local CTFrame = Instance.new("ScrollingFrame")
            local UIListLayoutAF = Instance.new("UIListLayout")

            TabFrame.Name = NeverZen:RandomString()
            TabFrame.Parent = TabWin
            TabFrame.AnchorPoint = Vector2.new(0.5, 0.5)
            TabFrame.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            TabFrame.BackgroundTransparency = 1.000
            TabFrame.BorderColor3 = Color3.fromRGB(0, 0, 0)
            TabFrame.BorderSizePixel = 0
            TabFrame.ClipsDescendants = true
            TabFrame.Position = UDim2.new(0.5, 0, 0.5, 0)
            TabFrame.Size = UDim2.new(1, -2, 1, -2)
            TabFrame.ZIndex = 4

            CTFrame.Name = NeverZen:RandomString()
            CTFrame.Parent = TabFrame
            CTFrame.Active = true
            CTFrame.AnchorPoint = Vector2.new(0.5, 0.5)
            CTFrame.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            CTFrame.BackgroundTransparency = 1.000
            CTFrame.BorderColor3 = Color3.fromRGB(0, 0, 0)
            CTFrame.BorderSizePixel = 0
            CTFrame.ClipsDescendants = false
            CTFrame.Position = UDim2.new(0.5, 0, 0.5, 0)
            CTFrame.Size = UDim2.new(1, -1, 1, -3)
            CTFrame.CanvasSize = UDim2.new(0, 0, 0, 450)
            CTFrame.ScrollBarThickness = 0
            CTFrame.VerticalScrollBarPosition = Enum.VerticalScrollBarPosition.Left

            UIListLayoutAF.Parent = CTFrame
            UIListLayoutAF.FillDirection = Enum.FillDirection.Horizontal
            UIListLayoutAF.HorizontalAlignment = Enum.HorizontalAlignment.Center
            UIListLayoutAF.SortOrder = Enum.SortOrder.LayoutOrder
            UIListLayoutAF.Padding = UDim.new(0, 2)


            LeftFrame.Name = NeverZen:RandomString()
            LeftFrame.Parent = CTFrame
            LeftFrame.Active = true
            LeftFrame.AnchorPoint = Vector2.new(0.5, 0.5)
            LeftFrame.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            LeftFrame.BackgroundTransparency = 1.000
            LeftFrame.BorderColor3 = Color3.fromRGB(0, 0, 0)
            LeftFrame.BorderSizePixel = 0
            LeftFrame.ClipsDescendants = false
            LeftFrame.Position = UDim2.new(0.25, 0, 0.5, 0)
            LeftFrame.Size = UDim2.new(0.5, -5, 1, -3)
            LeftFrame.ScrollBarThickness = 0
            LeftFrame.VerticalScrollBarPosition = Enum.VerticalScrollBarPosition.Left

            UIListLayout.Parent = LeftFrame
            UIListLayout.HorizontalAlignment = Enum.HorizontalAlignment.Center
            UIListLayout.SortOrder = Enum.SortOrder.LayoutOrder
            UIListLayout.Padding = UDim.new(0, 5)

            UIListLayout:GetPropertyChangedSignal('AbsoluteContentSize'):Connect(function()
                LeftFrame.CanvasSize = UDim2.fromOffset(0,UIListLayout.AbsoluteContentSize.Y + 5)
            end)

            RightFrame.Name = NeverZen:RandomString()
            RightFrame.Parent = CTFrame
            RightFrame.Active = true
            RightFrame.AnchorPoint = Vector2.new(0.5, 0.5)
            RightFrame.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            RightFrame.BackgroundTransparency = 1.000
            RightFrame.BorderColor3 = Color3.fromRGB(0, 0, 0)
            RightFrame.BorderSizePixel = 0
            RightFrame.ClipsDescendants = false
            RightFrame.Position = UDim2.new(0.75, 0, 0.5, 0)
            RightFrame.Size = UDim2.new(0.5, -5, 1, -3)
            RightFrame.ScrollBarThickness = 0

            UIListLayout_2.Parent = RightFrame
            UIListLayout_2.HorizontalAlignment = Enum.HorizontalAlignment.Center
            UIListLayout_2.SortOrder = Enum.SortOrder.LayoutOrder
            UIListLayout_2.Padding = UDim.new(0, 5)

            UIListLayout_2:GetPropertyChangedSignal('AbsoluteContentSize'):Connect(function()
                RightFrame.CanvasSize = UDim2.fromOffset(0,UIListLayout_2.AbsoluteContentSize.Y + 5)
            end)

            task.spawn(function()
                while true do task.wait(0.1)
                    if NeverZen.WindowSignal.Config.Scale.X.Offset <= NeverZen.MinimumTabSize or config.SingleMode then
                        UIListLayoutAF.FillDirection = Enum.FillDirection.Vertical
                        UIListLayoutAF.HorizontalAlignment = Enum.HorizontalAlignment.Center
                        UIListLayoutAF.SortOrder = Enum.SortOrder.LayoutOrder
                        CTFrame.ScrollingEnabled = true

                        TweenService:Create(RightFrame,TweenInfo.new(0.2),{
                            Size = UDim2.new(1,-5,0,UIListLayout_2.AbsoluteContentSize.Y + 2)
                        }):Play()

                        TweenService:Create(LeftFrame,TweenInfo.new(0.2),{
                            Size = UDim2.new(1, -5, 0,UIListLayout.AbsoluteContentSize.Y + 3)
                        }):Play()

                        TweenService:Create(UIListLayoutAF,TweenInfo.new(0.2),{
                            Padding = UDim.new(0, 2)
                        }):Play()

                        RightFrame.ScrollingEnabled = false
                        LeftFrame.ScrollingEnabled = false
                        RightFrame.CanvasPosition = Vector2.new(0,0)
                        LeftFrame.CanvasPosition = Vector2.new(0,0)
                        CTFrame.CanvasSize = UDim2.fromOffset(0,UIListLayoutAF.AbsoluteContentSize.Y)
                    else
                        CTFrame.CanvasSize = UDim2.fromOffset(0,0)

                        TweenService:Create(UIListLayoutAF,TweenInfo.new(0.2),{
                            Padding = UDim.new(0, 5)
                        }):Play()

                        TweenService:Create(RightFrame,TweenInfo.new(0.2),{
                            Size = UDim2.new(0.5, -5, 1, -3)
                        }):Play()

                        TweenService:Create(LeftFrame,TweenInfo.new(0.2),{
                            Size = UDim2.new(0.5, -5, 1, -3)
                        }):Play()

                        CTFrame.VerticalScrollBarPosition = Enum.VerticalScrollBarPosition.Left
                        UIListLayoutAF.FillDirection = Enum.FillDirection.Horizontal
                        UIListLayoutAF.HorizontalAlignment = Enum.HorizontalAlignment.Center
                        UIListLayoutAF.SortOrder = Enum.SortOrder.LayoutOrder
                        CTFrame.ScrollingEnabled = false
                        RightFrame.ScrollingEnabled = true
                        LeftFrame.ScrollingEnabled = true
                        CTFrame.CanvasPosition = Vector2.new(0,0)
                    end;
                end;
            end);

            local ToggleFunc = function(value)
                if value then
                    TabFrame.Visible = true;

                    TweenService:Create(TabButton,TweenInfo.new(0.2),{
                        BackgroundTransparency = 0.1
                    }):Play()

                    TweenService:Create(TabIcon,TweenInfo.new(0.3),{
                        ImageTransparency = 0.25,
                        Size = UDim2.new(0, 25, 0, 25),
                        Position = UDim2.new(0, 4, 0.5, 0)
                    }):Play()

                    TweenService:Create(TabName,TweenInfo.new(0.1),{
                        TextTransparency = 0.1,
                        Position = UDim2.new(0, 37, 0.5, 0)
                    }):Play()
                else
                    TabFrame.Visible = false;

                    TweenService:Create(TabButton,TweenInfo.new(0.2),{
                        BackgroundTransparency = 1
                    }):Play()

                    TweenService:Create(TabIcon,TweenInfo.new(0.3),{
                        ImageTransparency = 0.5,
                        Position = UDim2.new(0, 7, 0.5, 0),
                        Size = UDim2.new(0, 20, 0, 20)
                    }):Play()

                    TweenService:Create(TabName,TweenInfo.new(0.1),{
                        TextTransparency = 0.2,
                        Position = UDim2.new(0, 33, 0.5, 0)
                    }):Play()
                end;
            end;

            local itemForSearch = {};

            local searchItem = function(q)
                if q and q:byte() then
                    for i,v in next , itemForSearch do
                        if (i % 25) == 1 then
                            task.wait()
                        end

                        if string.find(string.lower(v.Name) , string.lower(q) , 1, true) then
                            v.Frame.Visible = true;
                            task.wait()
                        else
                            v.Frame.Visible = false;
                        end;
                    end;
                else
                    for i,v in next , itemForSearch do
                        if (i % 25) == 1 then
                            task.wait()
                        end
                        v.Frame.Visible = true;
                    end;
                end;
            end;

            local TabIden = {
                call = ToggleFunc,
                target = TabButton,
                Search = searchItem,
            };


            task.delay(#NeverZen.WindowSignal.Tabs / 8,function()
                TweenService:Create(TabButton,TweenInfo.new(0.35),{
                    Size = UDim2.new(1, 0, 0, 35)
                }):Play()
            end)

            ToggleFunc(NeverZen.WindowSignal.SelectedTab == nil and true)

            table.insert(NeverZen.WindowSignal.Tabs,TabIden);

            NeverZen.WindowSignal.SelectedTab = TabIden;

            task.delay(0.1,function()
                NeverZen.WindowSignal.SelectedTab = TabIden;
            end)

            NeverZen:NewInput(TabButton,function()
                if not Content.Enabled or not Content.Parent then
                    return;
                end;

                NeverZen.WindowSignal.SelectedTab = TabIden;

                for i,v in next , NeverZen.WindowSignal.Tabs do
                    if v.target == TabButton then
                        ToggleFunc(true)
                    else
                        if v.call then
                            v.call(false)
                        end
                    end;
                end;
            end);

            function TabSignal:AddSection(Config)
                Config = Config or {};

                Config.Name = Config.Name or "Section";
                Config.Position = Config.Position or "left";

                local SectionSignal = {};

                local Section = Instance.new("Frame")
                local UICorner = Instance.new("UICorner")
                local UIStroke = Instance.new("UIStroke")
                local head = Instance.new("Frame")
                local Label = Instance.new("TextLabel")
                local Frame = Instance.new("Frame")
                local UIListLayout = Instance.new("UIListLayout")

                Section.Name = NeverZen:RandomString()
                Section.Parent = (string.lower(Config.Position) == "left" and LeftFrame) or RightFrame;
                Section.BackgroundColor3 = NeverZen.Theme.SectionColor
                Section.BorderColor3 = Color3.fromRGB(0, 0, 0)
                Section.BorderSizePixel = 0
                Section.ClipsDescendants = true
                Section.Size = UDim2.new(1, 0, 0, 25)

                UICorner.CornerRadius = UDim.new(0, 4)
                UICorner.Parent = Section

                UIStroke.Color = NeverZen.Theme.BackgroundColor
                UIStroke.Parent = Section

                head.Name = "head"
                head.Parent = Section
                head.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                head.BackgroundTransparency = 1.000
                head.BorderColor3 = Color3.fromRGB(0, 0, 0)
                head.BorderSizePixel = 0
                head.Size = UDim2.new(1, 0, 0, 24)

                Label.Name = "Label"
                Label.Parent = head
                Label.AnchorPoint = Vector2.new(0.5, 0)
                Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                Label.BackgroundTransparency = 1.000
                Label.BorderColor3 = Color3.fromRGB(0, 0, 0)
                Label.BorderSizePixel = 0
                Label.Position = UDim2.new(0.5, 0, 0, 2)
                Label.Size = UDim2.new(1, -10, 0, 20)
                Label.Font = Enum.Font.GothamMedium
                Label.Text = Config.Name
                Label.TextColor3 = Color3.fromRGB(254, 254, 254)
                Label.TextSize = 14.000
                Label.TextTransparency = 0.200
                Label.TextXAlignment = Enum.TextXAlignment.Left

                Frame.Parent = head
                Frame.AnchorPoint = Vector2.new(0, 1)
                Frame.BackgroundColor3 = NeverZen.Theme.BackgroundColor
                Frame.BorderColor3 = Color3.fromRGB(0, 0, 0)
                Frame.BorderSizePixel = 0
                Frame.Position = UDim2.new(0, 0, 1, 0)
                Frame.Size = UDim2.new(1, 0, 0, 1)
                Frame.ZIndex = 6

                UIListLayout.Parent = Section
                UIListLayout.HorizontalAlignment = Enum.HorizontalAlignment.Center
                UIListLayout.SortOrder = Enum.SortOrder.LayoutOrder
                UIListLayout.Padding = UDim.new(0, 3)

                UIListLayout:GetPropertyChangedSignal('AbsoluteContentSize'):Connect(function()
                    TweenService:Create(Section,TweenInfo.new(0.3,Enum.EasingStyle.Quint),{
                        Size = UDim2.new(1, 0, 0, UIListLayout.AbsoluteContentSize.Y + 3)
                    }):Play()
                end)

                function SectionSignal:AddDivider(config)
                    config = config or {};
                    config.Color = config.Color or NeverZen.Theme.LineColor;
                    config.Height = config.Height or 1;

                    local Divider = Instance.new("Frame");
                    local UICorner = Instance.new("UICorner");

                    table.insert(itemForSearch,{
                        Frame = Divider,
                        Name = ""
                    });

                    Divider.Name = NeverZen:RandomString();
                    Divider.Parent = Section;
                    Divider.BackgroundColor3 = config.Color;
                    Divider.BorderColor3 = Color3.fromRGB(0, 0, 0);
                    Divider.BorderSizePixel = 0;
                    Divider.Size = UDim2.new(1, -10, 0, config.Height);

                    UICorner.CornerRadius = UDim.new(0, 2);
                    UICorner.Parent = Divider;

                    return {
                        SetColor = function(self, newColor)
                            config.Color = newColor;
                            Divider.BackgroundColor3 = newColor;
                        end,
                        
                        SetHeight = function(self, newHeight)
                            config.Height = newHeight;
                            Divider.Size = UDim2.new(1, -10, 0, newHeight);
                        end,
                        
                        Visible = function(self, value)
                            Divider.Visible = value;
                        end,
                        
                        Destroy = function(self)
                            Divider:Destroy();
                        end
                    };
                end;

                function SectionSignal:AddToggle(config)
                    config = config or {};
                    config.Default = config.Default or false;
                    config.Name = config.Name or "Toggle";
                    config.Callback = config.Callback or function() end;
                    if config.Flag and NeverZen.Flags[config.Flag] ~= nil then
                        config.Default = NeverZen.Flags[config.Flag]
                    end;

                    local Toggle = Instance.new("Frame")
                    local Label = Instance.new("TextLabel")
                    local sys = Instance.new("Frame")
                    local UICorner = Instance.new("UICorner")
                    local color = Instance.new("Frame")
                    local UICorner_2 = Instance.new("UICorner")
                    local UIStroke = Instance.new("UIStroke")

                    table.insert(itemForSearch,{
                        Frame = Toggle,
                        Name = config.Name
                    })

                    Toggle.Name = NeverZen:RandomString()
                    Toggle.Parent = Section
                    Toggle.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Toggle.BackgroundTransparency = 1.000
                    Toggle.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Toggle.BorderSizePixel = 0
                    Toggle.Size = UDim2.new(1, -5, 0, 25)

                    Label.Name = "Label"
                    Label.Parent = Toggle
                    Label.AnchorPoint = Vector2.new(0, 0.5)
                    Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Label.BackgroundTransparency = 1.000
                    Label.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Label.BorderSizePixel = 0
                    Label.Position = UDim2.new(0, 5, 0.5, 0)
                    Label.Size = UDim2.new(1, -25, 0.649999976, 0)
                    Label.Font = Enum.Font.GothamMedium
                    Label.Text = config.Name
                    Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                    Label.TextSize = 14.000
                    Label.TextTransparency = 0.100
                    Label.TextXAlignment = Enum.TextXAlignment.Left

                    sys.Name = "sys"
                    sys.Parent = Toggle
                    sys.AnchorPoint = Vector2.new(1, 0.5)
                    sys.BackgroundColor3 = NeverZen.Theme.BackgroundColor
                    sys.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    sys.BorderSizePixel = 0
                    sys.Position = UDim2.new(1, -3, 0.5, 0)
                    sys.Size = UDim2.new(0, 25, 0, 15)

                    UICorner.CornerRadius = UDim.new(1, 0)
                    UICorner.Parent = sys

                    color.Name = "color"
                    color.Parent = sys
                    color.AnchorPoint = Vector2.new(0.5, 0.5)
                    color.BackgroundColor3 = NeverZen.Theme.Hightlight
                    color.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    color.BorderSizePixel = 0
                    color.Position = UDim2.new(0.75, 0, 0.5, 0)
                    color.Size = UDim2.new(1, 0, 1, 0)
                    color.SizeConstraint = Enum.SizeConstraint.RelativeYY

                    UICorner_2.CornerRadius = UDim.new(1, 0)
                    UICorner_2.Parent = color

                    UIStroke.Color = NeverZen.Theme.StrokeColor
                    UIStroke.Parent = sys

                    local setValue = function(value)
                        if config.Flag then
                            NeverZen.Flags[config.Flag] = value
                        end;
                        if value then
                            TweenService:Create(color,TweenInfo.new(0.2),{
                                Position = UDim2.new(0.75, 0, 0.5, 0),
                                BackgroundColor3 = NeverZen.Theme.Hightlight
                            }):Play()

                            TweenService:Create(Label,TweenInfo.new(0.4),{
                                TextTransparency = 0.1
                            }):Play()
                        else

                            TweenService:Create(Label,TweenInfo.new(0.4),{
                                TextTransparency = 0.4
                            }):Play()

                            TweenService:Create(color,TweenInfo.new(0.2),{
                                Position = UDim2.new(0.25, 0, 0.5, 0),
                                BackgroundColor3 = Color3.fromRGB(152, 152, 152)
                            }):Play()
                        end;
                    end;

                    setValue(config.Default);

                    NeverZen:NewInput(Toggle,function()
                        if not Content.Enabled or not Content.Parent then
                            return;
                        end;

                        config.Default = not config.Default
                        setValue(config.Default)

                        config.Callback(config.Default,config)
                    end);

                    local Obj = {
                        SetValue = function(self,newvalue)
                            config.Default = newvalue
                            setValue(config.Default)

                            config.Callback(config.Default,config)
                        end,

                        Visible = function(self,value)
                            Toggle.Visible = value;
                        end,
                    };

                    if config.Flag then
                        NeverZen.Items[config.Flag] = { Type = "Toggle", Set = function(v) Obj:SetValue(v) end };
                        NeverZen.Flags[config.Flag] = config.Default;
                    end;

                    return Obj
                end;

                function SectionSignal:AddLabel(name)
                    local Label = Instance.new("TextLabel")

                    table.insert(itemForSearch,{
                        Frame = Label,
                        Name = name
                    })

                    Label.Name = NeverZen:RandomString()
                    Label.Parent = Section
                    Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Label.BackgroundTransparency = 1.000
                    Label.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Label.BorderSizePixel = 0
                    Label.Size = UDim2.new(1, -10, 0, 20)
                    Label.ZIndex = 5
                    Label.Font = Enum.Font.GothamBold
                    Label.Text = name
                    Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                    Label.TextSize = 13.000
                    Label.TextTransparency = 0.200
                    Label.TextXAlignment = Enum.TextXAlignment.Left

                    return {
                        SetValue = function(self,newvalue)
                            Label.Text = newvalue
                        end,

                        Visible = function(self,value)
                            Label.Visible = value;
                        end,
                    }
                end;

                function SectionSignal:AddButton(config)
                    config = config or {};
                    config.Name = config.Name or "Button";
                    config.Callback = config.Callback or function() end;

                    local Button = Instance.new("Frame")
                    local Label = Instance.new("TextLabel")
                    local UICorner = Instance.new("UICorner")
                    local UIStroke = Instance.new("UIStroke")

                    table.insert(itemForSearch,{
                        Frame = Button,
                        Name = config.Name
                    })

                    Button.Name = NeverZen:RandomString()
                    Button.Parent = Section
                    Button.BackgroundColor3 = NeverZen.Theme.BackgroundColor
                    Button.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Button.BorderSizePixel = 0
                    Button.Size = UDim2.new(1, -10, 0, 25)

                    Label.Name = "Label"
                    Label.Parent = Button
                    Label.AnchorPoint = Vector2.new(0.5, 0.5)
                    Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Label.BackgroundTransparency = 1.000
                    Label.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Label.BorderSizePixel = 0
                    Label.Position = UDim2.new(0.5, 0, 0.5, 0)
                    Label.Size = UDim2.new(1, -25, 0.649999976, 0)
                    Label.Font = Enum.Font.GothamMedium
                    Label.Text = config.Name
                    Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                    Label.TextSize = 14.000
                    Label.TextTransparency = 0.100

                    UICorner.CornerRadius = UDim.new(0, 4)
                    UICorner.Parent = Button

                    UIStroke.Color = NeverZen.Theme.StrokeColor
                    UIStroke.Parent = Button

                    local button = NeverZen:NewInput(Button,function()
                        if not Content.Enabled or not Content.Parent then
                            return;
                        end;

                        config.Callback(config);
                    end)

                    button.MouseEnter:Connect(function()
                        TweenService:Create(Button,TweenInfo.new(0.1),{
                            BackgroundColor3 = NeverZen.Theme.Hightlight
                        }):Play()
                    end)

                    button.MouseLeave:Connect(function()
                        TweenService:Create(Button,TweenInfo.new(0.1),{
                            BackgroundColor3 = NeverZen.Theme.BackgroundColor
                        }):Play()
                    end)

                    return {
                        SetText = function(self,newvalue)
                            Label.Text = newvalue
                        end,
                        Fire = config.Callback,
                        Visible = function(self,value)
                            Button.Visible = value;
                        end,
                    };
                end;

                function SectionSignal:AddSlider(config)
                    config = config or {};
                    config.Name = config.Name or "Slider"
                    config.Min = config.Min or 0;
                    config.Max = config.Max or 100;
                    config.Default = config.Default or config.Min;
                    config.Increment = config.Increment or 1;
                    config.Type = config.Type or "";
                    config.Callback = config.Callback or function() end;

                    if config.Increment <= 0 then
                        config.Increment = 1
                    end;

                    if config.Flag and NeverZen.Flags[config.Flag] ~= nil then
                        config.Default = NeverZen.Flags[config.Flag]
                    end;

                    local Slider = Instance.new("Frame")
                    local value = Instance.new("Frame")
                    local UICorner = Instance.new("UICorner")
                    local LabelValue = Instance.new("TextBox")
                    local UIStroke = Instance.new("UIStroke")
                    local Label = Instance.new("TextLabel")
                    local con = Instance.new("Frame")
                    local UICorner_2 = Instance.new("UICorner")
                    local UIStroke_2 = Instance.new("UIStroke")
                    local block = Instance.new("Frame")
                    local UICorner_3 = Instance.new("UICorner")
                    local move = Instance.new("Frame")
                    local UICorner_4 = Instance.new("UICorner")

                    table.insert(itemForSearch,{
                        Frame = Slider,
                        Name = config.Name
                    })

                    Slider.Name = NeverZen:RandomString()
                    Slider.Parent = Section
                    Slider.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Slider.BackgroundTransparency = 1.000
                    Slider.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Slider.BorderSizePixel = 0
                    Slider.Size = UDim2.new(1, -5, 0, 22)

                    value.Name = "value"
                    value.Parent = Slider
                    value.AnchorPoint = Vector2.new(1, 0.5)
                    value.BackgroundColor3 = NeverZen.Theme.BackgroundColor
                    value.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    value.BorderSizePixel = 0
                    value.Position = UDim2.new(1, -3, 0.5, 0)
                    value.Size = UDim2.new(0, 35, 0, 15)

                    UICorner.CornerRadius = UDim.new(0, 4)
                    UICorner.Parent = value

                    local function FormatValue(val)
                        local decimals = math.max(0, -math.floor(math.log10(config.Increment)))

                        if decimals ~= decimals or decimals == math.huge then
                            decimals = 0
                        end;

                        return string.format("%." .. decimals .. "f", val)
                    end;

                    LabelValue.Name = "LabelValue"
                    LabelValue.Parent = value
                    LabelValue.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    LabelValue.BackgroundTransparency = 1.000
                    LabelValue.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    LabelValue.BorderSizePixel = 0
                    LabelValue.Size = UDim2.new(1, 0, 1, 0)
                    LabelValue.Font = Enum.Font.GothamMedium
                    LabelValue.Text = FormatValue(config.Default)..tostring(config.Type)
                    LabelValue.TextColor3 = Color3.fromRGB(255, 255, 255)
                    LabelValue.TextSize = 10.000
                    LabelValue.TextTransparency = 0.250
                    LabelValue.ClearTextOnFocus = false

                    UIStroke.Color = NeverZen.Theme.StrokeColor
                    UIStroke.Parent = value

                    Label.Name = "Label"
                    Label.Parent = Slider
                    Label.AnchorPoint = Vector2.new(0, 0.5)
                    Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Label.BackgroundTransparency = 1.000
                    Label.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Label.BorderSizePixel = 0
                    Label.Position = UDim2.new(0, 5, 0.5, 0)
                    Label.Size = UDim2.new(1, -40, 0.649999976, 0)
                    Label.Font = Enum.Font.GothamMedium
                    Label.Text = config.Name
                    Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                    Label.TextSize = 14.000
                    Label.TextTransparency = 0.250
                    Label.TextXAlignment = Enum.TextXAlignment.Left

                    con.Name = "con"
                    con.Parent = Slider
                    con.AnchorPoint = Vector2.new(1, 0.5)
                    con.BackgroundColor3 = NeverZen.Theme.BackgroundColor
                    con.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    con.BorderSizePixel = 0
                    con.Position = UDim2.new(1, -40, 0.5, 0)
                    con.Size = UDim2.new(1, -140, 1, -1)

                    UICorner_2.CornerRadius = UDim.new(1, 0)
                    UICorner_2.Parent = con

                    UIStroke_2.Color = NeverZen.Theme.StrokeColor
                    UIStroke_2.Parent = con

                    local hitArea = Instance.new("Frame")
                    hitArea.Name = "hitArea"
                    hitArea.Parent = con
                    hitArea.BackgroundTransparency = 1
                    hitArea.AnchorPoint = Vector2.new(0.5, 0.5)
                    hitArea.Position = UDim2.new(0.5, 0, 0.5, 0)
                    hitArea.Size = UDim2.new(1, 0, 0, UserInputService.TouchEnabled and 44 or 20)
                    hitArea.ZIndex = con.ZIndex + 5

                    block.Name = "block"
                    block.Parent = con
                    block.BackgroundColor3 = NeverZen.Theme.Hightlight
                    block.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    block.BorderSizePixel = 0
                    block.Size = UDim2.new(((config.Default - config.Min) / (config.Max - config.Min)), 0, 1, 0)
                    block.ZIndex = 15
                    block.Active = true

                    UICorner_3.CornerRadius = UDim.new(1, 0)
                    UICorner_3.Parent = block

                    move.Name = "move"
                    move.Parent = block
                    move.AnchorPoint = Vector2.new(0.5, 0.5)
                    move.BackgroundColor3 = NeverZen.Theme.Hightlight
                    move.BackgroundTransparency = 1
                    move.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    move.BorderSizePixel = 0
                    move.Position = UDim2.new(1, 0, 0.5, 0)
                    move.Size = UDim2.new(2, 0, 2, 0)
                    move.SizeConstraint = Enum.SizeConstraint.RelativeYY

                    UICorner_4.CornerRadius = UDim.new(1, 0)
                    UICorner_4.Parent = move

                    local IsHold = false;
                    local CurrentValue = config.Default;

                    local updateSIZE = function()
                        local test = FormatValue(config.Max)..tostring(config.Type);
                        local scale = TextService:GetTextSize(test,LabelValue.TextSize,LabelValue.Font,Vector2.new(math.huge,math.huge));
                        local scalelab = TextService:GetTextSize(Label.Text,Label.TextSize,Label.Font,Vector2.new(math.huge,math.huge));

                        local valueWidth = math.max(scale.X + 10, 35)
                        local labelWidth = scalelab.X + 10

                        value.Size = UDim2.new(0, valueWidth, 0, 15)
                        con.Position = UDim2.new(1, -(valueWidth + 8), 0.5, 0)
                        con.Size = UDim2.new(1, -(labelWidth + valueWidth + 15), 0.200000003, 0)
                    end

                    updateSIZE()

                    local function ApplyValue(Value)
                        Value = math.clamp(math.floor((Value - config.Min) / config.Increment + 0.5) * config.Increment + config.Min, config.Min, config.Max);

                        local normalized = (Value - config.Min) / (config.Max - config.Min);

                        TweenService:Create(block , TweenInfo.new(0.04),{
                            Size = UDim2.new(normalized, 0, 1, 0)
                        }):Play();

                        CurrentValue = Value;
                        LabelValue.Text = FormatValue(Value)..tostring(config.Type)
                        updateSIZE()

                        if config.Flag then
                            NeverZen.Flags[config.Flag] = Value
                        end;

                        config.Callback(Value,config)
                    end;

                    local function update(Input)
                        local SizeScale = math.clamp((((Input.Position.X) - con.AbsolutePosition.X) / con.AbsoluteSize.X), 0, 1);
                        local Main = ((config.Max - config.Min) * SizeScale) + config.Min;

                        ApplyValue(Main)
                    end;

                    LabelValue.Focused:Connect(function()
                        LabelValue.Text = tostring(CurrentValue)
                    end)

                    LabelValue.FocusLost:Connect(function()
                        local input = tonumber(LabelValue.Text)

                        if input then
                            ApplyValue(input)
                        else
                            LabelValue.Text = FormatValue(CurrentValue)..tostring(config.Type)
                        end;
                    end)

                    local function onInputBegan(Input)
                        if Input.UserInputType == Enum.UserInputType.MouseButton1 or Input.UserInputType == Enum.UserInputType.Touch then
                            IsHold = true
                            update(Input)
                        end
                    end

                    con.InputBegan:Connect(onInputBegan)
                    hitArea.InputBegan:Connect(onInputBegan)

                    NeverZen:Track(UserInputService.InputEnded:Connect(function(Input)
                        if Input.UserInputType == Enum.UserInputType.MouseButton1 or Input.UserInputType == Enum.UserInputType.Touch then
                            IsHold = false
                        end
                    end))

                    NeverZen:Track(UserInputService.InputChanged:Connect(function(Input)
                        if IsHold then
                            if (Input.UserInputType == Enum.UserInputType.MouseMovement or Input.UserInputType == Enum.UserInputType.Touch) then
                                update(Input)
                            end
                        end
                    end));

                    local Obj = {
                        SetValue = function(self,newvalue)
                            config.Default = newvalue;
                            CurrentValue = newvalue;
                            block.Size = UDim2.new(((newvalue - config.Min) / (config.Max - config.Min)), 0, 1, 0)
                            LabelValue.Text = FormatValue(newvalue)..tostring(config.Type)
                            updateSIZE()

                            if config.Flag then
                                NeverZen.Flags[config.Flag] = newvalue
                            end;
                        end,
                        Fire = config.Callback,
                        Visible = function(self,value)
                            Slider.Visible = value;
                        end,
                    };

                    if config.Flag then
                        NeverZen.Items[config.Flag] = { Type = "Slider", Set = function(v) Obj:SetValue(v) end };
                        NeverZen.Flags[config.Flag] = config.Default;
                    end;

                    return Obj
                end;

                function SectionSignal:AddKeybind(config)
                    config = config or {};
                    config.Name = config.Name or "Keybind";
                    config.Default = config.Default or nil;
                    config.Callback = config.Callback or function() end;
                    if config.Flag then
                        NeverZen.Flags[config.Flag] = config.Default
                    end;

                    local Keys = {
                        One = '1',
                        Two = '2',
                        Three = '3',
                        Four = '4',
                        Five = '5',
                        Six = '6',
                        Seven = '7',
                        Eight = '8',
                        Nine = '9',
                        Zero = '0',
                        ['Minus'] = "-",
                        ['Plus'] = "+",
                        BackSlash = "\\",
                        Slash = "/",
                        Period = '.',
                        Semicolon = ';',
                        Colon = ":",
                        LeftControl = "LCtrl",
                        RightControl = "RCtrl",
                        LeftShift = "LShift",
                        RightShift = "RShift",
                    };

                    local GetItem = function(item)
                        if item then
                            if typeof(item) == 'EnumItem' then
                                return Keys[item.Name] or item.Name;
                            else
                                return Keys[tostring(item)] or string.upper(tostring(item))
                            end;
                        else
                            return 'NONE';
                        end;
                    end;

                    local Keybind = Instance.new("Frame")
                    local sys = Instance.new("Frame")
                    local UICorner = Instance.new("UICorner")
                    local value = Instance.new("TextLabel")
                    local UIStroke = Instance.new("UIStroke")
                    local Label = Instance.new("TextLabel")

                    table.insert(itemForSearch,{
                        Frame = Keybind,
                        Name = config.Name
                    })

                    Keybind.Name = NeverZen:RandomString()
                    Keybind.Parent = Section
                    Keybind.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Keybind.BackgroundTransparency = 1.000
                    Keybind.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Keybind.BorderSizePixel = 0
                    Keybind.Size = UDim2.new(1, -5, 0, 25)

                    sys.Name = "sys"
                    sys.Parent = Keybind
                    sys.AnchorPoint = Vector2.new(1, 0.5)
                    sys.BackgroundColor3 = NeverZen.Theme.BackgroundColor
                    sys.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    sys.BorderSizePixel = 0
                    sys.Position = UDim2.new(1, -3, 0.5, 0)
                    sys.Size = UDim2.new(0, 25, 0, 15)

                    UICorner.CornerRadius = UDim.new(0, 4)
                    UICorner.Parent = sys

                    value.Name = "value"
                    value.Parent = sys
                    value.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    value.BackgroundTransparency = 1.000
                    value.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    value.BorderSizePixel = 0
                    value.Size = UDim2.new(1, 0, 1, 0)
                    value.Font = Enum.Font.GothamMedium
                    value.Text = GetItem(config.Default)
                    value.TextColor3 = NeverZen.Theme.Hightlight;
                    value.TextSize = 12.000
                    value.TextTransparency = 0.250

                    UIStroke.Color = NeverZen.Theme.StrokeColor
                    UIStroke.Parent = sys

                    Label.Name = "Label"
                    Label.Parent = Keybind
                    Label.AnchorPoint = Vector2.new(0, 0.5)
                    Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Label.BackgroundTransparency = 1.000
                    Label.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Label.BorderSizePixel = 0
                    Label.Position = UDim2.new(0, 5, 0.5, 0)
                    Label.Size = UDim2.new(1, -25, 0.649999976, 0)
                    Label.Font = Enum.Font.GothamMedium
                    Label.Text = config.Name
                    Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                    Label.TextSize = 14.000
                    Label.TextTransparency = 0.250
                    Label.TextXAlignment = Enum.TextXAlignment.Left

                    local UpdateScale = function()
                        local BindLabelScale = TextService:GetTextSize(value.Text,value.TextSize,value.Font,Vector2.new(math.huge,math.huge));

                        TweenService:Create(sys,TweenInfo.new(0.1),{
                            Size = UDim2.new(0, BindLabelScale.X + 10, 0, 15)
                        }):Play();
                    end;

                    UpdateScale();

                    local Button = NeverZen:NewInput(Keybind);
                    local IsBinding = false;

                    Button.MouseButton1Click:Connect(function()
                        if not Content.Enabled or not Content.Parent then
                            return;
                        end;

                        if IsBinding then return; end;

                        IsBinding = true;

                        value.Text = "...";

                        UpdateScale();

                        local Selected = nil;
                        while not Selected do
                            local Key = UserInputService.InputBegan:Wait();

                            if Key.KeyCode ~= Enum.KeyCode.Unknown then
                                Selected = Key.KeyCode;
                            end;
                        end;

                        config.Default = Selected;

                        value.Text = GetItem(Selected);

                        UpdateScale();

                        IsBinding = false;

                        if config.Flag then
                            NeverZen.Flags[config.Flag] = Selected
                        end;
                        config.Callback(Selected,config);
                    end)

                    local Obj = {
                        SetValue = function(self,newvalue)
                            config.Default = newvalue;
                            value.Text = GetItem(newvalue);

                            UpdateScale();

                            if config.Flag then
                                NeverZen.Flags[config.Flag] = newvalue
                            end;

                            config.Callback(newvalue,config);
                        end,
                        Fire = config.Callback,
                        Visible = function(self,value)
                            Keybind.Visible = value;
                        end,
                    };

                    if config.Flag then
                        NeverZen.Items[config.Flag] = { Type = "Keybind", Set = function(v) Obj:SetValue(v) end };
                        NeverZen.Flags[config.Flag] = config.Default;
                    end;

                    return Obj
                end;

                function SectionSignal:AddInput(config)
                    config = config or {};
                    config.Name = config.Name or "Input";
                    config.Default = config.Default or "";
                    config.Placeholder = config.Placeholder or "Type here...";
                    config.ClearTextOnFocus = config.ClearTextOnFocus or false;
                    config.Callback = config.Callback or function() end;
                    config.FireOnEnter = config.FireOnEnter or false;
                    config.FireOnLostFocus = config.FireOnLostFocus or false;
                    config.Numeric = config.Numeric or false;
                    config.MaxLength = config.MaxLength or 100;
                    if config.Flag then
                        NeverZen.Flags[config.Flag] = config.Default
                    end;

                    local Input = Instance.new("Frame");
                    local Label = Instance.new("TextLabel");
                    local inputFrame = Instance.new("Frame");
                    local UICorner = Instance.new("UICorner");
                    local UIStroke = Instance.new("UIStroke");
                    local textBox = Instance.new("TextBox");
                    local UICorner_2 = Instance.new("UICorner");

                    table.insert(itemForSearch, {
                        Frame = Input,
                        Name = config.Name
                    });

                    Input.Name = NeverZen:RandomString();
                    Input.Parent = Section;
                    Input.BackgroundColor3 = Color3.fromRGB(255, 255, 255);
                    Input.BackgroundTransparency = 1.000;
                    Input.BorderColor3 = Color3.fromRGB(0, 0, 0);
                    Input.BorderSizePixel = 0;
                    Input.Size = UDim2.new(1, -5, 0, 25);

                    Label.Name = NeverZen:RandomString();
                    Label.Parent = Input;
                    Label.AnchorPoint = Vector2.new(0, 0.5);
                    Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255);
                    Label.BackgroundTransparency = 1.000;
                    Label.BorderColor3 = Color3.fromRGB(0, 0, 0);
                    Label.BorderSizePixel = 0;
                    Label.Position = UDim2.new(0, 5, 0.5, 0);
                    Label.Size = UDim2.new(0, 80, 0.649999976, 0);
                    Label.Font = Enum.Font.GothamMedium;
                    Label.Text = config.Name;
                    Label.TextColor3 = Color3.fromRGB(255, 255, 255);
                    Label.TextSize = 14.000;
                    Label.TextTransparency = 0.250;
                    Label.TextXAlignment = Enum.TextXAlignment.Left;

                    inputFrame.Name = NeverZen:RandomString();
                    inputFrame.Parent = Input;
                    inputFrame.AnchorPoint = Vector2.new(1, 0.5);
                    inputFrame.BackgroundColor3 = NeverZen.Theme.BackgroundColor;
                    inputFrame.BorderColor3 = Color3.fromRGB(0, 0, 0);
                    inputFrame.BorderSizePixel = 0;
                    inputFrame.Position = UDim2.new(1, -3, 0.5, 0);
                    inputFrame.Size = UDim2.new(1, -85, 0, 15);

                    UICorner.CornerRadius = UDim.new(0, 4);
                    UICorner.Parent = inputFrame;

                    UIStroke.Color = NeverZen.Theme.StrokeColor;
                    UIStroke.Parent = inputFrame;

                    textBox.Name = NeverZen:RandomString();
                    textBox.Parent = inputFrame;
                    textBox.BackgroundColor3 = Color3.fromRGB(255, 255, 255);
                    textBox.BackgroundTransparency = 1.000;
                    textBox.BorderColor3 = Color3.fromRGB(0, 0, 0);
                    textBox.BorderSizePixel = 0;
                    textBox.Position = UDim2.new(0, 2, 0, 0);
                    textBox.Size = UDim2.new(1, -4, 1, 0);
                    textBox.Font = Enum.Font.GothamMedium;
                    textBox.Text = config.Default;
                    textBox.TextColor3 = Color3.fromRGB(255, 255, 255);
                    textBox.TextSize = 12.000;
                    textBox.TextTransparency = 0.250;
                    textBox.TextXAlignment = Enum.TextXAlignment.Left;
                    textBox.PlaceholderText = config.Placeholder;
                    textBox.PlaceholderColor3 = Color3.fromRGB(150, 150, 150);
                    textBox.ClearTextOnFocus = config.ClearTextOnFocus;
                    textBox.MaxVisibleGraphemes = config.MaxLength;

                    -- Input validation
                    if config.Numeric then
                        textBox.Text = tostring(config.Default);
                        textBox:GetPropertyChangedSignal("Text"):Connect(function()
                            local text = textBox.Text
                            local filteredText = ""
                            
                            -- Allow numbers, decimal point, and negative sign
                            for i = 1, #text do
                                local char = text:sub(i, i)
                                if char:match("[0-9]") or char == "." or (char == "-" and i == 1) then
                                    filteredText = filteredText .. char
                                end
                            end
                            
                            -- Only update if different
                            if filteredText ~= text then
                                textBox.Text = filteredText
                            end
                        end)
                    end

                    UICorner_2.CornerRadius = UDim.new(0, 3);
                    UICorner_2.Parent = textBox;

                    local function fireCallback()
                        if config.Numeric then
                            local numValue = tonumber(textBox.Text) or 0

                            if config.Flag then
                                NeverZen.Flags[config.Flag] = numValue
                            end;

                            config.Callback(numValue, config)
                        else
                            if config.Flag then
                                NeverZen.Flags[config.Flag] = textBox.Text
                            end;

                            config.Callback(textBox.Text, config)
                        end
                    end

                    -- Focus events
                    local isFocused = false
                    
                    textBox.Focused:Connect(function()
                        isFocused = true
                        
                        TweenService:Create(inputFrame, TweenInfo.new(0.2), {
                            BackgroundColor3 = NeverZen.Theme.BackgroundColor2
                        }):Play()
                        
                        TweenService:Create(UIStroke, TweenInfo.new(0.2), {
                            Color = NeverZen.Theme.Hightlight
                        }):Play()
                        
                        TweenService:Create(textBox, TweenInfo.new(0.2), {
                            TextTransparency = 0.1
                        }):Play()
                    end)
                    
                    textBox.FocusLost:Connect(function(enterPressed)
                        isFocused = false
                        
                        TweenService:Create(inputFrame, TweenInfo.new(0.2), {
                            BackgroundColor3 = NeverZen.Theme.BackgroundColor
                        }):Play()
                        
                        TweenService:Create(UIStroke, TweenInfo.new(0.2), {
                            Color = NeverZen.Theme.StrokeColor
                        }):Play()
                        
                        TweenService:Create(textBox, TweenInfo.new(0.2), {
                            TextTransparency = 0.250
                        }):Play()
                        
                        -- Fire callback based on settings
                        if config.FireOnLostFocus or (enterPressed and config.FireOnEnter) then
                            fireCallback()
                        end
                    end)

                    -- Real-time text change callback
                    if not config.Numeric then  -- For numeric we already have validation handler
                        textBox:GetPropertyChangedSignal("Text"):Connect(function()
                            if not config.FireOnLostFocus and not config.FireOnEnter then
                                fireCallback()
                            end
                        end)
                    else
                        -- For numeric input, we need to also fire callback on text change if real-time is enabled
                        if not config.FireOnLostFocus and not config.FireOnEnter then
                            textBox:GetPropertyChangedSignal("Text"):Connect(function()
                                fireCallback()
                            end)
                        end
                    end

                    -- Enter key support
                    textBox.FocusLost:Connect(function(enterPressed)
                        if enterPressed and config.FireOnEnter then
                            fireCallback()
                        end
                    end)

                    local Obj = {
                        SetValue = function(self, value)
                            textBox.Text = tostring(value)
                            if not config.FireOnLostFocus and not config.FireOnEnter then
                                fireCallback()
                            end
                        end,
                        
                        GetValue = function(self)
                            if config.Numeric then
                                return tonumber(textBox.Text) or 0
                            else
                                return textBox.Text
                            end
                        end,
                        
                        SetPlaceholder = function(self, placeholder)
                            config.Placeholder = placeholder
                            textBox.PlaceholderText = placeholder
                        end,
                        
                        Clear = function(self)
                            textBox.Text = ""
                        end,
                        
                        Focus = function(self)
                            textBox:CaptureFocus()
                        end,
                        
                        SetLabel = function(self, newLabel)
                            config.Name = newLabel
                            Label.Text = newLabel
                        end,
                        
                        SetMaxLength = function(self, maxLength)
                            config.MaxLength = maxLength
                            textBox.MaxVisibleGraphemes = maxLength
                        end,
                        
                        SetNumeric = function(self, isNumeric)
                            config.Numeric = isNumeric
                            if isNumeric then
                                local currentText = textBox.Text
                                local filteredText = ""
                                for i = 1, #currentText do
                                    local char = currentText:sub(i, i)
                                    if char:match("[0-9]") or char == "." or (char == "-" and i == 1) then
                                        filteredText = filteredText .. char
                                    end
                                end
                                textBox.Text = filteredText
                            end
                        end,
                        
                        Disable = function(self)
                            textBox.TextEditable = false
                            textBox.ClearTextOnFocus = false
                            TweenService:Create(textBox, TweenInfo.new(0.2), {
                                TextTransparency = 0.5
                            }):Play()
                            TweenService:Create(Label, TweenInfo.new(0.2), {
                                TextTransparency = 0.5
                            }):Play()
                        end,
                        
                        Enable = function(self)
                            textBox.TextEditable = true
                            textBox.ClearTextOnFocus = config.ClearTextOnFocus
                            TweenService:Create(textBox, TweenInfo.new(0.2), {
                                TextTransparency = 0.250
                            }):Play()
                            TweenService:Create(Label, TweenInfo.new(0.2), {
                                TextTransparency = 0.250
                            }):Play()
                        end,
                        
                        Visible = function(self, value)
                            Input.Visible = value
                        end,
                        
                        Fire = config.Callback,
                        
                        FireCallback = fireCallback
                    };

                    if config.Flag then
                        NeverZen.Items[config.Flag] = { Type = "Input", Set = function(v) Obj:SetValue(v) end };
                        NeverZen.Flags[config.Flag] = config.Default;
                    end;

                    return Obj
                end;

                function SectionSignal:AddDropdown(config)
                    config = config or {};
                    config.Name = config.Name or "Dropdown";
                    config.Values = config.Values or {};
                    config.Default = config.Default or {};
                    config.Multi = config.Multi or false;
                    config.Callback = config.Callback or function() end;
                    if config.Flag then
                        NeverZen.Flags[config.Flag] = config.Default
                    end;

                    local parse = function(value)
                        if not value then return 'NONE' end;

                        if typeof(value) == 'table' then
                            if #value > 0 then
                                local x = {};

                                for i,v in next , value do
                                    table.insert(x , tostring(v))
                                end;

                                return table.concat(x,' , ')
                            else
                                local x = {};

                                for i,v in next , value do
                                    if v == true then

                                        table.insert(x , tostring(i))
                                    end			
                                end;

                                return table.concat(x,' , ')
                            end;
                        else
                            return tostring(value);
                        end;
                    end;

                    local Dropown = Instance.new("Frame")
                    local sys = Instance.new("Frame")
                    local UICorner = Instance.new("UICorner")
                    local value = Instance.new("TextLabel")
                    local UIStroke = Instance.new("UIStroke")
                    local Label = Instance.new("TextLabel")

                    table.insert(itemForSearch,{
                        Frame = Dropown,
                        Name = config.Name
                    })

                    Dropown.Name = NeverZen:RandomString()
                    Dropown.Parent = Section
                    Dropown.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Dropown.BackgroundTransparency = 1.000
                    Dropown.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Dropown.BorderSizePixel = 0
                    Dropown.Size = UDim2.new(1, -5, 0, 25)

                    sys.Name = NeverZen:RandomString()
                    sys.Parent = Dropown
                    sys.AnchorPoint = Vector2.new(1, 0.5)
                    sys.BackgroundColor3 = NeverZen.Theme.BackgroundColor
                    sys.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    sys.BorderSizePixel = 0
                    sys.Position = UDim2.new(1, -3, 0.5, 0)
                    sys.Size = UDim2.new(0, 55, 0, 15)

                    UICorner.CornerRadius = UDim.new(0, 4)
                    UICorner.Parent = sys

                    value.Name = NeverZen:RandomString()
                    value.Parent = sys
                    value.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    value.BackgroundTransparency = 1.000
                    value.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    value.BorderSizePixel = 0
                    value.Size = UDim2.new(1, 0, 1, 0)
                    value.Font = Enum.Font.GothamMedium
                    value.Text = parse(config.Default)
                    value.TextColor3 = Color3.fromRGB(255, 255, 255)
                    value.TextSize = 12.000
                    value.TextTransparency = 0.250

                    UIStroke.Color = NeverZen.Theme.StrokeColor
                    UIStroke.Parent = sys

                    Label.Name = NeverZen:RandomString()
                    Label.Parent = Dropown
                    Label.AnchorPoint = Vector2.new(0, 0.5)
                    Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Label.BackgroundTransparency = 1.000
                    Label.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Label.BorderSizePixel = 0
                    Label.Position = UDim2.new(0, 5, 0.5, 0)
                    Label.Size = UDim2.new(1, -25, 0.649999976, 0)
                    Label.Font = Enum.Font.GothamMedium
                    Label.Text = config.Name
                    Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                    Label.TextSize = 14.000
                    Label.TextTransparency = 0.250
                    Label.TextXAlignment = Enum.TextXAlignment.Left

                    local DropdownItems = Instance.new("Frame")
                    local UICorner = Instance.new("UICorner")
                    local UIStroke = Instance.new("UIStroke")
                    local Scroll = Instance.new("ScrollingFrame")
                    local UIListLayout = Instance.new("UIListLayout")
                    local DropShadow = Instance.new("ImageLabel")

                    DropdownItems.Name = NeverZen:RandomString()
                    DropdownItems.Parent = Content
                    DropdownItems.BackgroundColor3 = NeverZen.Theme.WindowBackgroundColor
                    DropdownItems.BackgroundTransparency = 0.050
                    DropdownItems.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    DropdownItems.BorderSizePixel = 0
                    DropdownItems.ClipsDescendants = true
                    DropdownItems.Position = UDim2.new(0.518932879, 0, 0.54108721, 0)
                    DropdownItems.Size = UDim2.new(0, 165, 0, 0)
                    DropdownItems.ZIndex = 100
                    DropdownItems.Visible = false

                    table.insert(NeverZen.WindowSignal.FrameMemory.WindowBackgroundColor , DropdownItems)

                    UICorner.CornerRadius = UDim.new(0, 4)
                    UICorner.Parent = DropdownItems

                    UIStroke.Color = NeverZen.Theme.BackgroundColor
                    UIStroke.Parent = DropdownItems

                    Scroll.Name = NeverZen:RandomString()
                    Scroll.Parent = DropdownItems
                    Scroll.Active = true
                    Scroll.AnchorPoint = Vector2.new(0.5, 0.5)
                    Scroll.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Scroll.BackgroundTransparency = 1.000
                    Scroll.BorderColor3 = Color3.fromRGB(0, 0, 0)
                    Scroll.BorderSizePixel = 0
                    Scroll.ClipsDescendants = false
                    Scroll.Position = UDim2.new(0.5, 0, 0.5, 0)
                    Scroll.Size = UDim2.new(1, -5, 1, -5)
                    Scroll.ZIndex = 101
                    Scroll.ScrollBarThickness = 0

                    UIListLayout.Parent = Scroll
                    UIListLayout.HorizontalAlignment = Enum.HorizontalAlignment.Center
                    UIListLayout.SortOrder = Enum.SortOrder.LayoutOrder
                    UIListLayout.Padding = UDim.new(0, 5)

                    UIListLayout:GetPropertyChangedSignal('AbsoluteContentSize'):Connect(function(...) 
                        Scroll.CanvasSize = UDim2.fromOffset(0,UIListLayout.AbsoluteContentSize.Y + 2)
                    end)

                    DropShadow.Name = NeverZen:RandomString()
                    DropShadow.Parent = DropdownItems
                    DropShadow.AnchorPoint = Vector2.new(0.5, 0.5)
                    DropShadow.BackgroundTransparency = 1.000
                    DropShadow.BorderSizePixel = 0
                    DropShadow.Position = UDim2.new(0.5, 0, 0.5, 0)
                    DropShadow.Rotation = 0.000
                    DropShadow.Size = UDim2.new(1, 47, 1, 47)
                    DropShadow.ZIndex = 99
                    DropShadow.Image = "rbxassetid://6015897843"
                    DropShadow.ImageColor3 = Color3.fromRGB(0, 0, 0)
                    DropShadow.ImageTransparency = 0.500
                    DropShadow.ScaleType = Enum.ScaleType.Slice
                    DropShadow.SliceCenter = Rect.new(49, 49, 450, 450)

                    DropdownItems:GetPropertyChangedSignal('Size'):Connect(function()
                        if DropdownItems.Size.Y.Offset < 5 then
                            DropdownItems.Visible = false
                        else
                            DropdownItems.Visible = true
                        end
                    end);

                    local Icons = {
                        Selected = "rbxassetid://10734923868",
                        Normal = "rbxassetid://10734895856"
                    }

                    local update = function()
                        local scale = TextService:GetTextSize(value.Text,value.TextSize,value.Font,Vector2.new(math.huge,math.huge));

                        TweenService:Create(sys , TweenInfo.new(0.1),{
                            Size = UDim2.new(0, scale.X + 10, 0, 15)
                        }):Play()
                    end;

                    update()

                    NeverZen:Track(UserInputService.InputBegan:Connect(function(input)
                        if input.UserInputType ~= Enum.UserInputType.MouseButton1 or input.UserInputType ~= Enum.UserInputType.Touch then
                            if not NeverZen:IsMouseOverFrame(DropdownItems) then
                                TweenService:Create(DropdownItems,TweenInfo.new(0.1),{
                                    Size = UDim2.new(0, 165, 0, 0)
                                }):Play()

                                DropdownItems:SetAttribute('OPENED',false)
                            end;
                        end;
                    end))

                    NeverZen:Track(RunService.Stepped:Connect(function()
                        if DropdownItems:GetAttribute('OPENED') then
                            TweenService:Create(DropdownItems,TweenInfo.new(0.1),{
                                Position = UDim2.fromOffset(sys.AbsolutePosition.X - (DropdownItems.AbsoluteSize.X / 2),sys.AbsolutePosition.Y),
                                Size = UDim2.new(0, 165, 0, math.clamp(UIListLayout.AbsoluteContentSize.Y + 5, 15 , 150))
                            }):Play()
                        else
                            DropdownItems.Position = UDim2.fromOffset(sys.AbsolutePosition.X - (DropdownItems.AbsoluteSize.X / 2),sys.AbsolutePosition.Y)
                        end;
                    end));

                    local CreateButton = function(name,val)
                        local Selected = Instance.new("Frame")
                        local Icon = Instance.new("ImageLabel")
                        local Label = Instance.new("TextLabel")
                        local UIStroke = Instance.new("UIStroke")
                        local UICorner = Instance.new("UICorner")

                        Selected.Name = NeverZen:RandomString()
                        Selected.Parent = Scroll
                        Selected.BackgroundColor3 = NeverZen.Theme.BackgroundColor2
                        Selected.BorderColor3 = Color3.fromRGB(0, 0, 0)
                        Selected.BorderSizePixel = 0
                        Selected.Size = UDim2.new(1, 0, 0, 25)
                        Selected.ZIndex = 102

                        Icon.Name = NeverZen:RandomString()
                        Icon.Parent = Selected
                        Icon.AnchorPoint = Vector2.new(0, 0.5)
                        Icon.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                        Icon.BackgroundTransparency = 1.000
                        Icon.BorderColor3 = Color3.fromRGB(0, 0, 0)
                        Icon.BorderSizePixel = 0
                        Icon.Position = UDim2.new(0, 2, 0.5, 0)
                        Icon.Size = UDim2.new(0.699999988, 0, 0.699999988, 0)
                        Icon.SizeConstraint = Enum.SizeConstraint.RelativeYY
                        Icon.ZIndex = 102
                        Icon.ImageTransparency = 0.500

                        Label.Name = NeverZen:RandomString()
                        Label.Parent = Selected
                        Label.AnchorPoint = Vector2.new(0, 0.5)
                        Label.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                        Label.BackgroundTransparency = 1.000
                        Label.BorderColor3 = Color3.fromRGB(0, 0, 0)
                        Label.BorderSizePixel = 0
                        Label.Position = UDim2.new(0, 25, 0.5, 0)
                        Label.Size = UDim2.new(1, -25, 0.649999976, 0)
                        Label.ZIndex = 102
                        Label.Font = Enum.Font.GothamMedium
                        Label.Text = tostring(name)
                        Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                        Label.TextSize = 12.000
                        Label.TextTransparency = 0.500
                        Label.TextXAlignment = Enum.TextXAlignment.Left

                        UIStroke.Transparency = 0.850
                        UIStroke.Color = NeverZen.Theme.StrokeColor2
                        UIStroke.Parent = Selected

                        UICorner.CornerRadius = UDim.new(0, 4)
                        UICorner.Parent = Selected

                        return Selected , Icon
                    end;

                    local refresh = function()
                        for i,v in next , Scroll:GetChildren() do
                            if v:IsA('Frame') then
                                v:Destroy()
                            end;
                        end;

                        local valueBl = (typeof(config.Default) == 'table' and table.clone(config.Default)) or config.Default;
                        local old_call;

                        if config.Multi then
                            if typeof(valueBl) == 'table' and #valueBl > 0 then
                                local fake = {};

                                for i,v in next , valueBl do
                                    fake[v] = true;
                                end;

                                table.clear(valueBl)

                                valueBl = {};

                                valueBl = fake;
                            end;
                        end;

                        config.Default = valueBl;

                        for i,v in next,config.Values do
                            local IsDefault = config.Default == v or (typeof(valueBl) == 'table' and (config.Default[v] or table.find(config.Default,v)));
                            local Selected , Icon = CreateButton(v,IsDefault);

                            local effect = function(val)
                                local x = TweenService:Create(Icon,TweenInfo.new(0.4),{
                                    Rotation = (val and 180) or -180
                                });

                                x:Play()

                                x.Completed:Connect(function()
                                    Icon.Rotation = 0
                                end)
                            end;

                            local call = function(v)
                                if v then
                                    if Icon.Image ~= Icons.Selected then
                                        effect(true)
                                    end

                                    Icon.Image = Icons.Selected
                                    Icon.ImageTransparency = 0.1
                                    Icon.ImageColor3 = NeverZen.Theme.Hightlight;
                                else
                                    if Icon.Image ~= Icons.Normal then
                                        effect(false)
                                    end

                                    Icon.Image = Icons.Normal
                                    Icon.ImageTransparency = 0.5
                                    Icon.ImageColor3 = Color3.fromRGB(255, 255, 255);
                                end;
                            end;

                            if IsDefault then
                                old_call = call;
                                call(true)
                            else
                                call(false)
                            end;

                            NeverZen:NewInput(Selected,function()
                                if not Content.Enabled or not Content.Parent then
                                    return;
                                end;

                                if config.Multi then
                                    config.Default[v] = not (config.Default[v] or table.find(config.Default,v));

                                    call(config.Default[v])

                                    if #config.Default > 0 then
                                        for i,v in ipairs(config.Default) do
                                            table.remove(config.Default,i)
                                        end
                                    end;

                                    value.Text = parse(config.Default)
                                    update()

                                    config.Callback(config.Default)
                                else
                                    config.Default = v;

                                    if old_call then
                                        old_call(false)
                                    end;

                                    call(true)
                                    old_call = call;

                                    value.Text = parse(config.Default)
                                    update()

                                    if config.Flag then
                                        NeverZen.Flags[config.Flag] = config.Default
                                    end;
                                    config.Callback(config.Default)
                                end;
                            end);
                        end;
                    end;

                    local upd = NeverZen:NewInput(Dropown);

                    DropdownItems:SetAttribute('OPENED',false)

                    upd.MouseButton1Click:Connect(function()
                        if not Content.Enabled or not Content.Parent then
                            return;
                        end;

                        DropdownItems:SetAttribute('OPENED',true)

                        TweenService:Create(DropdownItems,TweenInfo.new(0.1),{
                            Size = UDim2.new(0, 165, 0, math.clamp(UIListLayout.AbsoluteContentSize.Y , 15 , 150))
                        }):Play()

                        refresh()
                    end);

                    local Obj = {
                        SetValue = function(self,newvalue)
                            config.Default = newvalue;
                            value.Text = parse(newvalue)

                            if config.Flag then
                                NeverZen.Flags[config.Flag] = newvalue
                            end;

                            update();
                        end,
                        SetValues = function(self , new)
                            config.Values = new
                        end,
                        Fire = config.Callback,
                        Visible = function(self,value)
                            Dropown.Visible = value;
                        end,
                    };

                    if config.Flag then
                        NeverZen.Items[config.Flag] = { Type = "Dropdown", Set = function(v) Obj:SetValue(v) end };
                        NeverZen.Flags[config.Flag] = config.Default;
                    end;

                    return Obj
                end;

                function SectionSignal:AddColorPicker(config)
                    config = config or {};
                    config.Name = config.Name or "Color";
                    config.Default = config.Default or Color3.fromRGB(255, 255, 255);
                    config.Callback = config.Callback or function() end;
                    if config.Flag then
                        NeverZen.Flags[config.Flag] = config.Default
                    end;

                    local currentColor = config.Default;

                    local Row = Instance.new("Frame")
                    local Label = Instance.new("TextLabel")
                    local Swatch = Instance.new("Frame")
                    local UICorner_sw = Instance.new("UICorner")
                    local UIStroke_sw = Instance.new("UIStroke")

                    table.insert(itemForSearch, { Frame = Row, Name = config.Name })

                    Row.Name = NeverZen:RandomString()
                    Row.Parent = Section
                    Row.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                    Row.BackgroundTransparency = 1
                    Row.BorderSizePixel = 0
                    Row.Size = UDim2.new(1, -5, 0, 25)

                    Label.Parent = Row
                    Label.AnchorPoint = Vector2.new(0, 0.5)
                    Label.BackgroundTransparency = 1
                    Label.BorderSizePixel = 0
                    Label.Position = UDim2.new(0, 5, 0.5, 0)
                    Label.Size = UDim2.new(1, -35, 0.65, 0)
                    Label.Font = Enum.Font.GothamMedium
                    Label.Text = config.Name
                    Label.TextColor3 = Color3.fromRGB(255, 255, 255)
                    Label.TextSize = 14
                    Label.TextTransparency = 0.25
                    Label.TextXAlignment = Enum.TextXAlignment.Left

                    Swatch.Name = "Swatch"
                    Swatch.Parent = Row
                    Swatch.AnchorPoint = Vector2.new(1, 0.5)
                    Swatch.BackgroundColor3 = currentColor
                    Swatch.BorderSizePixel = 0
                    Swatch.Position = UDim2.new(1, -3, 0.5, 0)
                    Swatch.Size = UDim2.new(0, 28, 0, 15)

                    UICorner_sw.CornerRadius = UDim.new(0, 4)
                    UICorner_sw.Parent = Swatch

                    UIStroke_sw.Color = NeverZen.Theme.StrokeColor
                    UIStroke_sw.Parent = Swatch

                    -- Picker popup
                    local Picker = Instance.new("Frame")
                    local UICorner_pk = Instance.new("UICorner")
                    local UIStroke_pk = Instance.new("UIStroke")

                    -- SV field (square gradient)
                    local SVField = Instance.new("Frame")
                    local SVWhite = Instance.new("UIGradient")
                    local SVBlack = Instance.new("Frame")
                    local SVBlackGrad = Instance.new("UIGradient")
                    local SVCursor = Instance.new("Frame")
                    local UICorner_svc = Instance.new("UICorner")

                    -- Hue bar
                    local HueBar = Instance.new("Frame")
                    local HueGrad = Instance.new("UIGradient")
                    local UICorner_hb = Instance.new("UICorner")
                    local HueCursor = Instance.new("Frame")
                    local UICorner_hc = Instance.new("UICorner")

                    -- RGB inputs row
                    local RGBRow = Instance.new("Frame")
                    local UIListLayout_rgb = Instance.new("UIListLayout")

                    -- Hex input
                    local HexFrame = Instance.new("Frame")
                    local UICorner_hex = Instance.new("UICorner")
                    local UIStroke_hex = Instance.new("UIStroke")
                    local HexBox = Instance.new("TextBox")

                    Picker.Name = NeverZen:RandomString()
                    Picker.Parent = Content
                    Picker.BackgroundColor3 = NeverZen.Theme.WindowBackgroundColor
                    Picker.BackgroundTransparency = 0.05
                    Picker.BorderSizePixel = 0
                    Picker.Size = UDim2.new(0, 165, 0, 175)
                    Picker.ZIndex = 200
                    Picker.Visible = false
                    Picker.ClipsDescendants = true

                    UICorner_pk.CornerRadius = UDim.new(0, 5)
                    UICorner_pk.Parent = Picker

                    UIStroke_pk.Color = NeverZen.Theme.BackgroundColor
                    UIStroke_pk.Parent = Picker

                    -- SV field
                    SVField.Name = "SVField"
                    SVField.Parent = Picker
                    SVField.BackgroundColor3 = Color3.fromHSV(0, 1, 1)
                    SVField.BorderSizePixel = 0
                    SVField.Position = UDim2.new(0, 8, 0, 8)
                    SVField.Size = UDim2.new(1, -16, 0, 100)
                    SVField.ZIndex = 201
                    SVField.ClipsDescendants = true

                    local UICorner_svf = Instance.new("UICorner")
                    UICorner_svf.CornerRadius = UDim.new(0, 3)
                    UICorner_svf.Parent = SVField

                    SVWhite.Color = ColorSequence.new{
                        ColorSequenceKeypoint.new(0, Color3.new(1,1,1)),
                        ColorSequenceKeypoint.new(1, Color3.new(1,1,1))
                    }
                    SVWhite.Transparency = NumberSequence.new{
                        NumberSequenceKeypoint.new(0, 0),
                        NumberSequenceKeypoint.new(1, 1)
                    }
                    SVWhite.Rotation = 0
                    SVWhite.Parent = SVField

                    SVBlack.BackgroundColor3 = Color3.new(0,0,0)
                    SVBlack.BorderSizePixel = 0
                    SVBlack.Size = UDim2.fromScale(1,1)
                    SVBlack.ZIndex = 202
                    SVBlack.Parent = SVField

                    local UICorner_svb = Instance.new("UICorner")
                    UICorner_svb.CornerRadius = UDim.new(0, 3)
                    UICorner_svb.Parent = SVBlack

                    SVBlackGrad.Transparency = NumberSequence.new{
                        NumberSequenceKeypoint.new(0, 1),
                        NumberSequenceKeypoint.new(1, 0)
                    }
                    SVBlackGrad.Rotation = 90
                    SVBlackGrad.Parent = SVBlack

                    SVCursor.BackgroundColor3 = Color3.new(1,1,1)
                    SVCursor.BorderSizePixel = 0
                    SVCursor.AnchorPoint = Vector2.new(0.5, 0.5)
                    SVCursor.Size = UDim2.fromOffset(8, 8)
                    SVCursor.ZIndex = 205
                    SVCursor.Parent = SVField
                    UICorner_svc.CornerRadius = UDim.new(1,0)
                    UICorner_svc.Parent = SVCursor

                    local UIStroke_svc = Instance.new("UIStroke")
                    UIStroke_svc.Color = Color3.new(0,0,0)
                    UIStroke_svc.Thickness = 1.5
                    UIStroke_svc.Parent = SVCursor

                    -- Hue bar
                    HueBar.Parent = Picker
                    HueBar.BackgroundColor3 = Color3.new(1,1,1)
                    HueBar.BorderSizePixel = 0
                    HueBar.Position = UDim2.new(0, 8, 0, 116)
                    HueBar.Size = UDim2.new(1, -16, 0, 10)
                    HueBar.ZIndex = 201
                    UICorner_hb.CornerRadius = UDim.new(1, 0)
                    UICorner_hb.Parent = HueBar

                    HueGrad.Color = ColorSequence.new{
                        ColorSequenceKeypoint.new(0,    Color3.fromHSV(0,1,1)),
                        ColorSequenceKeypoint.new(0.167,Color3.fromHSV(0.167,1,1)),
                        ColorSequenceKeypoint.new(0.333,Color3.fromHSV(0.333,1,1)),
                        ColorSequenceKeypoint.new(0.5,  Color3.fromHSV(0.5,1,1)),
                        ColorSequenceKeypoint.new(0.667,Color3.fromHSV(0.667,1,1)),
                        ColorSequenceKeypoint.new(0.833,Color3.fromHSV(0.833,1,1)),
                        ColorSequenceKeypoint.new(1,    Color3.fromHSV(1,1,1)),
                    }
                    HueGrad.Parent = HueBar

                    HueCursor.BackgroundColor3 = Color3.new(1,1,1)
                    HueCursor.BorderSizePixel = 0
                    HueCursor.AnchorPoint = Vector2.new(0.5, 0.5)
                    HueCursor.Size = UDim2.fromOffset(6, 14)
                    HueCursor.Position = UDim2.new(0, 0, 0.5, 0)
                    HueCursor.ZIndex = 205
                    HueCursor.Parent = HueBar
                    UICorner_hc.CornerRadius = UDim.new(0, 2)
                    UICorner_hc.Parent = HueCursor

                    local UIStroke_hc = Instance.new("UIStroke")
                    UIStroke_hc.Color = Color3.new(0,0,0)
                    UIStroke_hc.Thickness = 1
                    UIStroke_hc.Parent = HueCursor

                    -- Hex input
                    HexFrame.Parent = Picker
                    HexFrame.BackgroundColor3 = NeverZen.Theme.BackgroundColor
                    HexFrame.BorderSizePixel = 0
                    HexFrame.Position = UDim2.new(0, 8, 0, 134)
                    HexFrame.Size = UDim2.new(1, -16, 0, 16)
                    HexFrame.ZIndex = 201
                    UICorner_hex.CornerRadius = UDim.new(0, 4)
                    UICorner_hex.Parent = HexFrame
                    UIStroke_hex.Color = NeverZen.Theme.StrokeColor
                    UIStroke_hex.Parent = HexFrame

                    HexBox.Parent = HexFrame
                    HexBox.BackgroundTransparency = 1
                    HexBox.BorderSizePixel = 0
                    HexBox.Position = UDim2.new(0, 5, 0, 0)
                    HexBox.Size = UDim2.new(1, -10, 1, 0)
                    HexBox.Font = Enum.Font.GothamMedium
                    HexBox.Text = currentColor:ToHex():upper()
                    HexBox.TextColor3 = Color3.new(1,1,1)
                    HexBox.TextTransparency = 0.2
                    HexBox.TextSize = 11
                    HexBox.TextXAlignment = Enum.TextXAlignment.Left
                    HexBox.ZIndex = 202
                    HexBox.ClearTextOnFocus = false
                    HexBox.MaxVisibleGraphemes = 6

                    -- Preview + label row
                    local PreviewRow = Instance.new("Frame")
                    PreviewRow.Parent = Picker
                    PreviewRow.BackgroundTransparency = 1
                    PreviewRow.BorderSizePixel = 0
                    PreviewRow.Position = UDim2.new(0, 8, 0, 156)
                    PreviewRow.Size = UDim2.new(1, -16, 0, 13)
                    PreviewRow.ZIndex = 201

                    local PreviewSwatch = Instance.new("Frame")
                    PreviewSwatch.Parent = PreviewRow
                    PreviewSwatch.BackgroundColor3 = currentColor
                    PreviewSwatch.BorderSizePixel = 0
                    PreviewSwatch.AnchorPoint = Vector2.new(1, 0.5)
                    PreviewSwatch.Position = UDim2.new(1, 0, 0.5, 0)
                    PreviewSwatch.Size = UDim2.fromOffset(28, 13)
                    PreviewSwatch.ZIndex = 202
                    local UICorner_pv = Instance.new("UICorner")
                    UICorner_pv.CornerRadius = UDim.new(0, 3)
                    UICorner_pv.Parent = PreviewSwatch

                    local RGBLabel = Instance.new("TextLabel")
                    RGBLabel.Parent = PreviewRow
                    RGBLabel.BackgroundTransparency = 1
                    RGBLabel.BorderSizePixel = 0
                    RGBLabel.AnchorPoint = Vector2.new(0, 0.5)
                    RGBLabel.Position = UDim2.new(0, 0, 0.5, 0)
                    RGBLabel.Size = UDim2.new(1, -36, 1, 0)
                    RGBLabel.Font = Enum.Font.GothamMedium
                    RGBLabel.TextColor3 = Color3.new(1,1,1)
                    RGBLabel.TextTransparency = 0.4
                    RGBLabel.TextSize = 10
                    RGBLabel.TextXAlignment = Enum.TextXAlignment.Left
                    RGBLabel.ZIndex = 202

                    local function colorToRGBStr(c)
                        return math.round(c.R*255)..", "..math.round(c.G*255)..", "..math.round(c.B*255)
                    end

                    local hue, sat, val = Color3.toHSV(currentColor)

                    local function applyColor(h, s, v)
                        hue, sat, val = h, s, v
                        currentColor = Color3.fromHSV(h, s, v)
                        Swatch.BackgroundColor3 = currentColor
                        PreviewSwatch.BackgroundColor3 = currentColor
                        SVField.BackgroundColor3 = Color3.fromHSV(h, 1, 1)
                        HexBox.Text = currentColor:ToHex():upper()
                        RGBLabel.Text = colorToRGBStr(currentColor)
                        -- SV cursor
                        SVCursor.Position = UDim2.new(s, 0, 1-v, 0)
                        -- Hue cursor
                        HueCursor.Position = UDim2.new(h, 0, 0.5, 0)
                        config.Callback(currentColor, config)
                    end

                    applyColor(hue, sat, val)

                    -- SV drag
                    local svDrag = false
                    local hueDrag = false

                    NeverZen:Track(SVField.InputBegan:Connect(function(inp)
                        if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
                            svDrag = true
                            local rel = inp.Position - SVField.AbsolutePosition
                            local s2 = math.clamp(rel.X / SVField.AbsoluteSize.X, 0, 1)
                            local v2 = math.clamp(1 - (rel.Y / SVField.AbsoluteSize.Y), 0, 1)
                            applyColor(hue, s2, v2)
                        end
                    end))

                    NeverZen:Track(HueBar.InputBegan:Connect(function(inp)
                        if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
                            hueDrag = true
                            local rel = inp.Position - HueBar.AbsolutePosition
                            local h2 = math.clamp(rel.X / HueBar.AbsoluteSize.X, 0, 1)
                            applyColor(h2, sat, val)
                        end
                    end))

                    NeverZen:Track(UserInputService.InputEnded:Connect(function(inp)
                        if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
                            svDrag = false
                            hueDrag = false
                        end
                    end))

                    NeverZen:Track(UserInputService.InputChanged:Connect(function(inp)
                        if inp.UserInputType == Enum.UserInputType.MouseMovement or inp.UserInputType == Enum.UserInputType.Touch then
                            if svDrag then
                                local rel = inp.Position - SVField.AbsolutePosition
                                local s2 = math.clamp(rel.X / SVField.AbsoluteSize.X, 0, 1)
                                local v2 = math.clamp(1 - (rel.Y / SVField.AbsoluteSize.Y), 0, 1)
                                applyColor(hue, s2, v2)
                            elseif hueDrag then
                                local rel = inp.Position - HueBar.AbsolutePosition
                                local h2 = math.clamp(rel.X / HueBar.AbsoluteSize.X, 0, 1)
                                applyColor(h2, sat, val)
                            end
                        end
                    end))

                    HexBox.FocusLost:Connect(function()
                        local hex = HexBox.Text:gsub("#","")
                        if #hex == 6 then
                            local ok, c = pcall(function() return Color3.fromHex(hex) end)
                            if ok then
                                local h2, s2, v2 = Color3.toHSV(c)
                                applyColor(h2, s2, v2)
                            end
                        end
                        HexBox.Text = currentColor:ToHex():upper()
                    end)

                    -- Open/close picker
                    local pickerOpen = false

                    local function updatePickerPos()
                        Picker.Position = UDim2.fromOffset(
                            Swatch.AbsolutePosition.X + Swatch.AbsoluteSize.X - Picker.AbsoluteSize.X,
                            Swatch.AbsolutePosition.Y + Swatch.AbsoluteSize.Y + 4
                        )
                    end

                    NeverZen:NewInput(Swatch, function()
                        if not Content.Enabled or not Content.Parent then return end
                        pickerOpen = not pickerOpen
                        if pickerOpen then
                            updatePickerPos()
                            Picker.Visible = true
                        else
                            Picker.Visible = false
                        end
                    end)

                    UserInputService.InputBegan:Connect(function(inp)
                        if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
                            if pickerOpen and not NeverZen:IsMouseOverFrame(Picker) and not NeverZen:IsMouseOverFrame(Swatch) then
                                pickerOpen = false
                                Picker.Visible = false
                            end
                        end
                    end)

                    local Obj = {
                        SetValue = function(self, newColor)
                            local h2, s2, v2 = Color3.toHSV(newColor)
                            applyColor(h2, s2, v2)
                        end,
                        GetValue = function(self)
                            return currentColor
                        end,
                        Fire = config.Callback,
                        Visible = function(self, value)
                            Row.Visible = value
                        end,
                    };

                    if config.Flag then
                        NeverZen.Items[config.Flag] = { Type = "ColorPicker", Set = function(v) Obj:SetValue(v) end };
                        NeverZen.Flags[config.Flag] = config.Default;
                    end;

                    return Obj
                end;

                return SectionSignal;
            end;

            function TabSignal:Rename(new)
                TabName.Text = new;
            end;

            function TabSignal:Icon(new)
                TabIcon.Image = NeverZen:GetIcon(new);
            end;

            return TabSignal;
        end;

        local llk;
        local ToggleWin = function(v)
            for i,v2 in next , NeverZen.WindowSignal.ActiveDialogs do
                if v2.CurrentTween then
                    v2.CurrentTween:Cancel()
                    v2.CurrentTween = nil
                end;

                if v2.GroupTween then
                    v2.GroupTween:Cancel()
                    v2.GroupTween = nil
                end;

                v2.State = v;

                if v then
                    v2.Overlay.Visible = true;

                    local showOverlay = TweenService:Create(v2.Overlay,TweenInfo.new(0.5),{
                        BackgroundTransparency = 0.5
                    })

                    local showGroup = TweenService:Create(v2.DialogFrame,TweenInfo.new(0.5),{
                        GroupTransparency = 0
                    })

                    v2.CurrentTween = showOverlay
                    v2.GroupTween = showGroup
                    showOverlay:Play()
                    showGroup:Play()
                else
                    local hideOverlay = TweenService:Create(v2.Overlay,TweenInfo.new(0.5),{
                        BackgroundTransparency = 1
                    })

                    local hideGroup = TweenService:Create(v2.DialogFrame,TweenInfo.new(0.5),{
                        GroupTransparency = 1
                    })

                    v2.CurrentTween = hideOverlay
                    v2.GroupTween = hideGroup
                    hideOverlay:Play()
                    hideGroup:Play()

                    task.delay(0.5,function()
                        if v2.State == false and v2.CurrentTween == hideOverlay then
                            v2.Overlay.Visible = false;
                        end;
                    end)
                end;
            end;
            if llk then
                llk.Visible = (v and true) or false;	
            end;

            if not v then
                TweenService:Create(WindowFrame,TweenInfo.new(0.7,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Size = UDim2.fromOffset(210,44)
                }):Play()

                TweenService:Create(BthFrames,TweenInfo.new(0.5,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Position = UDim2.new(-1, 0, 0, 45)
                }):Play()

                TweenService:Create(InformationFrame,TweenInfo.new(0.8,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Position = UDim2.new(0, 0, 1, 55)
                }):Play()

                TweenService:Create(TabWin,TweenInfo.new(0.45,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Position = UDim2.new(1, 170, 0, 45)
                }):Play()

                TweenService:Create(SearchFrame,TweenInfo.new(0.3,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Size = UDim2.new(0, 0, 0, 22)
                }):Play()

                TweenService:Create(UIStroke_2,TweenInfo.new(0.3,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Transparency = 1
                }):Play()

            else
                TweenService:Create(UIStroke_2,TweenInfo.new(0.3,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Transparency = 0
                }):Play()

                TweenService:Create(SearchFrame,TweenInfo.new(1,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Size = UDim2.new(0, 140, 0, 22)
                }):Play()

                TweenService:Create(InformationFrame,TweenInfo.new(0.8,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Position = UDim2.new(0, 0, 1, 0)
                }):Play()

                TweenService:Create(BthFrames,TweenInfo.new(0.7,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Position = UDim2.new(0, 0, 0, 45)
                }):Play()

                TweenService:Create(TabWin,TweenInfo.new(0.8,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Position = UDim2.new(0, 170, 0, 45)
                }):Play()

                TweenService:Create(WindowFrame,TweenInfo.new(0.6,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                    Size = NeverZen.WindowSignal.Config.Scale
                }):Play()
            end;
        end;

        MinButton.MouseButton1Click:Connect(function()
            NeverZen.WindowSignal.Toggle = not NeverZen.WindowSignal.Toggle;

            ToggleWin(NeverZen.WindowSignal.Toggle)
        end)

        _G.NZ_RESET = function(msg)
            TweenService:Create(WindowFrame,TweenInfo.new(0.7,Enum.EasingStyle.Quint,Enum.EasingDirection.InOut),{
                Position = UDim2.fromOffset(115,155)
            }):Play()
        end;

        NeverZen:Track(UserInputService.InputBegan:Connect(function(input, ty)
            if not ty then
                if input.KeyCode == NeverZen.WindowSignal.Config.Keybind then
                    NeverZen.WindowSignal.Toggle = not NeverZen.WindowSignal.Toggle;
                    ToggleWin(NeverZen.WindowSignal.Toggle)
                end;
            end
        end))

        if config.Resizable then
            local Resize = Instance.new("TextButton")
            local IsHold = false;

            Resize.Name = NeverZen:RandomString();
            Resize.Parent = WindowFrame
            Resize.AnchorPoint = Vector2.new(0.5, 0.5)
            Resize.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
            Resize.BackgroundTransparency = 1.000
            Resize.BorderColor3 = Color3.fromRGB(0, 0, 0)
            Resize.BorderSizePixel = 0
            Resize.Position = UDim2.new(1, 0, 1, 0)
            Resize.Rotation = 0.010
            Resize.Size = UDim2.new(0.075000003, 0, 0.075000003, 0)
            Resize.SizeConstraint = Enum.SizeConstraint.RelativeYY
            Resize.ZIndex = 100
            Resize.Font = Enum.Font.SourceSans
            Resize.Text = ""
            Resize.TextColor3 = Color3.fromRGB(0, 0, 0)
            Resize.TextSize = 14.000
            Resize.Active = true
            llk = Resize;

            local label = Instance.new('ImageLabel',Resize)

            label.BackgroundTransparency = 1
            label.Size = UDim2.fromOffset(10,10)
            label.ZIndex = Resize.ZIndex + 1
            label.Image = NeverZen:GetIcon('minimize-2')
            label.Position = UDim2.fromScale(0.5,0.5)
            label.AnchorPoint = Vector2.new(0.5,0.5)

            Resize.InputBegan:Connect(function(std)
                if std.UserInputType == Enum.UserInputType.MouseButton1 or std.UserInputType == Enum.UserInputType.Touch then
                    IsHold = true
                    if UserInputService.TouchEnabled then
                        Resize.Size = UDim2.new(0.15000003, 85, 0.15000003, 85)
                    end
                end
            end)

            Resize.InputEnded:Connect(function(std)
                if std.UserInputType == Enum.UserInputType.MouseButton1 or std.UserInputType == Enum.UserInputType.Touch then
                    IsHold = false
                    Resize.Size = UDim2.new(0.075000003, 0, 0.075000003, 0)
                end
            end)

            NeverZen:Track(UserInputService.InputChanged:Connect(function(input)
                if IsHold and (input.UserInputType == Enum.UserInputType.MouseMovement or input.UserInputType == Enum.UserInputType.Touch) and NeverZen.WindowSignal.Toggle then
                    local pios = input.Position;
                    local x = (pios.X - WindowFrame.AbsolutePosition.X) 

                    local y = (pios.Y - WindowFrame.AbsolutePosition.Y) 

                    if x < 390 then x = 390 end
                    if y < 240 then y = 240 end

                    local Offset = UDim2.new(0,x,0,y)
                    local plus = UDim2.fromOffset(-(WindowFrame.AbsoluteSize.X - x) / 2, -(WindowFrame.AbsoluteSize.Y - y) / 2);

                    TweenService:Create(WindowFrame , TweenInfo.new(0.05),{
                        Size = Offset,
                    }):Play();

                    NeverZen.WindowSignal.Config.Scale = Offset
                end;
            end));
        end;

        local dragToggle = nil
        local dragSpeed = 0.2
        local dragStart = nil
        local startPos = nil

        local function updateInput(input)
            local delta = input.Position - dragStart
            local position = UDim2.new(startPos.X.Scale, math.max(startPos.X.Offset + delta.X , -10),
                startPos.Y.Scale, startPos.Y.Offset + delta.Y)

            game:GetService('TweenService'):Create(WindowFrame, TweenInfo.new(dragSpeed), {Position = position}):Play()
        end

        Header.InputBegan:Connect(function(input)
            if (input.UserInputType == Enum.UserInputType.MouseButton1 or input.UserInputType == Enum.UserInputType.Touch) then 
                dragToggle = true
                dragStart = input.Position
                startPos = WindowFrame.Position
                input.Changed:Connect(function()
                    if input.UserInputState == Enum.UserInputState.End then
                        dragToggle = false
                    end
                end)
            end
        end)

        NeverZen:Track(UserInputService.InputChanged:Connect(function(input)
            if input.UserInputType == Enum.UserInputType.MouseMovement or input.UserInputType == Enum.UserInputType.Touch then
                if dragToggle then
                    updateInput(input)
                end
            end
        end))

        return NeverZen.WindowSignal;
    end;

    function NeverZen:CreateNotifier()
        local Content = Instance.new("ScreenGui")
        local Notification = Instance.new("Frame")
        local UIListLayout = Instance.new("UIListLayout")

        Content.Name = NeverZen:RandomString()
        Content.Parent = CoreGui;
        Content.ResetOnSpawn = false
        Content.IgnoreGuiInset = true
        Content.ZIndexBehavior = Enum.ZIndexBehavior.Global;

        table.insert(NeverZen.Guis, Content);

        NeverZen.ProtectGui(Content)

        Notification.Name = NeverZen:RandomString()
        Notification.Parent = Content
        Notification.AnchorPoint = Vector2.new(1, 1)
        Notification.BackgroundColor3 = NeverZen.Theme.WindowBackgroundColor
        Notification.BackgroundTransparency = 1.000
        Notification.BorderColor3 = Color3.fromRGB(0, 0, 0)
        Notification.BorderSizePixel = 0
        Notification.Position = UDim2.new(1, -5, 1, -5)
        Notification.Size = UDim2.new(0, 220, 0, 65)
        Notification.ZIndex = 100

        UIListLayout.Parent = Notification
        UIListLayout.HorizontalAlignment = Enum.HorizontalAlignment.Right
        UIListLayout.SortOrder = Enum.SortOrder.LayoutOrder
        UIListLayout.VerticalAlignment = Enum.VerticalAlignment.Bottom
        UIListLayout.Padding = UDim.new(0,5)

        return {
            new = function(head , body , duration)
                local Notify = Instance.new("Frame")
                local UICorner = Instance.new("UICorner")
                local UIStroke = Instance.new("UIStroke")
                local Header = Instance.new("TextLabel")
                local Body = Instance.new("TextLabel")

                Notify.Name = NeverZen:RandomString()
                Notify.Parent = Notification
                Notify.BackgroundColor3 = NeverZen.Theme.WindowBackgroundColor
                Notify.BackgroundTransparency = 0.100
                Notify.BorderColor3 = Color3.fromRGB(0, 0, 0)
                Notify.BorderSizePixel = 0
                Notify.Size = UDim2.new(0, 0,0, 0)
                Notify.ClipsDescendants = true

                UICorner.CornerRadius = UDim.new(0, 4)
                UICorner.Parent = Notify

                UIStroke.Color = NeverZen.Theme.BackgroundColor
                UIStroke.Parent = Notify

                Header.Name = NeverZen:RandomString()
                Header.Parent = Notify
                Header.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                Header.BackgroundTransparency = 1.000
                Header.BorderColor3 = Color3.fromRGB(0, 0, 0)
                Header.BorderSizePixel = 0
                Header.Position = UDim2.new(0, 5, 0, 2)
                Header.Size = UDim2.new(1, -10, 0, 20)
                Header.Font = Enum.Font.GothamBold
                Header.Text = head
                Header.TextColor3 = Color3.fromRGB(255, 255, 255)
                Header.TextSize = 14.000
                Header.TextTransparency = 0.100
                Header.TextXAlignment = Enum.TextXAlignment.Left

                Body.Name = NeverZen:RandomString()
                Body.Parent = Notify
                Body.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
                Body.BackgroundTransparency = 1.000
                Body.BorderColor3 = Color3.fromRGB(0, 0, 0)
                Body.BorderSizePixel = 0
                Body.Position = UDim2.new(0, 5, 0, 22)
                Body.Size = UDim2.new(1, -10, 1, -25)
                Body.Font = Enum.Font.GothamMedium
                Body.Text = body
                Body.TextColor3 = Color3.fromRGB(255, 255, 255)
                Body.TextSize = 11.000
                Body.TextTransparency = 0.500
                Body.TextXAlignment = Enum.TextXAlignment.Left
                Body.TextYAlignment = Enum.TextYAlignment.Top

                local Min = TextService:GetTextSize(Header.Text,Header.TextSize,Header.Font,Vector2.new(math.huge,math.huge));
                local scale = TextService:GetTextSize(Body.Text,Body.TextSize,Body.Font,Vector2.new(math.huge,math.huge));

                Notify.Size = UDim2.new(0,  math.clamp(scale.X + 25 , Min.X + 10 , 10000),0, 0)

                TweenService:Create(Notify,TweenInfo.new(0.3, Enum.EasingStyle.Back, Enum.EasingDirection.Out),{
                    Size = UDim2.new(0, math.clamp(scale.X + 25 , Min.X + 10 , 10000), 0, scale.Y + 25)
                }):Play()

                task.delay(((duration or 5) - 0.3),function()
                    TweenService:Create(Notify,TweenInfo.new(0.3, Enum.EasingStyle.Back, Enum.EasingDirection.In),{
                    Size = UDim2.new(0, 0,0, scale.Y + 25)
                    }):Play()
                    task.wait(.3)
                    Notify:Destroy()
                end)
            end,
        }
    end;

    function NeverZen:Unload()
        for i, v in next, NeverZen.Cleanups do
            pcall(v);
        end;

        table.clear(NeverZen.Cleanups);

        for i, v in next, NeverZen.Connections do
            pcall(function()
                v:Disconnect();
            end)
        end;

        table.clear(NeverZen.Connections);

        for i, v in next, NeverZen.Guis do
            pcall(function()
                v:Destroy();
            end)
        end;

        table.clear(NeverZen.Guis);
    end;
end

local LoadingGUI = {
    ScreenGui = nil,
    Handler = nil,
    Content = nil,
    Progress = nil,
}

do
    LoadingGUI.ScreenGui = Instance.new("ScreenGui")
    LoadingGUI.ScreenGui.Name = "LoadingGUI"
    LoadingGUI.ScreenGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
    LoadingGUI.ScreenGui.ResetOnSpawn = false
    LoadingGUI.ScreenGui.IgnoreGuiInset = true
    LoadingGUI.ScreenGui.Parent = CoreGui

    NeverZen:ProtectGui(LoadingGUI.ScreenGui)

    LoadingGUI.Handler = Instance.new("CanvasGroup")
    LoadingGUI.Handler.Name = "Handler"
    LoadingGUI.Handler.Position = UDim2.new(0.5, 0, 0.5, 0)
    LoadingGUI.Handler.Size = UDim2.new(0, 294, 0, 129)
    LoadingGUI.Handler.BackgroundColor3 = Color3.new(1, 1, 1)
    LoadingGUI.Handler.BackgroundTransparency = 1
    LoadingGUI.Handler.BorderSizePixel = 0
    LoadingGUI.Handler.BorderColor3 = Color3.new(0, 0, 0)
    LoadingGUI.Handler.AnchorPoint = Vector2.new(0.5, 0.5)
    LoadingGUI.Handler.ClipsDescendants = true
    LoadingGUI.Handler.Active = true
    LoadingGUI.Handler.Parent = LoadingGUI.ScreenGui

    local HeadFrame = Instance.new("Frame")
    HeadFrame.Name = "HeadFrame"
    HeadFrame.Position = UDim2.new(0.5, 0, 0.1, 0)
    HeadFrame.Size = UDim2.new(1, 0, 0.2, 0)
    HeadFrame.BackgroundColor3 = Color3.new(0.0784314, 0.0784314, 0.0784314)
    HeadFrame.BackgroundTransparency = 0.1
    HeadFrame.BorderSizePixel = 0
    HeadFrame.BorderColor3 = Color3.new(0, 0, 0)
    HeadFrame.AnchorPoint = Vector2.new(0.5, 0.5)
    HeadFrame.Parent = LoadingGUI.Handler

    local HeadLabel = Instance.new("TextLabel")
    HeadLabel.Name = "HeadLabel"
    HeadLabel.Position = UDim2.new(0.5, 0, 0.5, 0)
    HeadLabel.Size = UDim2.new(0.95, 0, 0.6, 0)
    HeadLabel.BackgroundColor3 = Color3.new(1, 1, 1)
    HeadLabel.BackgroundTransparency = 1
    HeadLabel.BorderSizePixel = 0
    HeadLabel.BorderColor3 = Color3.new(0, 0, 0)
    HeadLabel.AnchorPoint = Vector2.new(0.5, 0.5)
    HeadLabel.Text = "Achaotic"
    HeadLabel.TextColor3 = Color3.new(0.819608, 0.819608, 0.819608)
    HeadLabel.TextSize = 15
    HeadLabel.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.Bold, Enum.FontStyle.Normal)
    HeadLabel.TextWrapped = true
    HeadLabel.TextXAlignment = Enum.TextXAlignment.Left
    HeadLabel.Parent = HeadFrame

    local UITextSizeConstraint = Instance.new("UITextSizeConstraint")
    UITextSizeConstraint.Name = "UITextSizeConstraint"

    UITextSizeConstraint.Parent = HeadLabel

    local UICorner = Instance.new("UICorner")
    UICorner.Name = "UICorner"
    UICorner.CornerRadius = UDim.new(0, 4)
    UICorner.Parent = LoadingGUI.Handler

    local UIStroke = Instance.new("UIStroke")
    UIStroke.Name = "UIStroke"
    UIStroke.Color = Color3.new(0, 0.0980392, 0.133333)
    UIStroke.Transparency = 0.85
    UIStroke.Parent = LoadingGUI.Handler

    local MainFrame = Instance.new("Frame")
    MainFrame.Name = "MainFrame"
    MainFrame.Position = UDim2.new(0.5, 0, 0.6, 0)
    MainFrame.Size = UDim2.new(1, 0, 0.8, 0)
    MainFrame.BackgroundColor3 = Color3.new(0.0470588, 0.0470588, 0.0470588)
    MainFrame.BackgroundTransparency = 0.1
    MainFrame.BorderSizePixel = 0
    MainFrame.BorderColor3 = Color3.new(0, 0, 0)
    MainFrame.AnchorPoint = Vector2.new(0.5, 0.5)
    MainFrame.Parent = LoadingGUI.Handler

    local Title = Instance.new("TextLabel")
    Title.Name = "Title"
    Title.Position = UDim2.new(0.5, 0, 0, 10)
    Title.Size = UDim2.new(1, -20, 0, 14)
    Title.BackgroundColor3 = Color3.new(1, 1, 1)
    Title.BackgroundTransparency = 1
    Title.BorderSizePixel = 0
    Title.BorderColor3 = Color3.new(0, 0, 0)
    Title.AnchorPoint = Vector2.new(0.5, 0)
    Title.Text = "Preloading Asset:"
    Title.TextColor3 = Color3.new(0.588235, 0.588235, 0.588235)
    Title.TextSize = 14
    Title.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.SemiBold, Enum.FontStyle.Normal)
    Title.TextXAlignment = Enum.TextXAlignment.Left
    Title.TextYAlignment = Enum.TextYAlignment.Top
    Title.Parent = MainFrame

    LoadingGUI.Content = Instance.new("TextLabel")
    LoadingGUI.Content.Name = "Content"
    LoadingGUI.Content.Position = UDim2.new(0.5, 0, 0.135659, 10)
    LoadingGUI.Content.Size = UDim2.new(1, -20, 0.281008, 20)
    LoadingGUI.Content.BackgroundColor3 = Color3.new(1, 1, 1)
    LoadingGUI.Content.BackgroundTransparency = 1
    LoadingGUI.Content.BorderSizePixel = 0
    LoadingGUI.Content.BorderColor3 = Color3.new(0, 0, 0)
    LoadingGUI.Content.AnchorPoint = Vector2.new(0.5, 0)
    LoadingGUI.Content.Text = "Pending"
    LoadingGUI.Content.TextColor3 = Color3.new(1, 1, 1)
    LoadingGUI.Content.TextSize = 20
    LoadingGUI.Content.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.SemiBold, Enum.FontStyle.Normal)
    LoadingGUI.Content.TextWrapped = true
    LoadingGUI.Content.TextXAlignment = Enum.TextXAlignment.Left
    LoadingGUI.Content.TextYAlignment = Enum.TextYAlignment.Top
    LoadingGUI.Content.Parent = MainFrame

    LoadingGUI.Progress = Instance.new("TextLabel")
    LoadingGUI.Progress.Name = "Progress"
    LoadingGUI.Progress.Position = UDim2.new(0.732993, 0, 0.610465, 10)
    LoadingGUI.Progress.Size = UDim2.new(0.534014, -20, 0, 20)
    LoadingGUI.Progress.BackgroundColor3 = Color3.new(1, 1, 1)
    LoadingGUI.Progress.BackgroundTransparency = 1
    LoadingGUI.Progress.BorderSizePixel = 0
    LoadingGUI.Progress.BorderColor3 = Color3.new(0, 0, 0)
    LoadingGUI.Progress.AnchorPoint = Vector2.new(0.5, 0)
    LoadingGUI.Progress.Text = "N/A"
    LoadingGUI.Progress.TextColor3 = Color3.new(0.784314, 0.784314, 0.784314)
    LoadingGUI.Progress.TextSize = 20
    LoadingGUI.Progress.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.SemiBold, Enum.FontStyle.Normal)
    LoadingGUI.Progress.TextXAlignment = Enum.TextXAlignment.Right
    LoadingGUI.Progress.TextYAlignment = Enum.TextYAlignment.Bottom
    LoadingGUI.Progress.Parent = MainFrame

    local Version = Instance.new("TextLabel")
    Version.Name = "Version"
    Version.Position = UDim2.new(0.267007, 0, 0.610465, 10)
    Version.Size = UDim2.new(0.534014, -20, 0, 20)
    Version.BackgroundColor3 = Color3.new(1, 1, 1)
    Version.BackgroundTransparency = 1
    Version.BorderSizePixel = 0
    Version.BorderColor3 = Color3.new(0, 0, 0)
    Version.AnchorPoint = Vector2.new(0.5, 0)
    Version.Text = "v1.274"
    Version.TextColor3 = Color3.new(0.392157, 0.392157, 0.392157)
    Version.TextSize = 12
    Version.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.SemiBold, Enum.FontStyle.Normal)
    Version.TextXAlignment = Enum.TextXAlignment.Left
    Version.TextYAlignment = Enum.TextYAlignment.Bottom
    Version.Parent = MainFrame
end

local NZNotification = NeverZen:CreateNotifier()

local IsErrorOccurred = false
task.spawn(function()
    local symbols = { "|", "/", "-", "\\", "|", "/", "-", "\\" }
    while true  do
        if IsErrorOccurred then break end
        for i = 1, #symbols do
            if IsErrorOccurred then break end
            LoadingGUI.Progress.Text = symbols[i]
            task.wait(0.1)
        end
    end
end)

local executorName = identifyexecutor and identifyexecutor() or "Unknown"

if not IsSupported then
    IsErrorOccurred = true
    NZNotification.new('BB Achaotic', 'Your executor was not supported.', 10)
    LoadingGUI.Content.Text = string.format("Your executor was not supported. (%s)", executorName)
    LoadingGUI.Content.TextColor3 = Color3.fromRGB(255, 100, 100)
    LoadingGUI.Progress.Text = "ERROR"
    LoadingGUI.Progress.TextColor3 = Color3.fromRGB(255, 100, 100)
    task.delay(10, function()
        LoadingGUI.ScreenGui:Destroy()
    end)
    return
end

local ACHAOTICASSETS = {
    CurrentCamera = nil,
    ServerStatsItem = nil,
    SwordAPI = nil,
    swordInstancesInstance = nil,
    swordInstances = nil,
    SwordController = nil,
    Replion = nil,
    Runtime = nil,
}

NZNotification.new('BB Achaotic', 'Attempting to load main script.', 5)
LoadingGUI.Content.Text = "Loading main script"

ACHAOTICASSETS.CurrentCamera = Workspace.CurrentCamera
ACHAOTICASSETS.ServerStatsItem = Stats.Network.ServerStatsItem
ACHAOTICASSETS.SwordAPI = ReplicatedStorage.Shared.SwordAPI
ACHAOTICASSETS.swordInstancesInstance = ReplicatedStorage.Shared.ReplicatedInstances.Swords
ACHAOTICASSETS.DebugFlags = require(ReplicatedStorage.Shared.DebugFlags)
ACHAOTICASSETS.Replion = require(ReplicatedStorage.Packages.Replion)
ACHAOTICASSETS.ThreadSafeTargetingHelper = require(ReplicatedStorage.Shared.ThreadSafeTargetingHelper)
ACHAOTICASSETS.swordInstances = require(ACHAOTICASSETS.swordInstancesInstance)
ACHAOTICASSETS.SwordController = nil
ACHAOTICASSETS.Runtime = Workspace:WaitForChild("Runtime")

do
    for _, connection in pairs(getconnections(ReplicatedStorage.Remotes.FireSwordInfo.OnClientEvent)) do
        if connection.Function and islclosure(connection.Function) then
            local upvalues = debug.getupvalues(connection.Function)
            if #upvalues == 1 and type(upvalues[1]) == "table" then
                ACHAOTICASSETS.SwordController = upvalues[1]
                break
            end
        end
    end
end

local ACHAOTICDATA = {
    Player = {
        LocalPlayer = Players.LocalPlayer,
        Character = nil,
        Humanoid = nil,
    },
    Connections = {},
    Balls = Workspace:WaitForChild("Balls"),
    Parry = {},
    Global = {
        AutoParryParried = false,
        Parries = 0,
        SuccessParries = 0,
        TornadoTime = 0,
        LerpRadians = 0,
        lastParryTime = 0,
        AutoParryCurrentAccuracy = 0,
        AutoSpamParryCurrentAccuracy = 0,
    },
    Config = {
        AutoParry = {
            Enabled = false,
            AntiCurveEnabled = true,
            AnimationFix = false
        },
        LobbyAutoParry = {
            Enabled = false,
            AntiCurveEnabled = true,
            AnimationFix = false
        },
        AutoSpamParry = {
            Enabled = false,
            Keybind = nil,
            DetectionMode = "Speed",
            AnimationFix = false,
            Spamming = false,
            Threshold = 3
        },
        ManualSpamParry = {
            Spamming = false,
            UI = false,
            Keybind = nil,
            AnimationFix = false
        },
        TriggerBot = {
            Enabled = false,
            UI = false,
            Keybind = nil,
            AnimationFix = false,
            InfinityDetection = false
        },
        BallSpeed = {
            Enabled = false
        },
        ClientStats = {
            Enabled = false
        },
        Animation = {
            GrabParry = nil,
            AnimationCache = {},
            AnimationDelay = 1,
            SpamAnimationParries = 0,
            AnimationSpammingMode = false,
        },
        ParrySettings = {
            Detections = {
                InfinityBall = {
                    Enabled = false,
                    Flag = false
                },
                DeathSlashBall = {
                    Enabled = false,
                    Flag = false
                },
                TimeHole = {
                    Enabled = false,
                    Flag = false
                },
                SlashesofFury = {
                    Enabled = false,
                    Flag = false,
                    Count = 0
                }
            },
            SpeedDivisorMultiplier = 1.1,
            AutoParryAccuracy = 80,
            AutoParryAutoAccuracy = false,
            AutoParryCooldownProtectionEnabled = false,
            ParryMethod = "Blatant",
            SlashesofFuryDetectionMaxParryCount = 36,
            SlashesofFuryDetectionParryDelay = 0.05,
            SpammingRPS = 300,
            ParryCurveDirection = "Camera",
            FastBallProtection = false,
            LobbyAutoParryAccuracy = 80,
            LobbySpeedDivisorMultiplier = 1.1,
            VisualiserParries = 0,
            SafeMode = true
        }
    }
}

local TriggerBotParried = false

local Visuals = {
    VisualisersEnabled = false,
    VisualiserService = {},
    HitEffectEnabled = false,
    HitEffectService = {
        BallEffects = {}
    },
    VisualParts = {}
}

function Visuals.VisualiserService:ClearAll()
    for _, part in pairs(Visuals.VisualParts) do
        if part and part.Parent then
            part:Destroy()
        end
    end
    Visuals.VisualParts = {}
end

local Immortality = {
    Enabled = false,
    SpeedBypassEnabled = true,
    Angle = 72,
    Height = 15,
    Depth = -8,
    SquareRadius = 10,
    UI = false
}

local ImmortalityUIService = {}

local SkinChanger = {
    Enabled = false,
    Targets = {
        SwordModel = {
            Enabled = false,
            ModelName = ""
        },
        SwordAnimation = {
            Enabled = false,
            AnimationName = ""
        },
        SwordFX = {
            Enabled = false,
            FXName = ""
        }
    },
    System = {
        SlashName = "SlashEffect",
        parrySuccessAllConnection = nil,
        parrySuccessClientConnection = nil,
        playParryFunc = nil,
        lastOtherParryTimestamp = 0,
        OriginalEquipSwordTo = nil,
        functions = {}
    }
}

local Optimization = {
    NoRenderEnabled = false,
    HideServerRendering = false
}

local UI = {
    Window = NeverZen.new({
        Name = "Achaotic",
        SubTitle = "Blade Ball v1.274",
        Keybind = Enum.KeyCode.LeftControl,
        Scale = UDim2.new(0, 611, 0, 396),
        Resizable = true,
        Shadow = false,
        Acrylic = false,
        ShowProfile = false
    }),
    AutoParryToggle = nil,
    ManualSpamParryToggle = nil,
    SpamLoopRPSLabel = nil,
    SpamAccumulatorLabel = nil,
    TriggerBotToggle = nil,
    BallSpeed = {
        ScreenGui = nil,
        Handler = nil,
        SpeedValue = nil,
        PeakSpeedValue = nil,
        PeakSpeed = 0,
    },
    TriggerBotUI = {
        ScreenGui = nil,
        Handler = nil,
        ToggleButton = nil,
    },
    ImmortalityToggle = nil,
    SpamUI = {
        ScreenGui = nil,
        Handler = nil,
        SpamButton = nil,
    },
    ImmortalityUI = {
        ScreenGui = nil,
        Handler = nil,
        ToggleButton = nil,
    },
    StatsUI = {
        ScreenGui = nil,
        Handler = nil,
        States ={
            FPS = nil,
            PING = nil,
            CPU = nil,
            MEMORY = nil
        }
    }
}

local Debug = {
    Spamming = {
        Speed = 0,
        LastRepeat = 0,
        RepeatedAmount = 0,
    }
}

local ManualSpamParryUIService = {}

local TriggerBotUIService = {}
local BallSpeedUIService = {}

local StatsUIService = {}

local AnimationFixService = {
    FEMode = false,
    Cache = {}
}

local ClearCache = nil
local ResetAccumulator = nil

local UnloadACHT = nil

local function GetCharacter(player)
    return player.Character
end

local function GetHumanoid()
    local character = GetCharacter(ACHAOTICDATA.Player.LocalPlayer)
    return character and character:FindFirstChildOfClass("Humanoid")
end

local CheckIfLegitParry = function(player)
    local IsLegit = true
    local Character = GetCharacter(player)
    if not Character then return false end
    if Character:GetAttribute("Stunned") then
        IsLegit = false
    end
    local IsInLobbyTrainning = player:GetAttribute("LobbyTraining") and (Character.Parent == workspace.Dead and true or false)
    if Character.Parent ~= Workspace.Alive and not (ACHAOTICASSETS.DebugFlags.LobbyParry or (player:GetAttribute("LobbyParry") or IsInLobbyTrainning)) then
        IsLegit = false
    end
    if Character:GetAttribute("DoNotParry") or Character:GetAttribute("ChargingAdrenaline") and player.Upgrades["Qi-Charge"].Value < 2 then
        IsLegit = false
    end
    if player:GetAttribute("LobbyParry") and player:GetAttribute("InLobbyParryCooldown") then
        IsLegit = false
    end

    return IsLegit, IsInLobbyTrainning
end

local function StopAnimation(animationtrack, FadeTime)
    local StopFadeTime = FadeTime or animationtrack:GetAttribute("StopFadeTime")
    animationtrack:Stop(StopFadeTime)
end

local function PlayGrabAnimation(animationtrack)
    local PlayFadeTime = animationtrack:GetAttribute("PlayFadeTime")
    local PlayWeight = animationtrack:GetAttribute("PlayWeight")
    local PlaySpeed = animationtrack:GetAttribute("PlaySpeed")
    animationtrack:Play(PlayFadeTime, PlayWeight, PlaySpeed)
end

local function GetParryAnimation(swordName)
    local character = GetCharacter(ACHAOTICDATA.Player.LocalPlayer)
    if not character then
        return nil
    end

    local RequiredSwordAPI = require(ACHAOTICASSETS.SwordAPI)

    local cacheKey = swordName or ""
    if AnimationFixService.Cache[cacheKey] then
        return AnimationFixService.Cache[cacheKey]
    end

    local animationType = "Default"
    local swordType = "Single"
    if swordName and swordName ~= "" then
        local swordData = ACHAOTICASSETS.swordInstances:GetSword(swordName)
        if swordData and type(swordData) == "table" then
            animationType = swordData.AnimationType or animationType
            swordType = swordData.SwordType or swordType
        end
    end

    local animation
    if RequiredSwordAPI and type(RequiredSwordAPI.GetAnimations) == "function" then
        local animations = RequiredSwordAPI:GetAnimations(character, {"Parry", "GrabParry"}, animationType, swordType)
        if type(animations) == "table" then
            for _, anim in pairs(animations) do
                if typeof(anim) == "Instance" then
                    animation = anim
                    break
                end
            end
        end
    end

    if not animation then
        local defaultCollection = ACHAOTICASSETS.SwordAPI.Collection.Default
        animation = defaultCollection and (defaultCollection:FindFirstChild("GrabParry") or defaultCollection:FindFirstChild("Grab"))
    end

    AnimationFixService.Cache[cacheKey] = animation
    return animation
end

local SpamAnimationFixLastPlayed = 0
local SpamAnimationFixBypass = false

local function PlayParry_Animation()
    local IsBlockLegit = CheckIfLegitParry(ACHAOTICDATA.Player.LocalPlayer)
    local SafeModeEnabled = ACHAOTICDATA.Config.ParrySettings.SafeMode
    local ShouldExecuteRemoteFireServer = (IsBlockLegit and SafeModeEnabled) or not SafeModeEnabled
    if not ShouldExecuteRemoteFireServer then
        return
    end

    local humanoid = GetHumanoid()
    if not humanoid then return end

    local currentSword = nil
    if SkinChanger.Enabled and SkinChanger.Targets.SwordAnimation.Enabled and SkinChanger.Targets.SwordAnimation.AnimationName ~= "" then
        currentSword = SkinChanger.Targets.SwordAnimation.AnimationName
    else
        local character = GetCharacter(ACHAOTICDATA.Player.LocalPlayer)
        if not character then return end
        currentSword = character:GetAttribute("CurrentlyEquippedSword")
    end
    
    local animation = GetParryAnimation(currentSword)
    if not animation then 
        animation = ACHAOTICASSETS.SwordAPI.Collection.Default:FindFirstChild("GrabParry")
        if not animation then return end
    end
    
    for _, track in pairs(humanoid.Animator:GetPlayingAnimationTracks()) do
        if track.Name == "GrabParry" or track.Name == "Grab" then
            if not ACHAOTICDATA.Config.Animation.AnimationSpammingMode then
                track.TimePosition = 0
            end
            StopAnimation(track, 0.1)
        elseif track.Name == "SuccessParry" or track.Name == "Success" then
            if ACHAOTICDATA.Config.Animation.AnimationSpammingMode then
                track.TimePosition = 0
            end
            StopAnimation(track, 0.1)
        end
    end
    ACHAOTICDATA.Config.Animation.GrabParry = humanoid.Animator:LoadAnimation(animation)
    ACHAOTICDATA.Config.Animation.GrabParry.Priority = Enum.AnimationPriority.Action
    PlayGrabAnimation(ACHAOTICDATA.Config.Animation.GrabParry)
end

local function SpamParry_Animation()
    if ((tick() - SpamAnimationFixLastPlayed) >= 0.1) or SpamAnimationFixBypass or ACHAOTICDATA.Config.Animation.AnimationSpammingMode then
        SpamAnimationFixLastPlayed = tick()
        SpamAnimationFixBypass = false
        PlayParry_Animation()
    end
end

do 
    SkinChanger.System.functions.setSword = function()
        pcall(function()
            local func = rawget(ACHAOTICASSETS.swordInstances, "EquipSwordTo")
            if type(func) == "function" then
                local ups = debug.getupvalues(func)
                for i = 1, #ups do
                    if type(ups[i]) == "boolean" then
                        debug.setupvalue(func, i, false)
                        break
                    end
                end
            end
        end)

        if SkinChanger.Targets.SwordModel.Enabled and SkinChanger.Targets.SwordModel.ModelName ~= "" then
            ACHAOTICASSETS.swordInstances:EquipSwordTo(GetCharacter(ACHAOTICDATA.Player.LocalPlayer), SkinChanger.Targets.SwordModel.ModelName)
        end
        
        if SkinChanger.Targets.SwordAnimation.Enabled and SkinChanger.Targets.SwordAnimation.AnimationName ~= "" and ACHAOTICASSETS.SwordController then
            ACHAOTICASSETS.SwordController:SetSword(SkinChanger.Targets.SwordAnimation.AnimationName)
        end
    end

    SkinChanger.System.functions.getSlashName = function(swordName)
        local swordData = ACHAOTICASSETS.swordInstances:GetSword(swordName)
        return (swordData and swordData.SlashName) or "SlashEffect"
    end

    SkinChanger.System.functions.updateSword = function()
        if SkinChanger.Targets.SwordFX.Enabled and SkinChanger.Targets.SwordFX.FXName ~= "" then
            SkinChanger.System.SlashName = SkinChanger.System.functions.getSlashName(SkinChanger.Targets.SwordFX.FXName)
        end
        SkinChanger.System.functions.setSword()
    end 
end

local CurrentCameraCFrame = ACHAOTICASSETS.CurrentCamera.CFrame

local function GetParry_Data(curveDirection, IsInLobbyTrainning)
    local PlayerPositions = {}
    local Vector2_Mouse_Location
    
    local isMobile = UserInputService.TouchEnabled and not UserInputService.MouseEnabled
    local LastInputType = UserInputService:GetLastInputType()
    local isRelevantInput = LastInputType and (
        LastInputType == Enum.UserInputType.MouseButton1 or 
        LastInputType == Enum.UserInputType.MouseButton2 or 
        LastInputType == Enum.UserInputType.Keyboard
    )
    
    if isRelevantInput and not isMobile then
        local Mouse_Location = UserInputService:GetMouseLocation()
        Vector2_Mouse_Location = {Mouse_Location.X, Mouse_Location.Y}
    else
        local viewportSize = ACHAOTICASSETS.CurrentCamera.ViewportSize
        Vector2_Mouse_Location = {viewportSize.X / 2, viewportSize.Y / 2}
    end
    
    if IsInLobbyTrainning then
        for _, player_character in workspace.Dead:GetChildren() do
            local player = Players:GetPlayerFromCharacter(player_character)

            if player and (player:GetAttribute("LobbyTraining") and player_character.PrimaryPart) then
                PlayerPositions[player_character.Name] = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(player_character.PrimaryPart.Position)
            end
        end

        for _, target in CollectionService:GetTagged("LobbyTrainingTarget") do
            PlayerPositions[target.Name] = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(target.Position)
        end
    else
        local CurrentlySelectedMode = Workspace:GetAttribute("CurrentlySelectedMode")

        if CurrentlySelectedMode == "Hovergoal" or CurrentlySelectedMode == "Soccer" then
            local TeamNumber
            if ACHAOTICASSETS.ThreadSafeTargetingHelper.GetPlayerTeam(ACHAOTICDATA.Player.LocalPlayer) == 1 then TeamNumber = 2 else TeamNumber = 1 end

            for _, hovergoalgoal in CollectionService:GetTagged("HovergoalGoal") do
                if hovergoalgoal.Name == ("Goal%*"):format((tostring(TeamNumber))) then
                    PlayerPositions[hovergoalgoal.Name] = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(hovergoalgoal.Target.Position)
                    break
                end
            end

            for _, player_character in Workspace.Alive:GetChildren() do
                if player_character ~= GetCharacter(ACHAOTICDATA.Player.LocalPlayer) and player_character.PrimaryPart and player_character:GetAttribute("IsTheRisingZombie") then
                    PlayerPositions[player_character.Name] = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(player_character.PrimaryPart.Position)
                end
            end
        else
            for _, player_character in Workspace.Alive:GetChildren() do
                if player_character ~= GetCharacter(ACHAOTICDATA.Player.LocalPlayer) and player_character.PrimaryPart then
                    PlayerPositions[player_character.Name] = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(player_character.PrimaryPart.Position)
                end
            end
        end
    end
    
    if curveDirection == 'Camera' then
        return {CurrentCameraCFrame, PlayerPositions, Vector2_Mouse_Location}
    elseif curveDirection == 'Straight' then
        local closestEntity = nil
        local closestDistance = math.huge
        local mouseVector = Vector2.new(Vector2_Mouse_Location[1], Vector2_Mouse_Location[2])

        if IsInLobbyTrainning then
            for _, player_character in workspace.Dead:GetChildren() do
                local player = Players:GetPlayerFromCharacter(player_character)

                if player and (player:GetAttribute("LobbyTraining") and player_character:FindFirstChild("HumanoidRootPart")) then
                    local screenPos, isOnScreen = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(player_character.PrimaryPart.Position)
                    if isOnScreen then
                        local playerScreenPos = Vector2.new(screenPos.X, screenPos.Y)
                        local distance = (mouseVector - playerScreenPos).Magnitude
                        if distance < closestDistance then
                            closestDistance = distance
                            closestEntity = player_character
                        end
                    end
                end
            end

            for _, target in CollectionService:GetTagged("LobbyTrainingTarget") do
                local screenPos, isOnScreen = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(target.Position)
                if isOnScreen then
                    local playerScreenPos = Vector2.new(screenPos.X, screenPos.Y)
                    local distance = (mouseVector - playerScreenPos).Magnitude
                    if distance < closestDistance then
                        closestDistance = distance
                        closestEntity = target
                    end
                end
            end
        else
            local CurrentlySelectedMode = Workspace:GetAttribute("CurrentlySelectedMode")

            if CurrentlySelectedMode == "Hovergoal" or CurrentlySelectedMode == "Soccer" then
                local TeamNumber
                if ACHAOTICASSETS.ThreadSafeTargetingHelper.GetPlayerTeam(ACHAOTICDATA.Player.LocalPlayer) == 1 then TeamNumber = 2 else TeamNumber = 1 end

                for _, hovergoalgoal in CollectionService:GetTagged("HovergoalGoal") do
                    if hovergoalgoal.Name == ("Goal%*"):format((tostring(TeamNumber))) then
                        local screenPos, isOnScreen = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(hovergoalgoal.Target.Position)
                        if isOnScreen then
                            local playerScreenPos = Vector2.new(screenPos.X, screenPos.Y)
                            local distance = (mouseVector - playerScreenPos).Magnitude
                            if distance < closestDistance then
                                closestDistance = distance
                                closestEntity = hovergoalgoal.Target
                                break
                            end
                        end
                    end
                end

                for _, player_character in Workspace.Alive:GetChildren() do
                    if player_character ~= GetCharacter(ACHAOTICDATA.Player.LocalPlayer) and player_character.PrimaryPart and player_character:GetAttribute("IsTheRisingZombie") then
                        local screenPos, isOnScreen = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(player_character.PrimaryPart.Position)
                        if isOnScreen then
                            local playerScreenPos = Vector2.new(screenPos.X, screenPos.Y)
                            local distance = (mouseVector - playerScreenPos).Magnitude
                            if distance < closestDistance then
                                closestDistance = distance
                                closestEntity = player_character
                            end
                        end
                    end
                end
            else
                for _, player_character in Workspace.Alive:GetChildren() do
                    if player_character ~= GetCharacter(ACHAOTICDATA.Player.LocalPlayer) and player_character.PrimaryPart then
                        local screenPos, isOnScreen = ACHAOTICASSETS.CurrentCamera:WorldToScreenPoint(player_character.PrimaryPart.Position)
                        if isOnScreen then
                            local playerScreenPos = Vector2.new(screenPos.X, screenPos.Y)
                            local distance = (mouseVector - playerScreenPos).Magnitude
                            if distance < closestDistance then
                                closestDistance = distance
                                closestEntity = player_character
                            end
                        end
                    end
                end
            end
        end
        
        if closestEntity and closestEntity.PrimaryPart then
            return {CFrame.new(GetCharacter(ACHAOTICDATA.Player.LocalPlayer).PrimaryPart.Position, closestEntity.PrimaryPart.Position), PlayerPositions, Vector2_Mouse_Location}
        else
            return {CurrentCameraCFrame, PlayerPositions, Vector2_Mouse_Location}
        end
    elseif curveDirection == 'Up' then
        local upDirection = CurrentCameraCFrame.UpVector * 1e9
        return {CFrame.new(CurrentCameraCFrame.Position, CurrentCameraCFrame.Position + upDirection), PlayerPositions, Vector2_Mouse_Location}
    elseif curveDirection == 'Down' then
        local downDirection = CurrentCameraCFrame.UpVector * -1e9
        return {CFrame.new(CurrentCameraCFrame.Position, CurrentCameraCFrame.Position + downDirection), PlayerPositions, Vector2_Mouse_Location}
    elseif curveDirection == 'Left' then
        local leftDirection = CurrentCameraCFrame.RightVector * -1e9
        return {CFrame.new(CurrentCameraCFrame.Position, CurrentCameraCFrame.Position + leftDirection), PlayerPositions, Vector2_Mouse_Location}
    elseif curveDirection == 'Right' then
        local rightDirection = CurrentCameraCFrame.RightVector * 1e9
        return {CFrame.new(CurrentCameraCFrame.Position, CurrentCameraCFrame.Position + rightDirection), PlayerPositions, Vector2_Mouse_Location}
    elseif curveDirection == 'Backward' then
        local backDirection = CurrentCameraCFrame.LookVector * -1e9
        return {CFrame.new(CurrentCameraCFrame.Position, CurrentCameraCFrame.Position + backDirection), PlayerPositions, Vector2_Mouse_Location}
    elseif curveDirection == 'Random' then
        local randomDirection = Vector3.new(math.random(-1e9, 1e9), math.random(-1e9, 1e9), math.random(-1e9, 1e9))
        return {CFrame.new(CurrentCameraCFrame.Position, CurrentCameraCFrame.Position + randomDirection), PlayerPositions, Vector2_Mouse_Location}
    elseif curveDirection == 'Accelerate' then
        local accelerateDirection = CurrentCameraCFrame.LookVector * 10 + Vector3.new(0,7,0)
        return {CFrame.new(CurrentCameraCFrame.Position, CurrentCameraCFrame.Position + accelerateDirection), PlayerPositions, Vector2_Mouse_Location}
    elseif curveDirection == 'Decelerate' then
        local decelerateDirection = Vector3.new(0, -1, 0) * 1e9
        return {CFrame.new(CurrentCameraCFrame.Position, CurrentCameraCFrame.Position + decelerateDirection), PlayerPositions, Vector2_Mouse_Location}
    else
        return {
            CurrentCameraCFrame,
            PlayerPositions,
            Vector2_Mouse_Location
        }
    end
end

LoadingGUI.Content.Text = "Fetching game data"

local ParryDATA = {
    ParryUUID = nil,
    ParryHash = nil,
    ParryFunction = nil,
    ParryRemote = nil,
    ParryIndex = 0.500,
}

local PRYInstance = ReplicatedStorage:FindFirstChild("PRY", true)
local PRYFunc = PRYInstance and require(PRYInstance) or nil

local ParryUUID = debug.getupvalue(PRYFunc, 8)
local ParryHash = debug.getupvalue(PRYFunc, 3)[2]
local ParryRemote = (function()
    local RemoteName = string.gsub(game.JobId, '-', '')
    local Network = debug.getupvalue(PRYFunc, 6)
    local CachedParryRemote = nil
    local GetRemote = Network.RemoteEvent
    task.spawn(function()
        setthreadidentity(2)
        setfenv(0, getfenv(PRYFunc))
        setfenv(1, getfenv(PRYFunc))
        CachedParryRemote = GetRemote(Network, RemoteName)
    end)
    return CachedParryRemote
end)()

ParryDATA.ParryUUID = ParryUUID
ParryDATA.ParryHash = ParryHash
ParryDATA.ParryFunction = PRYFunc
ParryDATA.ParryRemote = ParryRemote

print(string.format("[ACHAOTIC]:[DEBUG]\nParryFunction: %s\nParryUUID: %s\nParryHash: %s\nParryRemote: %s", tostring(ParryDATA.ParryFunction), tostring(ParryDATA.ParryUUID), tostring(ParryDATA.ParryHash), tostring(ParryDATA.ParryRemote)))
if ParryDATA.ParryFunction and ParryDATA.ParryUUID and ParryDATA.ParryHash and ParryDATA.ParryRemote then
    LoadingGUI.Content.Text = "Game data fetched successfully."
    NZNotification.new('BB Achaotic', 'Successfully fetched game data.', 5)
else 
    IsErrorOccurred = true
    LoadingGUI.Content.Text = "Failed to fetch game data."
    LoadingGUI.Progress.Text = "ERROR"
    LoadingGUI.Content.TextColor3 = Color3.fromRGB(255, 100, 100)
    LoadingGUI.Progress.TextColor3 = Color3.fromRGB(255, 100, 100)
    NZNotification.new('BB Achaotic', 'Failed to fetch game data, please check developer console.', 5)
    task.delay(5, function()
        LoadingGUI.ScreenGui:Destroy()
    end)
    return
end

local GetParryIndex = function()
    local ParryIndex = 0.5
    local ReplionData = ACHAOTICASSETS.Replion.Client:WaitReplion("Data")
    local timesParried = ReplionData and ReplionData:Get("timesParried") or 0

    if timesParried then
        if timesParried == 0 then
            ParryIndex = 1.5
        elseif timesParried == 1 then
            ParryIndex = 1.25
        elseif timesParried == 2 then
            ParryIndex = 1
        elseif timesParried == 3 then
            ParryIndex = 0.75
        elseif timesParried == 4 then
            ParryIndex = 0.625
        end
    end

    return ParryIndex
end

LoadingGUI.Content.Text = "Loading functions."

local function GetParryToken(pryFuncConverter, parryHash)
    local Constant = tostring(pryFuncConverter(parryHash, 'TIME'))
    local Time = tostring(math.floor(Workspace:GetServerTimeNow() * 100))
    local len = #Time
    local constLen = #Constant
    local cIndex = 1
    local Encoded = table.create(len)
    for i = 1, len do
        local tByte = string.byte(Time, i)
        local cByte = string.byte(Constant, cIndex)
        Encoded[i] = bit32.bxor(bit32.band(tByte + i, 255), cByte)
        cIndex = cIndex + 1
        if cIndex > constLen then cIndex = 1 end
    end
    return string.char(table.unpack(Encoded))
end

local ExecuteRemoteFireServer = function(ParryCurvingData, ParryDATA)
    local ParryRemote = ParryDATA.ParryRemote
    local RawPREFireServer = clonefunction(ParryRemote.FireServer)
    local ParryIndex = GetParryIndex()
    
    local ParryFunction = ParryDATA.ParryFunction
    local ParryUUID = ParryDATA.ParryUUID
    local ParryHash = ParryDATA.ParryHash
    local PRYFUNCConverter = debug.getupvalue(ParryFunction, 4)
    local ParryToken = GetParryToken(PRYFUNCConverter, ParryHash)

    task.spawn(function()
        local Arguments = {
            ParryUUID, 
            ParryHash, 
            ParryToken,
            ParryIndex, 
            ParryCurvingData[1], 
            ParryCurvingData[2], 
            ParryCurvingData[3], 
            false
        }
        RawPREFireServer(ParryRemote, table.unpack(Arguments))
    end)
end

local FireParry = function()
    local ParryMethod = ACHAOTICDATA.Config.ParrySettings.ParryMethod
    if ParryMethod == "Blatant" then
        local IsBlockLegit, IsInLobbyTrainning = CheckIfLegitParry(ACHAOTICDATA.Player.LocalPlayer)
        local SafeModeEnabled = ACHAOTICDATA.Config.ParrySettings.SafeMode
        local ShouldExecuteRemoteFireServer = (IsBlockLegit and SafeModeEnabled) or not SafeModeEnabled
        if ShouldExecuteRemoteFireServer then
            local ParryCurvingData = GetParry_Data(ACHAOTICDATA.Config.ParrySettings.ParryCurveDirection, IsInLobbyTrainning)
            ExecuteRemoteFireServer(ParryCurvingData, ParryDATA)
        end
    elseif ParryMethod == "Legit" then
        local BlockButton = ACHAOTICDATA.Player.LocalPlayer.PlayerGui.Hotbar.Block
        firesignal(BlockButton.Activated)
    end

    if ACHAOTICDATA.Global.Parries <= 7 then
        ACHAOTICDATA.Global.Parries += 1
        task.delay(0.5, function()
            if ACHAOTICDATA.Global.Parries > 0 then
                ACHAOTICDATA.Global.Parries -= 1
            end
        end)
    end
end

local function Get_Balls()
    local BallInstances = {}
    for _, Instance in pairs(ACHAOTICDATA.Balls:GetChildren()) do
        if Instance:GetAttribute("realBall") then
            table.insert(BallInstances, Instance)
        end
    end
    return BallInstances
end

local function GetTraining_Balls()
    local BallInstances = {}
    for _, Instance in pairs(Workspace:WaitForChild("TrainingBalls"):GetChildren()) do
        if Instance:GetAttribute("realBall") then
            table.insert(BallInstances, Instance)
        end
    end
    return BallInstances
end

local function GetLinear_Interpolation(a, b, time_volume)
    return a + (b - a) * time_volume
end

--[[
local function GetLinear_Interpolation(a, b, time_volume)
    return a + (b - a) * time_volume
end

local function IsBall_Curved(Ball, Ping, char)
    if not Ball then
        return false
    end

    local Zoomies = Ball:FindFirstChild("zoomies")

    if not Zoomies then
        return false
    end

    local velocity = Zoomies.VectorVelocity
    local ball_direction = velocity.Unit
    local direction = (char.PrimaryPart.Position - Ball.Position).Unit
    local dot = direction:Dot(ball_direction)
    local speed = velocity.Magnitude
    local speed_threshold = math.min(speed / 100, 40)
    local direction_difference = (ball_direction - velocity).Unit
    local direction_similarity = direction:Dot(direction_difference)
    local dot_difference = dot - direction_similarity
    local distance = (char.PrimaryPart.Position - Ball.Position).Magnitude
    local dot_threshold = 0.5 - (Ping / 1000)
    local reach_time = distance / speed - (Ping / 1000)
    local ball_distance_threshold = 15 - math.min(distance / 1000, 15) + speed_threshold
    local clamped_dot = math.clamp(dot, -1, 1)
    local radians = math.rad(math.asin(clamped_dot))

    table.insert(ACHAOTICDATA.Parry[Ball].velHistory, velocity)
    if #ACHAOTICDATA.Parry[Ball].velHistory > 4 then
        table.remove(ACHAOTICDATA.Parry[Ball].velHistory, 1)
    end

    local enough_speed = speed > 160
    if enough_speed and reach_time > (Ping / 10 + (1 / 33.33)) then
        if speed < 300 then
            ball_distance_threshold = math.max(ball_distance_threshold - 15, 15)
        elseif speed > 300 and speed < 600 then
            ball_distance_threshold = math.max(ball_distance_threshold - 16, 16)
        elseif speed > 600 and speed < 1000 then
            ball_distance_threshold = math.max(ball_distance_threshold - 17, 17)
        elseif speed > 1000 and speed < 1500 then
            ball_distance_threshold = math.max(ball_distance_threshold - 19, 19)
        elseif speed > 1500 then
            ball_distance_threshold = math.max(ball_distance_threshold - 20, 20)
        end
    end

    if distance < ball_distance_threshold then
        return false
    end

    local adjusted_reach_time = reach_time + (1 / 33.33)
    if speed < 300 then
        if (tick() - ACHAOTICDATA.Parry[Ball].curving) < (adjusted_reach_time / 1.2) then
            return true
        end
    elseif speed >= 300 and speed < 450 then
        if (tick() - ACHAOTICDATA.Parry[Ball].curving) < (adjusted_reach_time / 1.21) then
            return true
        end
    elseif speed > 450 and speed < 600 then
        if (tick() - ACHAOTICDATA.Parry[Ball].curving) < (adjusted_reach_time / 1.335) then
            return true
        end
    elseif speed > 600 then
        if (tick() - ACHAOTICDATA.Parry[Ball].curving) < (adjusted_reach_time / 1.5) then
            return true
        end
    end

    local dot_threshold = 0.5 - (Ping / 1000)
    local direction_difference = (ball_direction - velocity.Unit)
    local direction_similarity = direction:Dot(direction_difference.Unit)
    local dot_difference = dot - direction_similarity
    
    if dot_difference < dot_threshold then
        return true
    end

    local clamped_dot = math.clamp(dot, -1, 1)
    local radians = math.deg(math.asin(clamped_dot))

    ACHAOTICDATA.Parry[Ball].lerp_radians = GetLinear_Interpolation(ACHAOTICDATA.Parry[Ball].lerp_radians, radians, 0.8)

    if speed < 300 then
        if ACHAOTICDATA.Parry[Ball].lerp_radians < 0.02 then
            ACHAOTICDATA.Parry[Ball].last_warping = tick()
        end
        if (tick() - ACHAOTICDATA.Parry[Ball].last_warping) < (adjusted_reach_time / 1.19) then
            return true
        end
    else
        if ACHAOTICDATA.Parry[Ball].lerp_radians < 0.018 then
            ACHAOTICDATA.Parry[Ball].last_warping = tick()
        end
        if (tick() - ACHAOTICDATA.Parry[Ball].last_warping) < (adjusted_reach_time / 1.5) then
            return true
        end
    end

    if #ACHAOTICDATA.Parry[Ball].velHistory >= 4 then
        local intended_direction_difference = (ball_direction - ACHAOTICDATA.Parry[Ball].velHistory[1].Unit).Unit
        local intended_dot = direction:Dot(intended_direction_difference)
        local intended_dot_difference = dot - intended_dot

        local intended_direction_difference2 = (ball_direction - ACHAOTICDATA.Parry[Ball].velHistory[2].Unit).Unit
        local intended_dot2 = direction:Dot(intended_direction_difference2)
        local intended_dot_difference2 = dot - intended_dot2

        if intended_dot_difference < dot_threshold or intended_dot_difference2 < dot_threshold then
            return true
        end
    end

    local backwards_curve_detected = false
    local backwards_angle_threshold = 60

    local horiz_direction = Vector3.new(char.PrimaryPart.Position.X - Ball.Position.X, 0, char.PrimaryPart.Position.Z - Ball.Position.Z)
    if horiz_direction.Magnitude > 0 then
        horiz_direction = horiz_direction.Unit
    end

    local away_from_player = -horiz_direction

    local horiz_ball_dir = Vector3.new(ball_direction.X, 0, ball_direction.Z)
    if horiz_ball_dir.Magnitude > 0 then
        horiz_ball_dir = horiz_ball_dir.Unit
        local backwards_angle = math.deg(math.acos(math.clamp(away_from_player:Dot(horiz_ball_dir), -1, 1)))
        if backwards_angle < backwards_angle_threshold then
            backwards_curve_detected = true
        end
    end

    return (dot < dot_threshold) or backwards_curve_detected
end
]]

local function IsBall_Curved(Ball, Velocity, Speed, Distance, PlayerPos, Ping)
    if not Ball then
        return false
    end

    if not Velocity then
        return false
    end

    local ball_direction = Velocity.Unit
    local direction = (PlayerPos - Ball.Position).Unit
    local dot = direction:Dot(ball_direction)
    local speed_threshold = math.min(Speed / 100, 40)
    local direction_difference = (ball_direction - Velocity).Unit
    local direction_similarity = direction:Dot(direction_difference)
    local dot_difference = dot - direction_similarity
    local dot_threshold = 0.5 - (Ping / 1000)
    local reach_time = Distance / Speed - (Ping / 1000)
    local ball_distance_threshold = 15 - math.min(Distance / 1000, 15) + speed_threshold
    local clamped_dot = math.clamp(dot, -1, 1)
    local radians = math.rad(math.asin(clamped_dot))

    table.insert(ACHAOTICDATA.Parry[Ball].velHistory, Velocity)
    if #ACHAOTICDATA.Parry[Ball].velHistory > 4 then
        table.remove(ACHAOTICDATA.Parry[Ball].velHistory, 1)
    end

    local enough_speed = Speed > 160
    if enough_speed and reach_time > (Ping / 10 + (1 / 33.33)) then
        if Speed < 300 then
            ball_distance_threshold = math.max(ball_distance_threshold - 15, 15)
        elseif Speed > 300 and Speed < 600 then
            ball_distance_threshold = math.max(ball_distance_threshold - 16, 16)
        elseif Speed > 600 and Speed < 1000 then
            ball_distance_threshold = math.max(ball_distance_threshold - 17, 17)
        elseif Speed > 1000 and Speed < 1500 then
            ball_distance_threshold = math.max(ball_distance_threshold - 19, 19)
        elseif Speed > 1500 then
            ball_distance_threshold = math.max(ball_distance_threshold - 20, 20)
        end
    end

    if Distance < ball_distance_threshold then
        return false
    end

    local adjusted_reach_time = reach_time + (1 / 33.33)
    if Speed < 300 then
        if (tick() - ACHAOTICDATA.Parry[Ball].curving) < (adjusted_reach_time / 1.2) then
            return true
        end
    elseif Speed >= 300 and Speed < 450 then
        if (tick() - ACHAOTICDATA.Parry[Ball].curving) < (adjusted_reach_time / 1.21) then
            return true
        end
    elseif Speed > 450 and Speed < 600 then
        if (tick() - ACHAOTICDATA.Parry[Ball].curving) < (adjusted_reach_time / 1.335) then
            return true
        end
    elseif Speed > 600 then
        if (tick() - ACHAOTICDATA.Parry[Ball].curving) < (adjusted_reach_time / 1.5) then
            return true
        end
    end

    local dot_threshold = 0.5 - (Ping / 1000)
    local direction_difference = (ball_direction - Velocity.Unit)
    local direction_similarity = direction:Dot(direction_difference.Unit)
    local dot_difference = dot - direction_similarity

    if dot_difference < dot_threshold then
        return true
    end

    local clamped_dot = math.clamp(dot, -1, 1)
    local radians = math.deg(math.asin(clamped_dot))

    ACHAOTICDATA.Parry[Ball].lerp_radians = ACHAOTICDATA.Parry[Ball].lerp_radians + (radians - ACHAOTICDATA.Parry[Ball].lerp_radians) * 0.8

    if Speed < 300 then
        if ACHAOTICDATA.Parry[Ball].lerp_radians < 0.02 then
            ACHAOTICDATA.Parry[Ball].last_warping = tick()
        end
        if (tick() - ACHAOTICDATA.Parry[Ball].last_warping) < (adjusted_reach_time / 1.19) then
            return true
        end
    else
        if ACHAOTICDATA.Parry[Ball].lerp_radians < 0.018 then
            ACHAOTICDATA.Parry[Ball].last_warping = tick()
        end
        if (tick() - ACHAOTICDATA.Parry[Ball].last_warping) < (adjusted_reach_time / 1.5) then
            return true
        end
    end

    if #ACHAOTICDATA.Parry[Ball].velHistory >= 4 then
        local intended_direction_difference = (ball_direction - ACHAOTICDATA.Parry[Ball].velHistory[1].Unit).Unit
        local intended_dot = direction:Dot(intended_direction_difference)
        local intended_dot_difference = dot - intended_dot

        local intended_direction_difference2 = (ball_direction - ACHAOTICDATA.Parry[Ball].velHistory[2].Unit).Unit
        local intended_dot2 = direction:Dot(intended_direction_difference2)
        local intended_dot_difference2 = dot - intended_dot2

        if intended_dot_difference < dot_threshold or intended_dot_difference2 < dot_threshold then
            return true
        end
    end

    local backwards_curve_detected = false
    local backwards_angle_threshold = 60

    local horiz_direction = Vector3.new(PlayerPos.X - Ball.Position.X, 0, PlayerPos.Z - Ball.Position.Z)
    if horiz_direction.Magnitude > 0 then
        horiz_direction = horiz_direction.Unit
    end

    local away_from_player = -horiz_direction

    local horiz_ball_dir = Vector3.new(ball_direction.X, 0, ball_direction.Z)
    if horiz_ball_dir.Magnitude > 0 then
        horiz_ball_dir = horiz_ball_dir.Unit
        local backwards_angle = math.deg(math.acos(math.clamp(away_from_player:Dot(horiz_ball_dir), -1, 1)))
        if backwards_angle < backwards_angle_threshold then
            backwards_curve_detected = true
        end
    end

    return (dot < dot_threshold) or backwards_curve_detected
end

local function GetClosest_Player()
    local closestPlayer = nil
    local closestDistance = math.huge
    local lpCharacter = GetCharacter(ACHAOTICDATA.Player.LocalPlayer)
    if not lpCharacter or not lpCharacter.PrimaryPart then
        return nil
    end

    for _, entity in ipairs(Workspace.Alive:GetChildren()) do
        if entity ~= lpCharacter and entity.PrimaryPart then
            local distance = (lpCharacter.PrimaryPart.Position - entity.PrimaryPart.Position).Magnitude
            if distance < closestDistance then
                closestDistance = distance
                closestPlayer = entity
            end
        end
    end

    return closestPlayer, closestDistance
end        

local function MainConnection()
    if not GetCharacter(ACHAOTICDATA.Player.LocalPlayer) or not GetCharacter(ACHAOTICDATA.Player.LocalPlayer).PrimaryPart then
        return
    end
    local IsSpamming = ACHAOTICDATA.Config.AutoSpamParry.Spamming or ACHAOTICDATA.Config.ManualSpamParry.Spamming 
    do
        local BallsList = Get_Balls()
        if ACHAOTICDATA.Config.AutoParry.Enabled and not IsSpamming and not ACHAOTICDATA.Config.TriggerBot.Enabled then
            for _, Ball in pairs(BallsList) do
                if not Ball then
                    continue
                end

                if not ACHAOTICDATA.Parry[Ball] then
                    ACHAOTICDATA.Parry[Ball] = {
                        lastVelUnit = nil,
                        velHistory = {},
                        lerp_radians = 0,
                        last_warping = 0,
                        curving = tick(),
                        LastParry = 0,
                        LobbyParried = false,
                        LobbyLastParry = tick(),
                        TargetConn = Ball:GetAttributeChangedSignal('target'):Connect(function()
                            ACHAOTICDATA.Global.AutoParryParried = false
                        end),
                        TornadoConn = Ball.ChildAdded:Connect(function(child)
                            if child.Name:lower():find('aerodynamicslashvfx') then
                                ACHAOTICDATA.Global.TornadoTime = tick()
                            end
                        end)
                    }
                end

                local zoomies = Ball:FindFirstChild('zoomies')
                if not zoomies then
                    continue
                end

                if ACHAOTICDATA.Global.AutoParryParried then
                    continue
                end

                local lp_character = GetCharacter(ACHAOTICDATA.Player.LocalPlayer)
                if not lp_character or not lp_character.PrimaryPart then
                    continue
                end
                local ball_target = Ball:GetAttribute('target')
                local velocity = zoomies.VectorVelocity
                local distance = (lp_character.PrimaryPart.Position - Ball.Position).Magnitude
                local raw_ping = Stats.Network.ServerStatsItem['Data Ping']:GetValue()
                local ping = raw_ping / 10
                local ping_threshold = math.clamp(ping / 10, 5, 17)
                local speed = velocity.Magnitude
                local capped_speed_diff = math.min(math.max(speed - 9.5, 0), 650)
                local speed_divisor = (2.4 + capped_speed_diff * 0.002) * ACHAOTICDATA.Config.ParrySettings.SpeedDivisorMultiplier
                local parry_accuracy = ping_threshold + math.max(speed / speed_divisor, 9.5)
                local curving = IsBall_Curved(Ball, velocity, speed, distance, lp_character.PrimaryPart.Position, raw_ping)

                ACHAOTICDATA.Global.AutoParryCurrentAccuracy = parry_accuracy

                if ACHAOTICASSETS.Runtime:FindFirstChild('Tornado') then
                    if (tick() - ACHAOTICDATA.Global.TornadoTime) < (ACHAOTICASSETS.Runtime.Tornado:GetAttribute("TornadoTime") or 1) + 0.314159 then
                        continue
                    end
                end

                if Ball:FindFirstChild('ComboCounter') then continue end
                if lp_character.PrimaryPart:FindFirstChild('SingularityCape') then continue end
                if ACHAOTICDATA.Config.ParrySettings.Detections.InfinityBall.Enabled and ACHAOTICDATA.Config.ParrySettings.Detections.InfinityBall.Flag then continue end
                if ACHAOTICDATA.Config.ParrySettings.Detections.DeathSlashBall.Enabled and ACHAOTICDATA.Config.ParrySettings.Detections.DeathSlashBall.Flag then continue end
                if ACHAOTICDATA.Config.ParrySettings.Detections.TimeHole.Enabled and ACHAOTICDATA.Config.ParrySettings.Detections.TimeHole.Flag then continue end
                if ACHAOTICDATA.Config.AutoParry.AntiCurveEnabled and curving then continue end
               
                if ball_target == tostring(ACHAOTICDATA.Player.LocalPlayer) and distance <= parry_accuracy then
                    if ACHAOTICDATA.Config.ParrySettings.AutoParryCooldownProtectionEnabled then
                        local ok, ParryCD = pcall(function() return ACHAOTICDATA.Player.LocalPlayer.PlayerGui.Hotbar.Block.UIGradient end)
                        if (ok and ParryCD) and ParryCD.Offset.Y < 0.4 then
                            ReplicatedStorage.Remotes.AbilityButtonPress:Fire()
                        end
                    end

                    local parry_time = tick()
                    local time_view = parry_time - ACHAOTICDATA.Parry[Ball].LastParry
                    if time_view > 0.25 and ACHAOTICDATA.Config.AutoParry.AnimationFix and ACHAOTICDATA.Config.ParrySettings.ParryMethod ~= "Legit" then
                        PlayParry_Animation()
                    end
                    FireParry()
                    ACHAOTICDATA.Parry[Ball].LastParry = parry_time
                    ACHAOTICDATA.Global.AutoParryParried = true
                end
                local last_parrys = tick()
                repeat
                    RunService.PreSimulation:Wait()
                until (tick() - last_parrys) >= 1 or not ACHAOTICDATA.Global.AutoParryParried
                ACHAOTICDATA.Global.AutoParryParried = false
            end
        else
            ACHAOTICDATA.Global.AutoParryCurrentAccuracy = 0
        end

        if ACHAOTICDATA.Config.LobbyAutoParry.Enabled then
            local LobbyBallsList = GetTraining_Balls()
            for _, Ball in pairs(LobbyBallsList) do
                if not Ball then
                    return
                end
                
                if not ACHAOTICDATA.Parry[Ball] then
                    ACHAOTICDATA.Parry[Ball] = {
                        lastVelUnit = nil,
                        velHistory = {},
                        lerp_radians = 0,
                        last_warping = 0,
                        curving = tick(),
                        LastParry = tick(),
                        LobbyParried = false,
                        LobbyLastParry = tick(),
                        TargetConn = Ball:GetAttributeChangedSignal('target'):Connect(function()
                            ACHAOTICDATA.Parry[Ball].LobbyParried = false
                        end)
                    }
                end
                
                local Zoomies = Ball:FindFirstChild('zoomies')
                if not Zoomies then
                    return
                end

                if ACHAOTICDATA.Parry[Ball].LobbyParried then
                    return
                end

                local Ball_Target = Ball:GetAttribute('target')
                local Velocity = Zoomies.VectorVelocity
                local Distance = (GetCharacter(ACHAOTICDATA.Player.LocalPlayer).PrimaryPart.Position - Ball.Position).Magnitude
                local Raw_Ping = Stats.Network.ServerStatsItem['Data Ping']:GetValue()
                local Ping = Raw_Ping / 10
                local Ping_Threshold = math.clamp(Ping / 10, 5, 17)
                local Speed = Velocity.Magnitude
                local cappedSpeedDiff = math.min(math.max(Speed - 9.5, 0), 650)
                local speed_divisor_base = 2.4 + cappedSpeedDiff * 0.002
                local speed_divisor = speed_divisor_base * ACHAOTICDATA.Config.ParrySettings.LobbySpeedDivisorMultiplier
                local Parry_Accuracy = Ping_Threshold + math.max(Speed / speed_divisor, 9.5)
                local Curved = false --IsBall_Curved(Ball, Raw_Ping, GetCharacter(ACHAOTICDATA.Player.LocalPlayer))

                local CurveVaildation = Curved and ACHAOTICDATA.Config.LobbyAutoParry.AntiCurveEnabled

                if Ball_Target == tostring(ACHAOTICDATA.Player.LocalPlayer) and Distance <= Parry_Accuracy and not CurveVaildation then
                    local Parry_Time = tick()
                    local Time_View = Parry_Time - (ACHAOTICDATA.Parry[Ball].LobbyLastParry)
                    if Time_View > 0.25 and ACHAOTICDATA.Config.LobbyAutoParry.AnimationFix and ACHAOTICDATA.Config.ParrySettings.ParryMethod ~= "Legit" then
                        PlayParry_Animation()
                    end

                    FireParry()

                    ACHAOTICDATA.Parry[Ball].LobbyLastParry = Parry_Time
                    ACHAOTICDATA.Parry[Ball].LobbyParried = true
                end
                local Last_Parrys = tick()
                repeat
                    RunService.PreSimulation:Wait()
                until (tick() - Last_Parrys) >= 1 or not ACHAOTICDATA.Parry[Ball].LobbyParried
                ACHAOTICDATA.Parry[Ball].LobbyParried = false
            end
        end

        if ACHAOTICDATA.Config.AutoSpamParry.Enabled then
            for _, Ball in pairs(BallsList) do
                local Zoomies = Ball:FindFirstChild('zoomies')
                if not Zoomies then 
                    ACHAOTICDATA.Config.AutoSpamParry.Spamming = false 
                    return 
                end

                local Closest_Entity, Closest_Distance = GetClosest_Player()
                local Root = GetCharacter(ACHAOTICDATA.Player.LocalPlayer) and GetCharacter(ACHAOTICDATA.Player.LocalPlayer).PrimaryPart
                
                if not Root then 
                    ACHAOTICDATA.Config.AutoSpamParry.Spamming = false 
                    return
                end
                
                if not Closest_Entity or not Closest_Entity.PrimaryPart then 
                    ACHAOTICDATA.Config.AutoSpamParry.Spamming = false 
                    return 
                end
                
                local Raw_Ping = ACHAOTICASSETS.ServerStatsItem["Data Ping"]:GetValue()
                local Ping = Raw_Ping / 10
                local PingFactor = Ping / 500
                local BallSpeed = Zoomies.VectorVelocity.Magnitude
                
                local TargetCheck = 30.3
                if Ping <= 0 or Ping >= 130 then
                    if Ping <= 131 or Ping >= 160 then
                        if Ping <= 161 or Ping >= 225 then
                            if Ping > 226 and Ping < 500 then
                                TargetCheck = math.clamp(math.floor(math.max(BallSpeed / 4 + PingFactor, 32.5)), 32.5, 80)
                            end
                        else
                            TargetCheck = math.clamp(math.floor(math.max(BallSpeed / 4.25 + PingFactor, 29.5)), 29.5, 70)
                        end
                    else
                        TargetCheck = math.clamp(math.floor(math.max(BallSpeed / 4.65 + PingFactor, 27.25)), 27.25, 70)
                    end
                else
                    TargetCheck = math.clamp(math.floor(math.max(BallSpeed / 5 + PingFactor, 26)), 26, 70)
                end
                
                local RootPos = Root.Position
                local BallPos = Ball.Position
                local TargetPos = Closest_Entity.PrimaryPart.Position
                
                local DistToBall = (RootPos - BallPos).Magnitude
                local DistToTarget = (RootPos - TargetPos).Magnitude
                
                ACHAOTICDATA.Global.AutoSpamParryCurrentAccuracy = TargetCheck * 1.5

                local SpamVaildation = false
                if ACHAOTICDATA.Config.AutoSpamParry.DetectionMode == "Speed" then
                    SpamVaildation = ACHAOTICDATA.Global.Parries > 1
                elseif ACHAOTICDATA.Config.AutoSpamParry.DetectionMode == "Distance" then
                    SpamVaildation = true
                end
                ACHAOTICDATA.Config.AutoSpamParry.Spamming =  DistToBall <= TargetCheck * 1.5 and DistToTarget <= TargetCheck and SpamVaildation
            end
        else
            ACHAOTICDATA.Config.AutoSpamParry.Spamming = false
            ACHAOTICDATA.Global.AutoSpamParryCurrentAccuracy = 0
        end

        if ACHAOTICDATA.Config.TriggerBot.Enabled and not IsSpamming then
            for _, Ball in pairs(BallsList) do
                if not Ball then continue end

                Ball:GetAttributeChangedSignal('target'):Once(function()
                    TriggerBotParried = false
                end)

                if TriggerBotParried then continue end

                local Ball_Target = Ball:GetAttribute('target')
                local Singularity_Cape = ACHAOTICDATA.Player.LocalPlayer.Character.PrimaryPart:FindFirstChild('SingularityCape')

                if Singularity_Cape then continue end
                if ACHAOTICDATA.Config.TriggerBot.InfinityDetection and ACHAOTICDATA.Config.ParrySettings.Detections.InfinityBall.Flag then continue end

                if Ball_Target == tostring(ACHAOTICDATA.Player.LocalPlayer) then
                    if ACHAOTICDATA.Config.TriggerBot.AnimationFix then
                        PlayParry_Animation()
                    end
                    FireParry()
                    TriggerBotParried = true
                end
                local TriggerBot_Last_Parrys = tick()
                repeat
                    RunService.PreSimulation:Wait()
                until (tick() - TriggerBot_Last_Parrys) >= 1 or not TriggerBotParried
                TriggerBotParried = false
            end
        end
        if #BallsList <= 0 then
            ACHAOTICDATA.Global.AutoSpamParryCurrentAccuracy = 0
        end
    end
end

NeverZen:Track(ACHAOTICDATA.Balls.ChildRemoved:Connect(function(Child)
    if ACHAOTICDATA.Parry[Child] then
        ACHAOTICDATA.Parry[Child].TargetConn:Disconnect()
        ACHAOTICDATA.Parry[Child] = nil
    end
    if Visuals.HitEffectService.BallEffects[Child] then
        local hit = Visuals.HitEffectService.BallEffects[Child]
        if hit and hit.Parent then hit:Destroy() end
        Visuals.HitEffectService.BallEffects[Child] = nil
    end
    ACHAOTICDATA.Global.Parries = 0
    ACHAOTICDATA.Config.Animation.SpamAnimationParries = 0
    ACHAOTICDATA.Config.AutoSpamParry.Spamming = false
    UI.BallSpeed.PeakSpeed = 0
end))

NeverZen:Track(Workspace:WaitForChild("TrainingBalls").ChildRemoved:Connect(function(Child)
    if ACHAOTICDATA.Parry[Child] then
        ACHAOTICDATA.Parry[Child].TargetConn:Disconnect()
        ACHAOTICDATA.Parry[Child] = nil
    end
    if Visuals.HitEffectService.BallEffects[Child] then
        local hit = Visuals.HitEffectService.BallEffects[Child]
        if hit and hit.Parent then hit:Destroy() end
        Visuals.HitEffectService.BallEffects[Child] = nil
    end
end))

local function MakeDraggable(Recv, update, speed)
    local dragToggle = nil
    local dragStart = nil
    local startPos = nil

    local function updateInput(input)
        local delta = input.Position - dragStart
        local position = UDim2.new(startPos.X.Scale, startPos.X.Offset + delta.X, startPos.Y.Scale, startPos.Y.Offset + delta.Y)
        TweenService:Create(update, TweenInfo.new(speed), {Position = position}):Play()
    end

    Recv.InputBegan:Connect(function(input)
        if (input.UserInputType == Enum.UserInputType.MouseButton1 or input.UserInputType == Enum.UserInputType.Touch) then 
            dragToggle = true
            dragStart = input.Position
            startPos = update.Position
            input.Changed:Connect(function()
                if input.UserInputState == Enum.UserInputState.End then
                    dragToggle = false
                end
            end)
        end
    end)

    NeverZen:Track(UserInputService.InputChanged:Connect(function(input)
        if input.UserInputType == Enum.UserInputType.MouseMovement or input.UserInputType == Enum.UserInputType.Touch then
            if dragToggle then
                updateInput(input)
            end
        end
    end))
end

function Visuals.VisualiserService:Enabled(value)
    if value then
        for _, VisualPart in pairs(Visuals.VisualParts) do
            VisualPart.Transparency = 0
        end
    else
        for _, VisualPart in pairs(Visuals.VisualParts) do
            VisualPart.Transparency = 1
        end
    end
end

function Visuals.VisualiserService:SetColor(color)
    for _, Part in pairs(Visuals.VisualParts) do
        TweenService:Create(Part, TweenInfo.new(0.2), {Color = color}):Play()
    end
end

function Visuals.VisualiserService:Update(hrp, position, size)
    local visualPart = Visuals.VisualParts[hrp]
    if visualPart and not visualPart.Parent then
        visualPart = nil
        Visuals.VisualParts[hrp] = nil
    end

    if not visualPart then
        local NewPart = Instance.new("Part")
        NewPart.Name = "VisualPart"
        NewPart.Anchored = true
        NewPart.CanCollide = false
        NewPart.CastShadow = false
        NewPart.Shape = Enum.PartType.Ball
        NewPart.Transparency = Visuals.VisualisersEnabled and 0 or 1
        NewPart.Material = Enum.Material.ForceField
        NewPart.Color = Color3.fromRGB(255, 255, 255)
        NewPart.Size = Vector3.new(size, size, size)
        NewPart.Parent = Workspace

        Visuals.VisualParts[hrp] = NewPart
        visualPart = NewPart
    end

    visualPart.Position = position
    if visualPart.Parent ~= Workspace then
        visualPart.Parent = Workspace
    end

    TweenService:Create(visualPart, TweenInfo.new(0.2), {Size = Vector3.new(size, size, size)}):Play()
end

function Visuals.HitEffectService:Emit(ball, position)
    if not Visuals.HitEffectService.BallEffects[ball] then
        local HitEffect = Instance.new("Attachment")
        local Arcs = Instance.new("ParticleEmitter")

        HitEffect.Name = "HitEffect"
        HitEffect.Parent = ball
        Arcs.Enabled = false
        Arcs.RotSpeed = NumberRange.new(250)
        Arcs.VelocitySpread = -360
        Arcs.Texture = "rbxassetid://8084911316"
        Arcs.ZOffset = 1
        Arcs.LightEmission = 1
        Arcs.Rotation = NumberRange.new(-360, 360)
        Arcs.Transparency = NumberSequence.new({
            NumberSequenceKeypoint.new(0, 1, 0),
            NumberSequenceKeypoint.new(0.25, 0, 0),
            NumberSequenceKeypoint.new(0.75, 0, 0),
            NumberSequenceKeypoint.new(1, 1, 0)
        })
        Arcs.Name = "Arcs"
        Arcs.Lifetime = NumberRange.new(1)
        Arcs.Speed = NumberRange.new(math.random(1, 3))
        Arcs.SpreadAngle = Vector2.new(-360, 360)
        Arcs.Rate = 0
        Arcs.Orientation = Enum.ParticleOrientation.VelocityPerpendicular
        Arcs.Size = NumberSequence.new({
            NumberSequenceKeypoint.new(0, 10, 0),
            NumberSequenceKeypoint.new(1, 10, 0)
        })

        Arcs.Parent = HitEffect
        Visuals.HitEffectService.BallEffects[ball] = HitEffect
    end

    local BallEffect = Visuals.HitEffectService.BallEffects[ball].Arcs
    BallEffect:Emit(1)
end

function ManualSpamParryUIService:Visible(value)
    UI.SpamUI.ScreenGui.Enabled = value
end

function ManualSpamParryUIService:SetColor(value)
    if value then
        local TargetColor = NeverZen.Theme.Hightlight
        local BackgroundColorTween = TweenService:Create(UI.SpamUI.SpamButton, TweenInfo.new(0.2), {BackgroundColor3 = TargetColor})
        local StrokeColorTween = TweenService:Create(UI.SpamUI.SpamButton.UIStroke, TweenInfo.new(0.2), {Color = TargetColor})
        BackgroundColorTween:Play()
        StrokeColorTween:Play()
    else
        local TargetColor = Color3.new(152/255, 152/255, 152/255)
        local BackgroundColorTween = TweenService:Create(UI.SpamUI.SpamButton, TweenInfo.new(0.2), {BackgroundColor3 = TargetColor})
        local StrokeColorTween = TweenService:Create(UI.SpamUI.SpamButton.UIStroke, TweenInfo.new(0.2), {Color = TargetColor})
        BackgroundColorTween:Play()
        StrokeColorTween:Play()
    end
end

function TriggerBotUIService:Visible(value)
    UI.TriggerBotUI.ScreenGui.Enabled = value
end

function TriggerBotUIService:SetColor(value)
    if value then
        local TargetColor = NeverZen.Theme.Hightlight
        local BackgroundColorTween = TweenService:Create(UI.TriggerBotUI.TriggerButton, TweenInfo.new(0.2), {BackgroundColor3 = TargetColor})
        local StrokeColorTween = TweenService:Create(UI.TriggerBotUI.TriggerButton.UIStroke, TweenInfo.new(0.2), {Color = TargetColor})
        BackgroundColorTween:Play()
        StrokeColorTween:Play()
    else
        local TargetColor = Color3.new(152/255, 152/255, 152/255)
        local BackgroundColorTween = TweenService:Create(UI.TriggerBotUI.TriggerButton, TweenInfo.new(0.2), {BackgroundColor3 = TargetColor})
        local StrokeColorTween = TweenService:Create(UI.TriggerBotUI.TriggerButton.UIStroke, TweenInfo.new(0.2), {Color = TargetColor})
        BackgroundColorTween:Play()
        StrokeColorTween:Play()
    end
end

function ImmortalityUIService:Visible(value)
    if UI.ImmortalityUI.ScreenGui then
        UI.ImmortalityUI.ScreenGui.Enabled = value
    end
end

function ImmortalityUIService:SetColor(value)
    if value then
        local TargetColor = NeverZen.Theme.Hightlight
        local BackgroundColorTween = TweenService:Create(UI.ImmortalityButton, TweenInfo.new(0.2), {BackgroundColor3 = TargetColor})
        local StrokeColorTween = TweenService:Create(UI.ImmortalityButton.UIStroke, TweenInfo.new(0.2), {Color = TargetColor})
        BackgroundColorTween:Play()
        StrokeColorTween:Play()
    else
        local TargetColor = Color3.new(152/255, 152/255, 152/255)
        local BackgroundColorTween = TweenService:Create(UI.ImmortalityButton, TweenInfo.new(0.2), {BackgroundColor3 = TargetColor})
        local StrokeColorTween = TweenService:Create(UI.ImmortalityButton.UIStroke, TweenInfo.new(0.2), {Color = TargetColor})
        BackgroundColorTween:Play()
        StrokeColorTween:Play()
    end
end

function BallSpeedUIService:Visible(value)
    if UI.BallSpeed.ScreenGui then
        UI.BallSpeed.ScreenGui.Enabled = value
    end
end

function StatsUIService:Visible(value)
    if UI.StatsUI.ScreenGui then
        UI.StatsUI.ScreenGui.Enabled = value
    end
end

local System = {
    __properties = {
        __connections = {}
    }
}

local ability_esp = {
    __config = {
        gui_name = "AbilityESPGui",
        gui_size = UDim2.new(0, 200, 0, 40),
        studs_offset = Vector3.new(0, 3.2, 0),
        text_color = Color3.fromRGB(255, 255, 255),
        stroke_color = Color3.fromRGB(0, 0, 0),
        font = Enum.Font.GothamBold,
        text_size = 14,
        update_rate = 1/30
    },
    __state = {
        active = false,
        players = {},
        update_task = nil
    }
}

function ability_esp.create_billboard(player)
    local character = player.Character
    if not character or not character.Parent then 
        return nil
    end
    local humanoid = character:FindFirstChild("Humanoid")
    if not humanoid then
        return nil
    end
    local head = character:FindFirstChild("Head")
    if not head then
        return nil
    end
    local existing = head:FindFirstChild(ability_esp.__config.gui_name)
    if existing then
        existing:Destroy()
    end
    local billboard = Instance.new("BillboardGui")
    billboard.Name = ability_esp.__config.gui_name
    billboard.Adornee = head
    billboard.Size = ability_esp.__config.gui_size
    billboard.StudsOffset = ability_esp.__config.studs_offset
    billboard.AlwaysOnTop = true
    billboard.Parent = head
    local label = Instance.new("TextLabel")
    label.Size = UDim2.new(1, 0, 1, 0)
    label.BackgroundTransparency = 1
    label.TextColor3 = ability_esp.__config.text_color
    label.TextStrokeColor3 = ability_esp.__config.stroke_color
    label.TextStrokeTransparency = 0.5
    label.Font = ability_esp.__config.font
    label.TextSize = ability_esp.__config.text_size
    label.TextWrapped = true
    label.TextXAlignment = Enum.TextXAlignment.Center
    label.TextYAlignment = Enum.TextYAlignment.Center
    label.Parent = billboard
    humanoid.DisplayDistanceType = Enum.HumanoidDisplayDistanceType.None
    return label, billboard
end

function ability_esp.update_label(player, label)
    if not player or not player.Parent or not label or not label.Parent then
        return false
    end
    local character = player.Character
    if not character or not character.Parent or not character:FindFirstChild("Humanoid") then
        return false
    end
    if ability_esp.__state.active then
        label.Visible = true
        local ability_name = player:GetAttribute("EquippedAbility")
        label.Text = ability_name and (player.DisplayName .. "  [" .. ability_name .. "]") or player.DisplayName
    else
        label.Visible = false
    end
    return true
end

function ability_esp.setup_character(player)
    if not ability_esp.__state.active then
        return
    end
    task.wait(0.1)
    local character = player.Character
    if not character or not character.Parent or not character:FindFirstChild("Humanoid") then
        return
    end
    local label, billboard = ability_esp.create_billboard(player)
    if not label then
        return
    end
    if not ability_esp.__state.players[player] then
        ability_esp.__state.players[player] = {}
    end
    ability_esp.__state.players[player].label = label
    ability_esp.__state.players[player].billboard = billboard
    ability_esp.__state.players[player].character = character
    local char_connection = character.AncestryChanged:Connect(function()
        if not character.Parent then
            if ability_esp.__state.players[player] then
                if ability_esp.__state.players[player].billboard then
                    ability_esp.__state.players[player].billboard:Destroy()
                end
                ability_esp.__state.players[player].label = nil
                ability_esp.__state.players[player].billboard = nil
                ability_esp.__state.players[player].character = nil
            end
        end
    end)
    if not System.__properties.__connections then System.__properties.__connections = {} end
    if not System.__properties.__connections.ability_esp then System.__properties.__connections.ability_esp = {} end
    if not System.__properties.__connections.ability_esp[player] then
        System.__properties.__connections.ability_esp[player] = {}
    end
    System.__properties.__connections.ability_esp[player].char_removing = char_connection
end

function ability_esp.add_player(player)
    if player == ACHAOTICDATA.Player.LocalPlayer then
        return
    end
    if ability_esp.__state.players[player] then
        ability_esp.remove_player(player)
    end
    if not System.__properties.__connections then System.__properties.__connections = {} end
    if not System.__properties.__connections.ability_esp then System.__properties.__connections.ability_esp = {} end
    if not System.__properties.__connections.ability_esp[player] then
        System.__properties.__connections.ability_esp[player] = {}
    end
    local char_added_connection = player.CharacterAdded:Connect(function()
        ability_esp.setup_character(player)
    end)
    System.__properties.__connections.ability_esp[player].char_added = char_added_connection
    if player.Character then
        task.spawn(function()
            ability_esp.setup_character(player)
        end)
    end
end

function ability_esp.remove_player(player)
    if System.__properties.__connections and System.__properties.__connections.ability_esp and System.__properties.__connections.ability_esp[player] then
        for _, connection in pairs(System.__properties.__connections.ability_esp[player]) do
            if connection and connection.Connected then
                connection:Disconnect()
            end
        end
        System.__properties.__connections.ability_esp[player] = nil
    end
    local player_data = ability_esp.__state.players[player]
    if player_data then
        if player_data.billboard then
            player_data.billboard:Destroy()
        end
        ability_esp.__state.players[player] = nil
    end
    local character = player.Character
    if not character or not character.Parent then 
        return nil
    end
    local humanoid = character:FindFirstChild("Humanoid")
    if not humanoid then
        return nil
    end

    humanoid.DisplayDistanceType = Enum.HumanoidDisplayDistanceType.Viewer
end

function ability_esp.update_loop()
    while ability_esp.__state.active do
        task.wait(ability_esp.__config.update_rate)
        local players_to_remove = {}
        for player, player_data in pairs(ability_esp.__state.players) do
            if not player or not player.Parent then
                table.insert(players_to_remove, player)
                continue
            end
            local character = player.Character
            if not character or not character.Parent or not character:FindFirstChild("Humanoid") then
                if player_data.billboard then
                    player_data.billboard:Destroy()
                    player_data.billboard = nil
                    player_data.label = nil
                end
                continue
            end
            if not player_data.billboard or not player_data.label then
                local label, billboard = ability_esp.create_billboard(player)
                if label then
                    player_data.label = label
                    player_data.billboard = billboard
                    player_data.character = character
                end
            end
            if player_data.label then
                local success = ability_esp.update_label(player, player_data.label)
                if not success then
                    local label, billboard = ability_esp.create_billboard(player)
                    if label then
                        player_data.label = label
                        player_data.billboard = billboard
                        player_data.character = character
                    end
                end
            end
        end
        for _, player in ipairs(players_to_remove) do
            if ability_esp.__state.players[player] then
                if ability_esp.__state.players[player].billboard then
                    ability_esp.__state.players[player].billboard:Destroy()
                end
                ability_esp.__state.players[player] = nil
            end
        end
    end
end

function ability_esp.start()
    if ability_esp.__state.active then
        return
    end
    ability_esp.__state.active = true
    getgenv().AbilityESP = true
    for _, player in pairs(Players:GetPlayers()) do
        if player ~= ACHAOTICDATA.Player.LocalPlayer then
            ability_esp.add_player(player)
        end
    end
    if not System.__properties.__connections then System.__properties.__connections = {} end
    System.__properties.__connections.player_added = Players.PlayerAdded:Connect(function(player)
        if ability_esp.__state.active and player ~= ACHAOTICDATA.Player.LocalPlayer then
            task.wait(1)
            ability_esp.add_player(player)
        end
    end)
    ability_esp.__state.update_task = task.spawn(function()
        ability_esp.update_loop()
    end)
end

function ability_esp.stop()
    if not ability_esp.__state.active then
        return
    end
    ability_esp.__state.active = false
    getgenv().AbilityESP = false
    if ability_esp.__state.update_task then
        task.cancel(ability_esp.__state.update_task)
        ability_esp.__state.update_task = nil
    end
    if System.__properties.__connections then
        for player, connections in pairs(System.__properties.__connections.ability_esp or {}) do
            if type(connections) == "table" then
                for _, connection in pairs(connections) do
                    if connection and connection.Connected then
                        connection:Disconnect()
                    end
                end
            elseif connections and connections.Connected then
                connections:Disconnect()
            end
        end
        System.__properties.__connections.ability_esp = nil
    end
    for player in pairs(ability_esp.__state.players) do
        ability_esp.remove_player(player)
    end
end

function ability_esp.toggle(value)
    if value then
        ability_esp.start()
    else
        ability_esp.stop()
    end
end

local GROUP_ID = 12836673
local MIN_RANK = 10
local modActionMode = "Notification"
local modDetectionEnabled = true
local detectedMods = {}
local modMonitorConnection = nil

local function getPlayerRank(player)
    local success, rank = pcall(function()
        return player:GetRankInGroup(GROUP_ID)
    end)
    if success then
        return rank
    else
        return 0
    end
end

local function isModerator(player)
    if player == ACHAOTICDATA.Player.LocalPlayer then return false end
    local rank = getPlayerRank(player)
    return rank >= MIN_RANK
end

local function kickSelf(player)
    local title = "Achaotic - Moderator Detected"
    local content = "A moderator has joined your server. You have been disconnected to avoid ban."

    task.spawn(function()
        pcall(function()
            CoreGui:WaitForChild("RobloxPromptGui", 10):WaitForChild("promptOverlay",10):WaitForChild("ErrorPrompt",10):WaitForChild("TitleFrame",10):WaitForChild("ErrorTitle", 10).Text = title
            CoreGui:WaitForChild("RobloxPromptGui", 10):WaitForChild("promptOverlay", 10):WaitForChild("ErrorPrompt",10):WaitForChild("MessageArea",10):WaitForChild("ErrorFrame",10):WaitForChild("ErrorMessage",10).Text = content
        end)
    end)

    ACHAOTICDATA.Player.LocalPlayer:Kick("Disconnected by Achaotic, Content was loading")
end

local function checkModPlayer(player)
    if player ~= ACHAOTICDATA.Player.LocalPlayer and not detectedMods[player.UserId] then
        if isModerator(player) then
            detectedMods[player.UserId] = true
            if modActionMode == "Notification" then
                NZNotification.new('BB Achaotic', 'a Moderator has joined your server.', 60)
            elseif modActionMode == "Kick" then
                kickSelf(player)
            end
        end
    end
end

LoadingGUI.Content.Text = "Initializing UI."

do
    UI.Window:AddLabel('General')

    local CombatTab = UI.Window:AddTab({
        Name = "Combat",
        Icon = "swords"
    })

    local VisualTab = UI.Window:AddTab({
        Name = "Visuals",
        Icon = "box"
    })

    local AutoParrySection = CombatTab:AddSection({
        Name = "Auto Parry",
        Position = "left"
    })

    local LobbyAutoParrySection = CombatTab:AddSection({
        Name = "Lobby Auto Parry",
        Position = "left"
    })

    local AutoSpamParrySection = CombatTab:AddSection({
        Name = "Auto Spam Parry [BETA]",
        Position = "right"
    })

    local ManualSpamParrySection = CombatTab:AddSection({
        Name = "Manual Spam Parry",
        Position = "right"
    })

    local TriggerBotSection = CombatTab:AddSection({
        Name = "Trigger Bot",
        Position = "right"
    })

    do
        UI.AutoParryToggle = AutoParrySection:AddToggle({
            Name = 'Enabled',
            Flag = "AutoParry_Enabled",
            Default = ACHAOTICDATA.Config.AutoParry.Enabled,
            Callback = function(value)
                ACHAOTICDATA.Config.AutoParry.Enabled = value
            end,
        })

        AutoParrySection:AddSlider({
            Name = "Accuracy",
            Flag = "AutoParry_Accuracy",
            Min = 0,
            Max = 100,
            Increment = 1,
            Default = ACHAOTICDATA.Config.ParrySettings.AutoParryAccuracy,
            Type = "%",
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.SpeedDivisorMultiplier = 0.7 + (value - 0.8) * (0.35 / 99)
            end,
        })

        AutoParrySection:AddToggle({
            Name = 'Auto Accuracy',
            Flag = "AutoParry_AutoAccuracy",
            Default = ACHAOTICDATA.Config.ParrySettings.AutoParryAutoAccuracy,
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.AutoParryAutoAccuracy = value
            end,
        })

        AutoParrySection:AddToggle({
            Name = 'Cooldown Protection',
            Flag = "AutoParry_CooldownProtection",
            Default = ACHAOTICDATA.Config.ParrySettings.AutoParryCooldownProtectionEnabled,
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.AutoParryCooldownProtectionEnabled = value
            end,
        })

        AutoParrySection:AddKeybind({
            Name = "Keybind",
            Flag = "AutoParry_Keybind",
            Default = ACHAOTICDATA.Config.AutoParry.Keybind,
            Callback = function(key)
                ACHAOTICDATA.Config.AutoParry.Keybind = key
            end,
        })

        AutoParrySection:AddToggle({
            Name = 'Animation Fix',
            Flag = "AutoParry_AnimationFix",
            Default = ACHAOTICDATA.Config.AutoParry.AnimationFix,
            Callback = function(value)
                ACHAOTICDATA.Config.AutoParry.AnimationFix = value
            end,
        })

        AutoParrySection:AddDivider({
            Color = Color3.fromRGB(50, 50, 50),
            Height = 1
        })

        AutoParrySection:AddToggle({
            Name = 'Anti Curve',
            Flag = "AutoParry_AntiCurve",
            Default = ACHAOTICDATA.Config.AutoParry.AntiCurveEnabled,
            Callback = function(value)
                ACHAOTICDATA.Config.AutoParry.AntiCurveEnabled = value
            end,
        })

        AutoParrySection:AddDivider({
            Color = Color3.fromRGB(50, 50, 50),
            Height = 1
        })

        AutoParrySection:AddToggle({
            Name = 'Infinity Detection',
            Flag = "AutoParry_InfinityDetection",
            Default = ACHAOTICDATA.Config.ParrySettings.Detections.InfinityBall.Enabled,
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.Detections.InfinityBall.Enabled = value
            end,
        })

        AutoParrySection:AddToggle({
            Name = 'Death Slash Detection',
            Flag = "AutoParry_DeathSlashDetection",
            Default = ACHAOTICDATA.Config.ParrySettings.Detections.DeathSlashBall.Enabled,
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.Detections.DeathSlashBall.Enabled = value
            end,
        })

        AutoParrySection:AddToggle({
            Name = 'Time Hole Detection',
            Flag = "AutoParry_TimeHoleDetection",
            Default = ACHAOTICDATA.Config.ParrySettings.Detections.TimeHole.Enabled,
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.Detections.TimeHole.Enabled = value
            end,
        })

        AutoParrySection:AddDivider({
            Color = Color3.fromRGB(50, 50, 50),
            Height = 1
        })

        AutoParrySection:AddToggle({
            Name = 'Slashes of Fury Detection',
            Flag = "AutoParry_SlashesOfFuryDetection",
            Default = ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Enabled,
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Enabled = value
            end,
        })

        AutoParrySection:AddSlider({
            Name = "Count",
            Flag = "AutoParry_SlashesOfFuryCount",
            Min = 1,
            Max = 36,
            Increment = 1,
            Default = ACHAOTICDATA.Config.ParrySettings.SlashesofFuryDetectionMaxParryCount,
            Type = "",
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.SlashesofFuryDetectionMaxParryCount = value
            end,
        })

        AutoParrySection:AddSlider({
            Name = "Delay",
            Flag = "AutoParry_SlashesOfFuryDelay",
            Min = 0,
            Max = 1,
            Increment = 0.1,
            Default = ACHAOTICDATA.Config.ParrySettings.SlashesofFuryDetectionParryDelay,
            Type = "",
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.SlashesofFuryDetectionParryDelay = value
            end,
        })
    end

    do
        LobbyAutoParrySection:AddToggle({
            Name = 'Enabled',
            Flag = "LobbyAutoParry_Enabled",
            Default = ACHAOTICDATA.Config.LobbyAutoParry.Enabled,
            Callback = function(value)
                ACHAOTICDATA.Config.LobbyAutoParry.Enabled = value
            end,
        })

        LobbyAutoParrySection:AddSlider({
            Name = "Accuracy",
            Flag = "LobbyAutoParry_Accuracy",
            Min = 0,
            Max = 100,
            Increment = 1,
            Default = ACHAOTICDATA.Config.ParrySettings.LobbyAutoParryAccuracy,
            Type = "%",
            Callback = function(value)
                ACHAOTICDATA.Config.ParrySettings.LobbySpeedDivisorMultiplier = 0.7 + (value - 0.8) * (0.35 / 99)
            end,
        })

        LobbyAutoParrySection:AddToggle({
            Name = 'Anti Curve',
            Flag = "LobbyAutoParry_AntiCurve",
            Default = ACHAOTICDATA.Config.LobbyAutoParry.AntiCurveEnabled,
            Callback = function(value)
                ACHAOTICDATA.Config.LobbyAutoParry.AntiCurveEnabled = value
            end,
        })

        LobbyAutoParrySection:AddToggle({
            Name = 'Animation Fix',
            Flag = "LobbyAutoParry_AnimationFix",
            Default = ACHAOTICDATA.Config.LobbyAutoParry.AnimationFix,
            Callback = function(value)
                ACHAOTICDATA.Config.LobbyAutoParry.AnimationFix = value
            end,
        })
    end
    
    do
        AutoSpamParrySection:AddToggle({
            Name = 'Enabled',
            Flag = "AutoSpamParry_Enabled",
            Default = ACHAOTICDATA.Config.AutoSpamParry.Enabled,
            Callback = function(value)
                ACHAOTICDATA.Config.AutoSpamParry.Enabled = value
            end,
        })

        AutoSpamParrySection:AddDropdown({
            Name = "Detection Mode",
            Flag = "AutoSpamParry_DetectionMode",
            Default = ACHAOTICDATA.Config.AutoSpamParry.DetectionMode,
            Values = {"Distance", "Speed"},
            Callback = function(value)
                ACHAOTICDATA.Config.AutoSpamParry.DetectionMode = value
            end,
        })
        
        AutoSpamParrySection:AddToggle({
            Name = 'Animation Fix',
            Flag = "AutoSpamParry_AnimationFix",
            Default = ACHAOTICDATA.Config.AutoSpamParry.AnimationFix,
            Callback = function(value)
                ACHAOTICDATA.Config.AutoSpamParry.AnimationFix = value
            end,
        })
    end 
    
    do
        UI.ManualSpamParryToggle = ManualSpamParrySection:AddToggle({
            Name = 'Active',
            Flag = "ManualSpamParry_Active",
            Default = ACHAOTICDATA.Config.ManualSpamParry.Spamming,
            Callback = function(value)
                ACHAOTICDATA.Config.ManualSpamParry.Spamming = value
                ManualSpamParryUIService:SetColor(value)
            end,
        })

        ManualSpamParrySection:AddToggle({
            Name = 'UI',
            Flag = "ManualSpamParry_UI",
            Default = ACHAOTICDATA.Config.ManualSpamParry.UI,
            Callback = function(value)
                ACHAOTICDATA.Config.ManualSpamParry.UI = value
                ManualSpamParryUIService:Visible(value)
            end,
        })

        ManualSpamParrySection:AddKeybind({
            Name = "Keybind",
            Flag = "ManualSpamParry_Keybind",
            Default = ACHAOTICDATA.Config.ManualSpamParry.Keybind,
            Callback = function(key)
                ACHAOTICDATA.Config.ManualSpamParry.Keybind = key
            end,
        })

        ManualSpamParrySection:AddToggle({
            Name = 'Animation Fix',
            Flag = "ManualSpamParry_AnimationFix",
            Default = ACHAOTICDATA.Config.ManualSpamParry.AnimationFix,
            Callback = function(value)
                ACHAOTICDATA.Config.ManualSpamParry.AnimationFix = value
            end,
        })
    end

    do
        UI.TriggerBotToggle = TriggerBotSection:AddToggle({
            Name = 'Active',
            Flag = "TriggerBot_Enabled",
            Default = ACHAOTICDATA.Config.TriggerBot.Enabled,
            Callback = function(value)
                ACHAOTICDATA.Config.TriggerBot.Enabled = value
                TriggerBotUIService:SetColor(value)
            end,
        })

        TriggerBotSection:AddToggle({
            Name = 'UI',
            Flag = "TriggerBot_UI",
            Default = ACHAOTICDATA.Config.TriggerBot.UI,
            Callback = function(value)
                ACHAOTICDATA.Config.TriggerBot.UI = value
                TriggerBotUIService:Visible(value)
            end,
        })

        TriggerBotSection:AddKeybind({
            Name = "Keybind",
            Flag = "TriggerBot_Keybind",
            Default = ACHAOTICDATA.Config.TriggerBot.Keybind,
            Callback = function(key)
                ACHAOTICDATA.Config.TriggerBot.Keybind = key
            end,
        })

        TriggerBotSection:AddToggle({
            Name = 'Animation Fix',
            Flag = "TriggerBot_AnimationFix",
            Default = ACHAOTICDATA.Config.TriggerBot.AnimationFix,
            Callback = function(value)
                ACHAOTICDATA.Config.TriggerBot.AnimationFix = value
            end,
        })

        TriggerBotSection:AddDivider({
            Color = Color3.fromRGB(50, 50, 50),
            Height = 1
        })

        TriggerBotSection:AddToggle({
            Name = 'Infinity Detection',
            Flag = "TriggerBot_InfinityDetection",
            Default = ACHAOTICDATA.Config.TriggerBot.InfinityDetection,
            Callback = function(value)
                ACHAOTICDATA.Config.TriggerBot.InfinityDetection = value
            end,
        })
    end

    local VisualiserSection = VisualTab:AddSection({
        Name = "Visualiser",
        Position = "left"
    })

    VisualiserSection:AddToggle({
        Name = 'Enabled',
        Flag = "Visualiser_Enabled",
        Default = Visuals.VisualisersEnabled,
        Callback = function(value)
            Visuals.VisualisersEnabled = value
            Visuals.VisualiserService:Enabled(value)
        end,
    })

    local EffectSection = VisualTab:AddSection({
        Name = "Effects",
        Position = "right"
    })

    EffectSection:AddToggle({
        Name = 'Hit Effect',
        Flag = "Effects_HitEffect",
        Default = Visuals.HitEffectEnabled,
        Callback = function(value)
            Visuals.HitEffectEnabled = value
        end,
    })

    local AbilityESPSection = VisualTab:AddSection({
        Name = "Ability ESP",
        Position = "right"
    })

    AbilityESPSection:AddToggle({
        Name = "Enabled",
        Flag = "AbilityESP_Enabled",
        Default = ability_esp.__state.active,
        Callback = function(value)
            ability_esp.toggle(value)
        end,
    })

    UI.Window:AddLabel('Miscellaneous')

    local ExclusiveTab = UI.Window:AddTab({
        Name = "Exclusive",
        Icon = "cpu"
    })

    local AnimationDisablerSection = ExclusiveTab:AddSection({
        Name = "Animation Disabler",
        Position = "left"
    })

    AnimationDisablerSection:AddToggle({
        Name = 'Disable Parry Animation',
        Flag = "AnimDisabler_Parry",
        Default = false,
        Callback = function(value)
            for _, v in pairs(ACHAOTICASSETS.SwordAPI.Collection:GetDescendants()) do
                if v.Name == "SuccessParry" then
                    v:SetAttribute("SuccessParry", not value)
                end
            end
        end,
    })

    AnimationDisablerSection:AddToggle({
        Name = 'Disable Grab Animation',
        Flag = "AnimDisabler_Grab",
        Default = false,
        Callback = function(value)
            for _, v in pairs(ACHAOTICASSETS.SwordAPI.Collection:GetDescendants()) do
                if v.Name == "GrabParry" then
                    v:SetAttribute("GrabParry", not value)
                end
            end
        end,
    })

    local ImmortalitySection = ExclusiveTab:AddSection({
        Name = "Immortality",
        Position = "left"
    })

    UI.ImmortalityToggle = ImmortalitySection:AddToggle({
        Name = 'Enabled',
        Flag = "Immortality_Enabled",
        Default = Immortality.Enabled,
        Callback = function(value)
            Immortality.Enabled = value
            ImmortalityUIService:SetColor(value)
        end,
    })

    ImmortalitySection:AddToggle({
        Name = 'Speed Bypass',
        Flag = "Immortality_SpeedBypass",
        Default = Immortality.SpeedBypassEnabled,
        Callback = function(value)
            Immortality.SpeedBypassEnabled = value
        end,
    })

    ImmortalitySection:AddToggle({
        Name = 'UI',
        Flag = "Immortality_UI",
        Default = Immortality.UI,
        Callback = function(value)
            Immortality.UI = value
            ImmortalityUIService:Visible(value)
        end,
    })

    ImmortalitySection:AddSlider({
        Name = "Angle",
        Flag = "Immortality_Angle",
        Min = 0,
        Max = 100,
        Increment = 1,
        Default = Immortality.Angle,
        Type = " degrees",
        Callback = function(value)
            Immortality.Angle = value
        end,
    })

    ImmortalitySection:AddSlider({
        Name = "Height",
        Flag = "Immortality_Height",
        Min = 0,
        Max = 270,
        Increment = 1,
        Default = Immortality.Height,
        Type = " studs",
        Callback = function(value)
            Immortality.Height = value
        end,
    })

    ImmortalitySection:AddSlider({
        Name = "Depth",
        Flag = "Immortality_Depth",
        Min = 0,
        Max = 8,
        Increment = 1,
        Default = -Immortality.Depth,
        Type = " studs",
        Callback = function(value)
            Immortality.Depth = -value
        end,
    })

    ImmortalitySection:AddSlider({
        Name = "Radius",
        Flag = "Immortality_Radius",
        Min = 10,
        Max = 100,
        Increment = 1,
        Default = Immortality.SquareRadius,
        Type = " studs",
        Callback = function(value)
            Immortality.SquareRadius = value
        end,
    })

    local OpitimizationSection = ExclusiveTab:AddSection({
        Name = "Optimization",
        Position = "left"
    })

    OpitimizationSection:AddToggle({
        Name = 'No Render',
        Flag = "Optimization_NoRender",
        Default = Optimization.NoRenderEnabled,
        Callback = function(value)
            Optimization.NoRenderEnabled = value
        end,
    })

    OpitimizationSection:AddToggle({
        Name = 'Hide Server Rendering',
        Flag = "Optimization_HideServerRendering",
        Default = Optimization.HideServerRendering,
        Callback = function(value)
            Optimization.HideServerRendering = value
        end,
    })

    local StatsSection = ExclusiveTab:AddSection({
        Name = "Stats",
        Position = "right"
    })

    StatsSection:AddToggle({
        Name = 'Ball Speed',
        Flag = "Stats_BallSpeed",
        Default = ACHAOTICDATA.Config.BallSpeed.Enabled,
        Callback = function(value)
            ACHAOTICDATA.Config.BallSpeed.Enabled = value
            BallSpeedUIService:Visible(value)
        end,
    })

    StatsSection:AddToggle({
        Name = 'Client Stats',
        Flag = "Stats_ClientStats",
        Default = ACHAOTICDATA.Config.ClientStats.Enabled,
        Callback = function(value)
            ACHAOTICDATA.Config.ClientStats.Enabled = value
            StatsUIService:Visible(value)
        end,
    })

    local skinChangerSection = ExclusiveTab:AddSection({
        Name = "Skin Changer [BETA]",
        Position = "right"
    })

    skinChangerSection:AddToggle({
        Name = 'Enabled',
        Flag = "SkinChanger_Enabled",
        Default = SkinChanger.Enabled,
        Callback = function(value)
            SkinChanger.Enabled = value
            if SkinChanger.Enabled then
                SkinChanger.System.functions.updateSword(SkinChanger.Targets.SwordModel.ModelName)
            end
        end,
    })

    skinChangerSection:AddDivider({
        Color = Color3.fromRGB(50, 50, 50),
        Height = 2
    })

    skinChangerSection:AddToggle({
        Name = 'Change Model',
        Flag = "SkinChanger_ChangeModel",
        Default = SkinChanger.Targets.SwordModel.Enabled,
        Callback = function(value)
            SkinChanger.Targets.SwordModel.Enabled = value
            if SkinChanger.Enabled then
                SkinChanger.System.functions.updateSword(SkinChanger.Targets.SwordModel.ModelName)
            end
        end,
    })

    skinChangerSection:AddInput({
        Name = "Model",
        Flag = "SkinChanger_ModelName",
        Default = "",
        Callback = function(value)
            SkinChanger.Targets.SwordModel.ModelName = value
            if SkinChanger.Enabled and SkinChanger.Targets.SwordModel.Enabled then
                SkinChanger.System.functions.updateSword(SkinChanger.Targets.SwordModel.ModelName)
            end
        end,
    })

    skinChangerSection:AddDivider({
        Color = Color3.fromRGB(50, 50, 50),
        Height = 1
    })

    skinChangerSection:AddToggle({
        Name = 'Change Animations',
        Flag = "SkinChanger_ChangeAnimation",
        Default = SkinChanger.Targets.SwordAnimation.Enabled,
        Callback = function(value)
            SkinChanger.Targets.SwordAnimation.Enabled = value
            if SkinChanger.Enabled then
                SkinChanger.System.functions.updateSword(SkinChanger.Targets.SwordModel.ModelName)
            end
        end,
    })

    skinChangerSection:AddInput({
        Name = "Animation",
        Flag = "SkinChanger_AnimationName",
        Default = "",
        Callback = function(value)
            SkinChanger.Targets.SwordAnimation.AnimationName = value
            if SkinChanger.Enabled and SkinChanger.Targets.SwordAnimation.Enabled then
                SkinChanger.System.functions.updateSword(SkinChanger.Targets.SwordModel.ModelName)
            end
        end,
    })

    skinChangerSection:AddDivider({
        Color = Color3.fromRGB(50, 50, 50),
        Height = 1
    })

    skinChangerSection:AddToggle({
        Name = 'Change FX',
        Flag = "SkinChanger_ChangeFX",
        Default = SkinChanger.Targets.SwordFX.Enabled,
        Callback = function(value)
            SkinChanger.Targets.SwordFX.Enabled = value
        end,
    })

    skinChangerSection:AddInput({
        Name = "FX",
        Flag = "SkinChanger_FXName",
        Default = "",
        Callback = function(value)
            SkinChanger.Targets.SwordFX.FXName = value
            if SkinChanger.Enabled and SkinChanger.Targets.SwordFX.Enabled then
                SkinChanger.System.functions.updateSword(SkinChanger.Targets.SwordModel.ModelName)
            end
        end,
    })

    skinChangerSection:AddDivider({
        Color = Color3.fromRGB(50, 50, 50),
        Height = 2
    })

    skinChangerSection:AddButton({
        Name = "Refresh Skin",
        Callback = function()
            if SkinChanger.Enabled then
                SkinChanger.System.functions.updateSword(SkinChanger.Targets.SwordModel.ModelName)
            end
        end,
    })

    local SettingsTab = UI.Window:AddTab({
        Name = "Settings",
        Icon = "settings"
    })

    local SpammingSection = SettingsTab:AddSection({
        Name = "Spamming",
        Position = "left"
    })

    UI.SpamLoopRPSLabel = SpammingSection:AddLabel("Loop RPS: 0")
    UI.SpamAccumulatorLabel = SpammingSection:AddLabel("Accumulator: 0")
    
    SpammingSection:AddDivider({
        Color = Color3.fromRGB(50, 50, 50),
        Height = 1
    })

    SpammingSection:AddSlider({
        Name = "Target RPS",
        Flag = "Spamming_TargetRPS",
        Min = 60,
        Max = 640,
        Increment = 1,
        Default = ACHAOTICDATA.Config.ParrySettings.SpammingRPS,
        Type = " rps",
        Callback = function(value)
            ACHAOTICDATA.Config.ParrySettings.SpammingRPS = value
        end,
    })

    SpammingSection:AddButton({
        Name = "Reset Accumulator",
        Callback = function()
            ResetAccumulator()
        end,
    })

    local ParrySystemSection = SettingsTab:AddSection({
        Name = "Parry System",
        Position = "right"
    })

    ParrySystemSection:AddDropdown({
        Name = "Method",
        Flag = "ParrySystem_Method",
        Default = ACHAOTICDATA.Config.ParrySettings.ParryMethod,
        Values = {"Blatant"},
        Callback = function(value)
            ACHAOTICDATA.Config.ParrySettings.ParryMethod = value
        end,
    })

    ParrySystemSection:AddDivider({
        Color = Color3.fromRGB(50, 50, 50),
        Height = 2
    })

    ParrySystemSection:AddDropdown({
        Name = "Curve Direction",
        Flag = "ParrySystem_CurveDirection",
        Default = ACHAOTICDATA.Config.ParrySettings.ParryCurveDirection,
        Values = {"Camera", "Straight", "Up", "Down", "Left", "Right", "Backward", "Accelerate", "Decelerate", "Random"},
        Callback = function(value)
            ACHAOTICDATA.Config.ParrySettings.ParryCurveDirection = value
        end,
    })

    local MaintenceSection = SettingsTab:AddSection({
        Name = "Maintenance",
        Position = "right"
    })

    MaintenceSection:AddButton({
        Name = "Clear Cache",
        Callback = function()
            ClearCache()
        end,
    })    
    
    local UnloadPromptActive = false
    MaintenceSection:AddButton({
        Name = "Unload",
        Callback = function()
            if not UnloadPromptActive then
                UnloadPromptActive = true
                NeverZen.WindowSignal:Dialog({
                    Title = "Unload",
                    Description = "This will unload the script. Continue?",
                    Buttons = {
                        {
                            Name = "Cancel",
                            Callback = function()
                                UnloadPromptActive = false
                            end,
                        },
                        {
                            Name = "Unload",
                            Callback = function()
                                UnloadACHT()
                                UnloadPromptActive = false
                            end,
                        },
                    },
                })
            end
        end,
    })

    local ProtectionSection = SettingsTab:AddSection({
        Name = "Protection",
        Position = "left"
    })

    ProtectionSection:AddToggle({
        Name = "Mod Detection",
        Flag = "Protection_ModDetection",
        Default = modDetectionEnabled,
        Callback = function(value)
            modDetectionEnabled = value
            if value then
                for _, player in pairs(Players:GetPlayers()) do
                    checkModPlayer(player)
                end
                if modMonitorConnection then
                    modMonitorConnection:Disconnect()
                end
                modMonitorConnection = Players.PlayerAdded:Connect(checkModPlayer)
            else
                if modMonitorConnection then
                    modMonitorConnection:Disconnect()
                    modMonitorConnection = nil
                end
                detectedMods = {}
            end
        end,
    })

    ProtectionSection:AddDropdown({
        Name = "Action Mode",
        Flag = "Protection_ActionMode",
        Values = {"Notification", "Kick"},
        Default = modActionMode,
        Callback = function(value)
            modActionMode = value
        end,
    })

    ProtectionSection:AddDivider({
        Color = Color3.fromRGB(50, 50, 50),
        Height = 1
    })

    ProtectionSection:AddToggle({
        Name = 'Lobby Detection',
        Flag = "Protection_LobbyDetection",
        Default = ACHAOTICDATA.Config.ParrySettings.SafeMode,
        Callback = function(value)
            ACHAOTICDATA.Config.ParrySettings.SafeMode = value
        end,
    })

    local UISection = SettingsTab:AddSection({
        Name = "UI",
        Position = "left"
    })

    UISection:AddKeybind({
        Name = "Minimize Keybind",
        Flag = "UI_MinimizeKeybind",
        Default = Enum.KeyCode.LeftControl,
        Callback = function(key)
            NeverZen.WindowSignal.Config.Keybind = key
        end,
    })

    local ConfigSection = SettingsTab:AddSection({
        Name = "Config",
        Position = "right"
    })

    local ConfigNameInput = ConfigSection:AddInput({
        Name = "Name",
        Default = "",
        Placeholder = "config name",
        Callback = function(value) end,
    })

    local ConfigDropdown = ConfigSection:AddDropdown({
        Name = "Configs",
        Default = NeverZen:GetConfigs()[1],
        Values = NeverZen:GetConfigs(),
        Callback = function(value)
            ConfigNameInput:SetValue(value)
        end,
    })

    ConfigSection:AddButton({
        Name = "Save",
        Callback = function()
            local name = ConfigNameInput:GetValue()
            if name ~= "" then
                NeverZen:SaveConfig(name)
                ConfigDropdown:SetValues(NeverZen:GetConfigs())
            end
        end,
    })

    ConfigSection:AddButton({
        Name = "Load",
        Callback = function()
            local name = ConfigNameInput:GetValue()
            if name ~= "" then
                NeverZen:LoadConfig(name)
            end
        end,
    })

    ConfigSection:AddButton({
        Name = "Delete",
        Callback = function()
            local name = ConfigNameInput:GetValue()
            if name ~= "" then
                NeverZen:DeleteConfig(name)
                ConfigDropdown:SetValues(NeverZen:GetConfigs())
            end
        end,
    })

    ConfigSection:AddButton({
        Name = "Set Autoload",
        Callback = function()
            local name = ConfigNameInput:GetValue()
            if name ~= "" then
                NeverZen:SetAutoload(name)
            end
        end,
    })
end

do
    UI.SpamUI.ScreenGui = Instance.new("ScreenGui")
    UI.SpamUI.ScreenGui.Name = "ScreenGui"
    UI.SpamUI.ScreenGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
    UI.SpamUI.ScreenGui.ResetOnSpawn = false
    UI.SpamUI.ScreenGui.IgnoreGuiInset = true
    UI.SpamUI.ScreenGui.Parent = CoreGui

    NeverZen.ProtectGui(UI.SpamUI.ScreenGui)

    UI.SpamUI.Handler = Instance.new("CanvasGroup")
    UI.SpamUI.Handler.Name = "Handler"
    UI.SpamUI.Handler.Position = UDim2.new(0.5, 0, 0.5, 0)
    UI.SpamUI.Handler.Size = UDim2.new(0, 140, 0, 80)
    UI.SpamUI.Handler.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.SpamUI.Handler.BackgroundTransparency = 1
    UI.SpamUI.Handler.BorderSizePixel = 0
    UI.SpamUI.Handler.BorderColor3 = Color3.new(0, 0, 0)
    UI.SpamUI.Handler.AnchorPoint = Vector2.new(0.5, 0.5)
    UI.SpamUI.Handler.Transparency = 1
    UI.SpamUI.Handler.ClipsDescendants = true
    UI.SpamUI.Handler.Active = true
    UI.SpamUI.Handler.Parent = UI.SpamUI.ScreenGui

    local UICorner = Instance.new("UICorner")
    UICorner.Name = "UICorner"
    UICorner.CornerRadius = UDim.new(0, 4)
    UICorner.Parent = UI.SpamUI.Handler

    local ButtonFrame = Instance.new("Frame")
    ButtonFrame.Name = "ButtonFrame"
    ButtonFrame.Position = UDim2.new(0.5, 0, 0.5, 0)
    ButtonFrame.Size = UDim2.new(1, 0, 1, 0)
    ButtonFrame.BackgroundColor3 = Color3.new(0.0470588, 0.0470588, 0.0470588)
    ButtonFrame.BackgroundTransparency = 0.1
    ButtonFrame.BorderSizePixel = 0
    ButtonFrame.BorderColor3 = Color3.new(0, 0, 0)
    ButtonFrame.AnchorPoint = Vector2.new(0.5, 0.5)
    ButtonFrame.Transparency = 0.1
    ButtonFrame.Parent = UI.SpamUI.Handler

    UI.SpamUI.SpamButton = Instance.new("TextButton")
    UI.SpamUI.SpamButton.Name = "SpamButton"
    UI.SpamUI.SpamButton.Position = UDim2.new(0.5, 0, 0.5, 0)
    UI.SpamUI.SpamButton.Size = UDim2.new(1, -15, 1, -15)
    UI.SpamUI.SpamButton.BackgroundColor3 = Color3.new(152/255, 152/255, 152/255)
    UI.SpamUI.SpamButton.BackgroundTransparency = 0.75
    UI.SpamUI.SpamButton.BorderSizePixel = 0
    UI.SpamUI.SpamButton.BorderColor3 = Color3.new(0, 0, 0)
    UI.SpamUI.SpamButton.AnchorPoint = Vector2.new(0.5, 0.5)
    UI.SpamUI.SpamButton.TextTransparency = 0.25
    UI.SpamUI.SpamButton.Text = "SPAM"
    UI.SpamUI.SpamButton.TextColor3 = Color3.new(1, 1, 1)
    UI.SpamUI.SpamButton.TextSize = 18
    UI.SpamUI.SpamButton.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.Bold, Enum.FontStyle.Normal)
    UI.SpamUI.SpamButton.TextScaled = false
    UI.SpamUI.SpamButton.TextWrapped = true
    UI.SpamUI.SpamButton.Parent = ButtonFrame

    local UICorner2 = Instance.new("UICorner")
    UICorner2.Name = "UICorner"
    UICorner2.CornerRadius = UDim.new(0, 2)
    UICorner2.Parent = UI.SpamUI.SpamButton

    local UIStroke = Instance.new("UIStroke")
    UIStroke.Name = "UIStroke"
    UIStroke.Color = Color3.new(152/255, 152/255, 152/255)
    UIStroke.Transparency = 0.5
    UIStroke.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
    UIStroke.Parent = UI.SpamUI.SpamButton

    local UIStroke2 = Instance.new("UIStroke")
    UIStroke2.Name = "UIStroke"
    UIStroke2.Color = Color3.new(0, 0.0980392, 0.133333)
    UIStroke2.Transparency = 0.85
    UIStroke2.Parent = UI.SpamUI.Handler

    local UIAspectRatioConstraint = Instance.new("UIAspectRatioConstraint")
    UIAspectRatioConstraint.Name = "UIAspectRatioConstraint"
    UIAspectRatioConstraint.AspectRatio = 2
    UIAspectRatioConstraint.Parent = UI.SpamUI.Handler

    local function ToggleSpam()
        ACHAOTICDATA.Config.ManualSpamParry.Spamming = not ACHAOTICDATA.Config.ManualSpamParry.Spamming
        UI.ManualSpamParryToggle:SetValue(ACHAOTICDATA.Config.ManualSpamParry.Spamming)
        ManualSpamParryUIService:SetColor(ACHAOTICDATA.Config.ManualSpamParry.Spamming)
    end

    UI.SpamUI.SpamButton.MouseButton1Click:Connect(ToggleSpam)
    MakeDraggable(UI.SpamUI.Handler, UI.SpamUI.Handler, 0.2)
end

do 
    UI.TriggerBotUI.ScreenGui = Instance.new("ScreenGui")
    UI.TriggerBotUI.ScreenGui.Name = "TriggerScreenGui"
    UI.TriggerBotUI.ScreenGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
    UI.TriggerBotUI.ScreenGui.ResetOnSpawn = false
    UI.TriggerBotUI.ScreenGui.IgnoreGuiInset = true
    UI.TriggerBotUI.ScreenGui.Parent = CoreGui

    NeverZen.ProtectGui(UI.TriggerBotUI.ScreenGui)

    UI.TriggerBotUI.Handler = Instance.new("CanvasGroup")
    UI.TriggerBotUI.Handler.Name = "TriggerHandler"
    UI.TriggerBotUI.Handler.Position = UDim2.new(0.3, 0, 0.5, 0)
    UI.TriggerBotUI.Handler.Size = UDim2.new(0, 140, 0, 80)
    UI.TriggerBotUI.Handler.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.TriggerBotUI.Handler.BackgroundTransparency = 1
    UI.TriggerBotUI.Handler.BorderSizePixel = 0
    UI.TriggerBotUI.Handler.BorderColor3 = Color3.new(0, 0, 0)
    UI.TriggerBotUI.Handler.AnchorPoint = Vector2.new(0.5, 0.5)
    UI.TriggerBotUI.Handler.Transparency = 1
    UI.TriggerBotUI.Handler.ClipsDescendants = true
    UI.TriggerBotUI.Handler.Active = true
    UI.TriggerBotUI.Handler.Parent = UI.TriggerBotUI.ScreenGui

    local UICornerTrigger = Instance.new("UICorner")
    UICornerTrigger.Name = "UICorner"
    UICornerTrigger.CornerRadius = UDim.new(0, 4)
    UICornerTrigger.Parent = UI.TriggerBotUI.Handler

    local TriggerButtonFrame = Instance.new("Frame")
    TriggerButtonFrame.Name = "TriggerButtonFrame"
    TriggerButtonFrame.Position = UDim2.new(0.5, 0, 0.5, 0)
    TriggerButtonFrame.Size = UDim2.new(1, 0, 1, 0)
    TriggerButtonFrame.BackgroundColor3 = Color3.new(0.0470588, 0.0470588, 0.0470588)
    TriggerButtonFrame.BackgroundTransparency = 0.1
    TriggerButtonFrame.BorderSizePixel = 0
    TriggerButtonFrame.BorderColor3 = Color3.new(0, 0, 0)
    TriggerButtonFrame.AnchorPoint = Vector2.new(0.5, 0.5)
    TriggerButtonFrame.Transparency = 0.1
    TriggerButtonFrame.Parent = UI.TriggerBotUI.Handler

    UI.TriggerBotUI.TriggerButton = Instance.new("TextButton")
    UI.TriggerBotUI.TriggerButton.Name = "TriggerButton"
    UI.TriggerBotUI.TriggerButton.Position = UDim2.new(0.5, 0, 0.5, 0)
    UI.TriggerBotUI.TriggerButton.Size = UDim2.new(1, -15, 1, -15)
    UI.TriggerBotUI.TriggerButton.BackgroundColor3 = Color3.new(152/255, 152/255, 152/255)
    UI.TriggerBotUI.TriggerButton.BackgroundTransparency = 0.75
    UI.TriggerBotUI.TriggerButton.BorderSizePixel = 0
    UI.TriggerBotUI.TriggerButton.BorderColor3 = Color3.new(0, 0, 0)
    UI.TriggerBotUI.TriggerButton.AnchorPoint = Vector2.new(0.5, 0.5)
    UI.TriggerBotUI.TriggerButton.TextTransparency = 0.25
    UI.TriggerBotUI.TriggerButton.Text = "TRIGGER BOT"
    UI.TriggerBotUI.TriggerButton.TextColor3 = Color3.new(1, 1, 1)
    UI.TriggerBotUI.TriggerButton.TextSize = 18
    UI.TriggerBotUI.TriggerButton.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.Bold, Enum.FontStyle.Normal)
    UI.TriggerBotUI.TriggerButton.TextScaled = false
    UI.TriggerBotUI.TriggerButton.TextWrapped = true
    UI.TriggerBotUI.TriggerButton.Parent = TriggerButtonFrame

    local UICornerTrigger2 = Instance.new("UICorner")
    UICornerTrigger2.Name = "UICorner"
    UICornerTrigger2.CornerRadius = UDim.new(0, 2)
    UICornerTrigger2.Parent = UI.TriggerBotUI.TriggerButton

    local UIStrokeTrigger = Instance.new("UIStroke")
    UIStrokeTrigger.Name = "UIStroke"
    UIStrokeTrigger.Color = Color3.new(152/255, 152/255, 152/255)
    UIStrokeTrigger.Transparency = 0.5
    UIStrokeTrigger.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
    UIStrokeTrigger.Parent = UI.TriggerBotUI.TriggerButton

    local UIStrokeTrigger2 = Instance.new("UIStroke")
    UIStrokeTrigger2.Name = "UIStroke"
    UIStrokeTrigger2.Color = Color3.new(0, 0.0980392, 0.133333)
    UIStrokeTrigger2.Transparency = 0.85
    UIStrokeTrigger2.Parent = UI.TriggerBotUI.Handler

    local UIAspectRatioConstraintTrigger = Instance.new("UIAspectRatioConstraint")
    UIAspectRatioConstraintTrigger.Name = "UIAspectRatioConstraint"
    UIAspectRatioConstraintTrigger.AspectRatio = 2
    UIAspectRatioConstraintTrigger.Parent = UI.TriggerBotUI.Handler

    local function ToggleTriggerBot()
        ACHAOTICDATA.Config.TriggerBot.Enabled = not ACHAOTICDATA.Config.TriggerBot.Enabled
        UI.TriggerBotToggle:SetValue(ACHAOTICDATA.Config.TriggerBot.Enabled)
        TriggerBotUIService:SetColor(ACHAOTICDATA.Config.TriggerBot.Enabled)
    end

    UI.TriggerBotUI.TriggerButton.MouseButton1Click:Connect(ToggleTriggerBot)
    MakeDraggable(UI.TriggerBotUI.Handler, UI.TriggerBotUI.Handler, 0.2)
end

do
    UI.ImmortalityUI.ScreenGui = Instance.new("ScreenGui")
    UI.ImmortalityUI.ScreenGui.Name = "ImmortalityScreenGui"
    UI.ImmortalityUI.ScreenGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
    UI.ImmortalityUI.ScreenGui.ResetOnSpawn = false
    UI.ImmortalityUI.ScreenGui.IgnoreGuiInset = true
    UI.ImmortalityUI.ScreenGui.Parent = CoreGui

    NeverZen.ProtectGui(UI.ImmortalityUI.ScreenGui)

    UI.ImmortalityUI.Handler = Instance.new("CanvasGroup")
    UI.ImmortalityUI.Handler.Name = "ImmortalityHandler"
    UI.ImmortalityUI.Handler.Position = UDim2.new(0.1, 0, 0.5, 0)
    UI.ImmortalityUI.Handler.Size = UDim2.new(0, 140, 0, 80)
    UI.ImmortalityUI.Handler.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.ImmortalityUI.Handler.BackgroundTransparency = 1
    UI.ImmortalityUI.Handler.BorderSizePixel = 0
    UI.ImmortalityUI.Handler.BorderColor3 = Color3.new(0, 0, 0)
    UI.ImmortalityUI.Handler.AnchorPoint = Vector2.new(0.5, 0.5)
    UI.ImmortalityUI.Handler.Transparency = 1
    UI.ImmortalityUI.Handler.ClipsDescendants = true
    UI.ImmortalityUI.Handler.Active = true
    UI.ImmortalityUI.Handler.Parent = UI.ImmortalityUI.ScreenGui

    local UICornerImm = Instance.new("UICorner")
    UICornerImm.Name = "UICorner"
    UICornerImm.CornerRadius = UDim.new(0, 4)
    UICornerImm.Parent = UI.ImmortalityUI.Handler

    local ImmButtonFrame = Instance.new("Frame")
    ImmButtonFrame.Name = "ImmButtonFrame"
    ImmButtonFrame.Position = UDim2.new(0.5, 0, 0.5, 0)
    ImmButtonFrame.Size = UDim2.new(1, 0, 1, 0)
    ImmButtonFrame.BackgroundColor3 = Color3.new(0.0470588, 0.0470588, 0.0470588)
    ImmButtonFrame.BackgroundTransparency = 0.1
    ImmButtonFrame.BorderSizePixel = 0
    ImmButtonFrame.BorderColor3 = Color3.new(0, 0, 0)
    ImmButtonFrame.AnchorPoint = Vector2.new(0.5, 0.5)
    ImmButtonFrame.Transparency = 0.1
    ImmButtonFrame.Parent = UI.ImmortalityUI.Handler

    UI.ImmortalityButton = Instance.new("TextButton")
    UI.ImmortalityButton.Name = "ImmortalityButton"
    UI.ImmortalityButton.Position = UDim2.new(0.5, 0, 0.5, 0)
    UI.ImmortalityButton.Size = UDim2.new(1, -15, 1, -15)
    UI.ImmortalityButton.BackgroundColor3 = Color3.new(152/255, 152/255, 152/255)
    UI.ImmortalityButton.BackgroundTransparency = 0.75
    UI.ImmortalityButton.BorderSizePixel = 0
    UI.ImmortalityButton.BorderColor3 = Color3.new(0, 0, 0)
    UI.ImmortalityButton.AnchorPoint = Vector2.new(0.5, 0.5)
    UI.ImmortalityButton.TextTransparency = 0.25
    UI.ImmortalityButton.Text = "Immortality"
    UI.ImmortalityButton.TextColor3 = Color3.new(1, 1, 1)
    UI.ImmortalityButton.TextSize = 18
    UI.ImmortalityButton.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.Bold, Enum.FontStyle.Normal)
    UI.ImmortalityButton.TextScaled = false
    UI.ImmortalityButton.TextWrapped = true
    UI.ImmortalityButton.Parent = ImmButtonFrame

    local UICornerImm2 = Instance.new("UICorner")
    UICornerImm2.Name = "UICorner"
    UICornerImm2.CornerRadius = UDim.new(0, 2)
    UICornerImm2.Parent = UI.ImmortalityButton

    local UIStrokeImm = Instance.new("UIStroke")
    UIStrokeImm.Name = "UIStroke"
    UIStrokeImm.Color = Color3.new(152/255, 152/255, 152/255)
    UIStrokeImm.Transparency = 0.5
    UIStrokeImm.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
    UIStrokeImm.Parent = UI.ImmortalityButton

    local UIStrokeImm2 = Instance.new("UIStroke")
    UIStrokeImm2.Name = "UIStroke"
    UIStrokeImm2.Color = Color3.new(0, 0.0980392, 0.133333)
    UIStrokeImm2.Transparency = 0.85
    UIStrokeImm2.Parent = UI.ImmortalityUI.Handler

    local UIAspectImm = Instance.new("UIAspectRatioConstraint")
    UIAspectImm.Name = "UIAspectRatioConstraint"
    UIAspectImm.AspectRatio = 2
    UIAspectImm.Parent = UI.ImmortalityUI.Handler

    local function ToggleImmortality()
        Immortality.Enabled = not Immortality.Enabled
        UI.ImmortalityToggle:SetValue(Immortality.Enabled)
        ImmortalityUIService:SetColor(Immortality.Enabled)
    end

    UI.ImmortalityButton.MouseButton1Click:Connect(ToggleImmortality)
    MakeDraggable(UI.ImmortalityUI.Handler, UI.ImmortalityUI.Handler, 0.2)
end

do
    UI.BallSpeed.ScreenGui = Instance.new("ScreenGui")
    UI.BallSpeed.ScreenGui.Name = "BallSpeedUI"
    UI.BallSpeed.ScreenGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
    UI.BallSpeed.ScreenGui.ResetOnSpawn = false
    UI.BallSpeed.ScreenGui.IgnoreGuiInset = true
    UI.BallSpeed.ScreenGui.Enabled = false
    UI.BallSpeed.ScreenGui.Parent = CoreGui

    NeverZen.ProtectGui(UI.BallSpeed.ScreenGui)

    UI.BallSpeed.Handler = Instance.new("CanvasGroup")
    UI.BallSpeed.Handler.Name = "Handler"
    UI.BallSpeed.Handler.Position = UDim2.new(0.5, 0, 0.5, 0)
    UI.BallSpeed.Handler.Size = UDim2.new(0, 170, 0, 90)
    UI.BallSpeed.Handler.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.BallSpeed.Handler.BackgroundTransparency = 1
    UI.BallSpeed.Handler.BorderSizePixel = 0
    UI.BallSpeed.Handler.BorderColor3 = Color3.new(0, 0, 0)
    UI.BallSpeed.Handler.AnchorPoint = Vector2.new(0.5, 0.5)
    UI.BallSpeed.Handler.ClipsDescendants = true
    UI.BallSpeed.Handler.Active = true
    UI.BallSpeed.Handler.Parent = UI.BallSpeed.ScreenGui

    local UICorner = Instance.new("UICorner")
    UICorner.Name = "UICorner"
    UICorner.CornerRadius = UDim.new(0, 4)
    UICorner.Parent = UI.BallSpeed.Handler

    local MainFrame = Instance.new("Frame")
    MainFrame.Name = "MainFrame"
    MainFrame.Position = UDim2.new(0.5, 0, 0.5, 0)
    MainFrame.Size = UDim2.new(1, 0, 1, 0)
    MainFrame.BackgroundColor3 = Color3.new(0.0470588, 0.0470588, 0.0470588)
    MainFrame.BackgroundTransparency = 0.1
    MainFrame.BorderSizePixel = 0
    MainFrame.BorderColor3 = Color3.new(0, 0, 0)
    MainFrame.AnchorPoint = Vector2.new(0.5, 0.5)
    MainFrame.Parent = UI.BallSpeed.Handler

    local LabelFrame = Instance.new("Frame")
    LabelFrame.Name = "LabelFrame"
    LabelFrame.Position = UDim2.new(0.5, 0, 0.5, 0)
    LabelFrame.Size = UDim2.new(1, -15, 1, -15)
    LabelFrame.BackgroundColor3 = Color3.new(1, 1, 1)
    LabelFrame.BackgroundTransparency = 1
    LabelFrame.BorderSizePixel = 0
    LabelFrame.BorderColor3 = Color3.new(0, 0, 0)
    LabelFrame.AnchorPoint = Vector2.new(0.5, 0.5)
    LabelFrame.Parent = MainFrame

    local Speed = Instance.new("Frame")
    Speed.Name = "Speed"
    Speed.Size = UDim2.new(1, 0, 0.5, 0)
    Speed.BackgroundColor3 = Color3.new(1, 1, 1)
    Speed.BackgroundTransparency = 1
    Speed.BorderSizePixel = 0
    Speed.BorderColor3 = Color3.new(0, 0, 0)
    Speed.Parent = LabelFrame

    local Title = Instance.new("TextLabel")
    Title.Name = "Title"
    Title.Position = UDim2.new(0.5, 0, 0, 10)
    Title.Size = UDim2.new(1, 0, 0, 10)
    Title.BackgroundColor3 = Color3.new(1, 1, 1)
    Title.BackgroundTransparency = 1
    Title.BorderSizePixel = 0
    Title.BorderColor3 = Color3.new(0, 0, 0)
    Title.AnchorPoint = Vector2.new(0.5, 0.5)
    Title.Text = "CURRENT SPEED"
    Title.TextColor3 = Color3.new(0.588235, 0.588235, 0.588235)
    Title.TextSize = 14
    Title.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    Title.TextXAlignment = Enum.TextXAlignment.Left
    Title.Parent = Speed

    UI.BallSpeed.SpeedValue = Instance.new("TextLabel")
    UI.BallSpeed.SpeedValue.Name = "Value"
    UI.BallSpeed.SpeedValue.Position = UDim2.new(0.5, 0, 1, 0)
    UI.BallSpeed.SpeedValue.Size = UDim2.new(1, 0, 0, 20)
    UI.BallSpeed.SpeedValue.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.BallSpeed.SpeedValue.BackgroundTransparency = 1
    UI.BallSpeed.SpeedValue.BorderSizePixel = 0
    UI.BallSpeed.SpeedValue.BorderColor3 = Color3.new(0, 0, 0)
    UI.BallSpeed.SpeedValue.AnchorPoint = Vector2.new(0.5, 1)
    UI.BallSpeed.SpeedValue.Text = "0"
    UI.BallSpeed.SpeedValue.TextColor3 = Color3.fromRGB(255, 255, 255)
    UI.BallSpeed.SpeedValue.TextSize = 20
    UI.BallSpeed.SpeedValue.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    UI.BallSpeed.SpeedValue.TextXAlignment = Enum.TextXAlignment.Left
    UI.BallSpeed.SpeedValue.Parent = Speed

    local PeakSpeed = Instance.new("Frame")
    PeakSpeed.Name = "PeakSpeed"
    PeakSpeed.Position = UDim2.new(0, 0, 0.5, 0)
    PeakSpeed.Size = UDim2.new(1, 0, 0.5, 0)
    PeakSpeed.BackgroundColor3 = Color3.new(1, 1, 1)
    PeakSpeed.BackgroundTransparency = 1
    PeakSpeed.BorderSizePixel = 0
    PeakSpeed.BorderColor3 = Color3.new(0, 0, 0)
    PeakSpeed.Parent = LabelFrame

    UI.BallSpeed.PeakSpeedValue = Instance.new("TextLabel")
    UI.BallSpeed.PeakSpeedValue.Name = "Value"
    UI.BallSpeed.PeakSpeedValue.Position = UDim2.new(0.5, 0, 1, 0)
    UI.BallSpeed.PeakSpeedValue.Size = UDim2.new(1, 0, 0, 20)
    UI.BallSpeed.PeakSpeedValue.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.BallSpeed.PeakSpeedValue.BackgroundTransparency = 1
    UI.BallSpeed.PeakSpeedValue.BorderSizePixel = 0
    UI.BallSpeed.PeakSpeedValue.BorderColor3 = Color3.new(0, 0, 0)
    UI.BallSpeed.PeakSpeedValue.AnchorPoint = Vector2.new(0.5, 1)
    UI.BallSpeed.PeakSpeedValue.Text = "0"
    UI.BallSpeed.PeakSpeedValue.TextColor3 = Color3.fromRGB(255, 255, 255)
    UI.BallSpeed.PeakSpeedValue.TextSize = 20
    UI.BallSpeed.PeakSpeedValue.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    UI.BallSpeed.PeakSpeedValue.TextXAlignment = Enum.TextXAlignment.Left
    UI.BallSpeed.PeakSpeedValue.Parent = PeakSpeed

    local Title2 = Instance.new("TextLabel")
    Title2.Name = "Title"
    Title2.Position = UDim2.new(0.5, 0, 0, 10)
    Title2.Size = UDim2.new(1, 0, 0, 10)
    Title2.BackgroundColor3 = Color3.new(1, 1, 1)
    Title2.BackgroundTransparency = 1
    Title2.BorderSizePixel = 0
    Title2.BorderColor3 = Color3.new(0, 0, 0)
    Title2.AnchorPoint = Vector2.new(0.5, 0.5)
    Title2.Text = "PEAK SPEED"
    Title2.TextColor3 = Color3.new(0.588235, 0.588235, 0.588235)
    Title2.TextSize = 14
    Title2.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    Title2.TextXAlignment = Enum.TextXAlignment.Left
    Title2.Parent = PeakSpeed

    local UIStroke = Instance.new("UIStroke")
    UIStroke.Name = "UIStroke"
    UIStroke.Color = Color3.new(0, 0.0980392, 0.133333)
    UIStroke.Transparency = 0.85
    UIStroke.Parent = UI.BallSpeed.Handler

    MakeDraggable(UI.BallSpeed.Handler, UI.BallSpeed.Handler, 0.2)
end

do
    UI.StatsUI.ScreenGui = Instance.new("ScreenGui")
    UI.StatsUI.ScreenGui.Name = "StatsUI"
    UI.StatsUI.ScreenGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
    UI.StatsUI.ScreenGui.ResetOnSpawn = false
    UI.StatsUI.ScreenGui.IgnoreGuiInset = true
    UI.StatsUI.ScreenGui.Enabled = false
    UI.StatsUI.ScreenGui.Parent = CoreGui

    NeverZen.ProtectGui(UI.StatsUI.ScreenGui)

    UI.StatsUI.Handler = Instance.new("CanvasGroup")
    UI.StatsUI.Handler.Name = "Handler"
    UI.StatsUI.Handler.Position = UDim2.new(0.5, 0, 0.5, 0)
    UI.StatsUI.Handler.Size = UDim2.new(0, 327, 0, 45)
    UI.StatsUI.Handler.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.StatsUI.Handler.BackgroundTransparency = 1
    UI.StatsUI.Handler.BorderSizePixel = 0
    UI.StatsUI.Handler.BorderColor3 = Color3.new(0, 0, 0)
    UI.StatsUI.Handler.AnchorPoint = Vector2.new(0.5, 0.5)
    UI.StatsUI.Handler.ClipsDescendants = true
    UI.StatsUI.Handler.Active = true
    UI.StatsUI.Handler.Parent = UI.StatsUI.ScreenGui

    local UICorner = Instance.new("UICorner")
    UICorner.Name = "UICorner"
    UICorner.CornerRadius = UDim.new(0, 4)
    UICorner.Parent = UI.StatsUI.Handler

    local MainFrame = Instance.new("Frame")
    MainFrame.Name = "MainFrame"
    MainFrame.Position = UDim2.new(0.5, 0, 0.5, 0)
    MainFrame.Size = UDim2.new(1, 0, 1, 0)
    MainFrame.BackgroundColor3 = Color3.new(0.0470588, 0.0470588, 0.0470588)
    MainFrame.BackgroundTransparency = 0.10000000149011612
    MainFrame.BorderSizePixel = 0
    MainFrame.BorderColor3 = Color3.new(0, 0, 0)
    MainFrame.AnchorPoint = Vector2.new(0.5, 0.5)
    MainFrame.Parent = UI.StatsUI.Handler

    local LabelFrame = Instance.new("Frame")
    LabelFrame.Name = "LabelFrame"
    LabelFrame.Position = UDim2.new(0.5, 0, 0.5, 0)
    LabelFrame.Size = UDim2.new(1, -15, 1, -15)
    LabelFrame.BackgroundColor3 = Color3.new(1, 1, 1)
    LabelFrame.BackgroundTransparency = 1
    LabelFrame.BorderSizePixel = 0
    LabelFrame.BorderColor3 = Color3.new(0, 0, 0)
    LabelFrame.AnchorPoint = Vector2.new(0.5, 0.5)
    LabelFrame.Parent = MainFrame

    local FPS = Instance.new("Frame")
    FPS.Name = "FPS"
    FPS.Position = UDim2.new(0, 0, 0.5, 0)
    FPS.Size = UDim2.new(0, 78, 1, 0)
    FPS.BackgroundColor3 = Color3.new(1, 1, 1)
    FPS.BackgroundTransparency = 1
    FPS.BorderSizePixel = 0
    FPS.BorderColor3 = Color3.new(0, 0, 0)
    FPS.AnchorPoint = Vector2.new(0, 0.5)
    FPS.Parent = LabelFrame

    local Title = Instance.new("TextLabel")
    Title.Name = "Title"
    Title.Position = UDim2.new(0.5, 0, 0, 0)
    Title.Size = UDim2.new(1, 0, 0, 10)
    Title.BackgroundColor3 = Color3.new(1, 1, 1)
    Title.BackgroundTransparency = 1
    Title.BorderSizePixel = 0
    Title.BorderColor3 = Color3.new(0, 0, 0)
    Title.AnchorPoint = Vector2.new(0.5, 0)
    Title.Text = "FPS"
    Title.TextColor3 = Color3.new(0.588235, 0.588235, 0.588235)
    Title.TextSize = 12
    Title.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    Title.TextXAlignment = Enum.TextXAlignment.Left
    Title.Parent = FPS

    UI.StatsUI.States.FPS = Instance.new("TextLabel")
    UI.StatsUI.States.FPS.Name = "Value"
    UI.StatsUI.States.FPS.Position = UDim2.new(0.5, 0, 1, 0)
    UI.StatsUI.States.FPS.Size = UDim2.new(1, 0, 0, 20)
    UI.StatsUI.States.FPS.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.StatsUI.States.FPS.BackgroundTransparency = 1
    UI.StatsUI.States.FPS.BorderSizePixel = 0
    UI.StatsUI.States.FPS.BorderColor3 = Color3.new(0, 0, 0)
    UI.StatsUI.States.FPS.AnchorPoint = Vector2.new(0.5, 1)
    UI.StatsUI.States.FPS.Text = "0"
    UI.StatsUI.States.FPS.TextColor3 = Color3.new(1, 1, 1)
    UI.StatsUI.States.FPS.TextSize = 17
    UI.StatsUI.States.FPS.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    UI.StatsUI.States.FPS.TextXAlignment = Enum.TextXAlignment.Left
    UI.StatsUI.States.FPS.TextYAlignment = Enum.TextYAlignment.Bottom
    UI.StatsUI.States.FPS.Parent = FPS

    local PING = Instance.new("Frame")
    PING.Name = "PING"
    PING.Position = UDim2.new(0.5, 0, 0.5, 0)
    PING.Size = UDim2.new(0, 78, 1, 0)
    PING.BackgroundColor3 = Color3.new(1, 1, 1)
    PING.BackgroundTransparency = 1
    PING.BorderSizePixel = 0
    PING.BorderColor3 = Color3.new(0, 0, 0)
    PING.AnchorPoint = Vector2.new(0, 0.5)
    PING.Parent = LabelFrame

    local Title2 = Instance.new("TextLabel")
    Title2.Name = "Title"
    Title2.Position = UDim2.new(0.5, 0, 0, 0)
    Title2.Size = UDim2.new(1, 0, 0, 10)
    Title2.BackgroundColor3 = Color3.new(1, 1, 1)
    Title2.BackgroundTransparency = 1
    Title2.BorderSizePixel = 0
    Title2.BorderColor3 = Color3.new(0, 0, 0)
    Title2.AnchorPoint = Vector2.new(0.5, 0)
    Title2.Text = "PING"
    Title2.TextColor3 = Color3.new(0.588235, 0.588235, 0.588235)
    Title2.TextSize = 12
    Title2.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    Title2.TextXAlignment = Enum.TextXAlignment.Left
    Title2.Parent = PING

    UI.StatsUI.States.PING = Instance.new("TextLabel")
    UI.StatsUI.States.PING.Name = "Value"
    UI.StatsUI.States.PING.Position = UDim2.new(0.5, 0, 1, 0)
    UI.StatsUI.States.PING.Size = UDim2.new(1, 0, 0, 20)
    UI.StatsUI.States.PING.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.StatsUI.States.PING.BackgroundTransparency = 1
    UI.StatsUI.States.PING.BorderSizePixel = 0
    UI.StatsUI.States.PING.BorderColor3 = Color3.new(0, 0, 0)
    UI.StatsUI.States.PING.AnchorPoint = Vector2.new(0.5, 1)
    UI.StatsUI.States.PING.Text = "0ms"
    UI.StatsUI.States.PING.TextColor3 = Color3.new(1, 1, 1)
    UI.StatsUI.States.PING.TextSize = 17
    UI.StatsUI.States.PING.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    UI.StatsUI.States.PING.TextXAlignment = Enum.TextXAlignment.Left
    UI.StatsUI.States.PING.TextYAlignment = Enum.TextYAlignment.Bottom
    UI.StatsUI.States.PING.Parent = PING

    local UIListLayout = Instance.new("UIListLayout")
    UIListLayout.Name = "UIListLayout"
    UIListLayout.FillDirection = Enum.FillDirection.Horizontal
    UIListLayout.VerticalAlignment = Enum.VerticalAlignment.Center
    UIListLayout.SortOrder = Enum.SortOrder.LayoutOrder
    UIListLayout.Parent = LabelFrame

    local CPU = Instance.new("Frame")
    CPU.Name = "CPU"
    CPU.Position = UDim2.new(0, 0, 0.5, 0)
    CPU.Size = UDim2.new(0, 78, 1, 0)
    CPU.BackgroundColor3 = Color3.new(1, 1, 1)
    CPU.BackgroundTransparency = 1
    CPU.BorderSizePixel = 0
    CPU.BorderColor3 = Color3.new(0, 0, 0)
    CPU.AnchorPoint = Vector2.new(0, 0.5)
    CPU.Parent = LabelFrame

    local Title3 = Instance.new("TextLabel")
    Title3.Name = "Title"
    Title3.Position = UDim2.new(0.5, 0, 0, 0)
    Title3.Size = UDim2.new(1, 0, 0, 10)
    Title3.BackgroundColor3 = Color3.new(1, 1, 1)
    Title3.BackgroundTransparency = 1
    Title3.BorderSizePixel = 0
    Title3.BorderColor3 = Color3.new(0, 0, 0)
    Title3.AnchorPoint = Vector2.new(0.5, 0)
    Title3.Text = "CPU"
    Title3.TextColor3 = Color3.new(0.588235, 0.588235, 0.588235)
    Title3.TextSize = 12
    Title3.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    Title3.TextXAlignment = Enum.TextXAlignment.Left
    Title3.Parent = CPU

    UI.StatsUI.States.CPU = Instance.new("TextLabel")
    UI.StatsUI.States.CPU.Name = "Value"
    UI.StatsUI.States.CPU.Position = UDim2.new(0.5, 0, 1, 0)
    UI.StatsUI.States.CPU.Size = UDim2.new(1, 0, 0, 20)
    UI.StatsUI.States.CPU.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.StatsUI.States.CPU.BackgroundTransparency = 1
    UI.StatsUI.States.CPU.BorderSizePixel = 0
    UI.StatsUI.States.CPU.BorderColor3 = Color3.new(0, 0, 0)
    UI.StatsUI.States.CPU.AnchorPoint = Vector2.new(0.5, 1)
    UI.StatsUI.States.CPU.Text = "0%"
    UI.StatsUI.States.CPU.TextColor3 = Color3.new(1, 1, 1)
    UI.StatsUI.States.CPU.TextSize = 17
    UI.StatsUI.States.CPU.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    UI.StatsUI.States.CPU.TextXAlignment = Enum.TextXAlignment.Left
    UI.StatsUI.States.CPU.TextYAlignment = Enum.TextYAlignment.Bottom
    UI.StatsUI.States.CPU.Parent = CPU

    local MEMORY = Instance.new("Frame")
    MEMORY.Name = "MEMORY"
    MEMORY.Position = UDim2.new(0.5, 0, 0.5, 0)
    MEMORY.Size = UDim2.new(0, 78, 1, 0)
    MEMORY.BackgroundColor3 = Color3.new(1, 1, 1)
    MEMORY.BackgroundTransparency = 1
    MEMORY.BorderSizePixel = 0
    MEMORY.BorderColor3 = Color3.new(0, 0, 0)
    MEMORY.AnchorPoint = Vector2.new(0, 0.5)
    MEMORY.Parent = LabelFrame

    local Title4 = Instance.new("TextLabel")
    Title4.Name = "Title"
    Title4.Position = UDim2.new(0.5, 0, 0, 0)
    Title4.Size = UDim2.new(1, 0, 0, 10)
    Title4.BackgroundColor3 = Color3.new(1, 1, 1)
    Title4.BackgroundTransparency = 1
    Title4.BorderSizePixel = 0
    Title4.BorderColor3 = Color3.new(0, 0, 0)
    Title4.AnchorPoint = Vector2.new(0.5, 0)
    Title4.Text = "MEMORY"
    Title4.TextColor3 = Color3.new(0.588235, 0.588235, 0.588235)
    Title4.TextSize = 12
    Title4.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    Title4.TextXAlignment = Enum.TextXAlignment.Left
    Title4.Parent = MEMORY

    UI.StatsUI.States.MEMORY = Instance.new("TextLabel")
    UI.StatsUI.States.MEMORY.Name = "Value"
    UI.StatsUI.States.MEMORY.Position = UDim2.new(0.5, 0, 1, 0)
    UI.StatsUI.States.MEMORY.Size = UDim2.new(1, 0, 0, 20)
    UI.StatsUI.States.MEMORY.BackgroundColor3 = Color3.new(1, 1, 1)
    UI.StatsUI.States.MEMORY.BackgroundTransparency = 1
    UI.StatsUI.States.MEMORY.BorderSizePixel = 0
    UI.StatsUI.States.MEMORY.BorderColor3 = Color3.new(0, 0, 0)
    UI.StatsUI.States.MEMORY.AnchorPoint = Vector2.new(0.5, 1)
    UI.StatsUI.States.MEMORY.Text = "2300mb"
    UI.StatsUI.States.MEMORY.TextColor3 = Color3.new(1, 1, 1)
    UI.StatsUI.States.MEMORY.TextSize = 17
    UI.StatsUI.States.MEMORY.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.ExtraBold, Enum.FontStyle.Normal)
    UI.StatsUI.States.MEMORY.TextXAlignment = Enum.TextXAlignment.Left
    UI.StatsUI.States.MEMORY.TextYAlignment = Enum.TextYAlignment.Bottom
    UI.StatsUI.States.MEMORY.Parent = MEMORY

    local UIStroke = Instance.new("UIStroke")
    UIStroke.Name = "UIStroke"
    UIStroke.Color = Color3.new(0, 0.0980392, 0.133333)
    UIStroke.Transparency = 0.85
    UIStroke.Parent = UI.StatsUI.Handler

    MakeDraggable(UI.StatsUI.Handler, UI.StatsUI.Handler, 0.2)
end

NeverZen:Track(UserInputService.InputBegan:Connect(function(input, gameProcessed)
    if gameProcessed then return end
    if not input.UserInputType == Enum.UserInputType.Keyboard then return end
    if input.KeyCode == ACHAOTICDATA.Config.AutoParry.Keybind then
        ACHAOTICDATA.Config.AutoParry.Enabled = not ACHAOTICDATA.Config.AutoParry.Enabled
        UI.AutoParryToggle:SetValue(ACHAOTICDATA.Config.AutoParry.Enabled)
    end
    if input.KeyCode == ACHAOTICDATA.Config.ManualSpamParry.Keybind then
        ACHAOTICDATA.Config.ManualSpamParry.Spamming = not ACHAOTICDATA.Config.ManualSpamParry.Spamming
        UI.ManualSpamParryToggle:SetValue(ACHAOTICDATA.Config.ManualSpamParry.Spamming)
    end
    if input.KeyCode == ACHAOTICDATA.Config.TriggerBot.Keybind then
        ACHAOTICDATA.Config.TriggerBot.Enabled = not ACHAOTICDATA.Config.TriggerBot.Enabled
        UI.TriggerBotToggle:SetValue(ACHAOTICDATA.Config.TriggerBot.Enabled)
    end
end))

LoadingGUI.Content.Text = "Initializing Immortality System."

do
    local DesyncTypes = {}

    NeverZen:Track(RunService.Heartbeat:Connect(function()
        if Immortality.Enabled and GetCharacter(ACHAOTICDATA.Player.LocalPlayer) and GetCharacter(ACHAOTICDATA.Player.LocalPlayer):FindFirstChild("HumanoidRootPart") then
            if Immortality.SpeedBypassEnabled then  
                setfflag("S2PhysicsSenderRate", "1333335")
            end
            local hrp = GetCharacter(ACHAOTICDATA.Player.LocalPlayer).HumanoidRootPart
            hrp.CFrame = hrp.CFrame + Vector3.new(0, 0.01, 0)
            DesyncTypes[1] = hrp.CFrame
            DesyncTypes[2] = hrp.AssemblyLinearVelocity

            local currentTime = tick()
            local CalculatedAngle = currentTime * math.pi * 2 * Immortality.Angle / 5
            local CalculatedCycle = math.floor(currentTime * 29) % 2
            local CalculatedYOffset = (CalculatedCycle == 0) and Immortality.Depth or Immortality.Height

            local Calculatedoffset = Vector3.new(
                math.cos(CalculatedAngle) * Immortality.SquareRadius,
                CalculatedYOffset,
                math.sin(CalculatedAngle) * Immortality.SquareRadius
            )

            local TargetCFrame = DesyncTypes[1] + Calculatedoffset

            hrp.CFrame = TargetCFrame
            hrp.AssemblyLinearVelocity = Vector3.new(0, 0, 0)

            RunService.RenderStepped:Wait()

            hrp.CFrame = DesyncTypes[1]
            hrp.AssemblyLinearVelocity = DesyncTypes[2]
        end
    end))

    local oldIndex
    oldIndex = hookmetamethod(game, "__index", newcclosure(function(self, key)
        if Immortality.Enabled and not checkcaller() then
            if key == "CFrame" and GetCharacter(ACHAOTICDATA.Player.LocalPlayer) and GetCharacter(ACHAOTICDATA.Player.LocalPlayer):FindFirstChild("HumanoidRootPart") then
                if self == GetCharacter(ACHAOTICDATA.Player.LocalPlayer).HumanoidRootPart then
                    return DesyncTypes[1] or CFrame.new()
                elseif self == GetCharacter(ACHAOTICDATA.Player.LocalPlayer):FindFirstChild("Head") then
                    return DesyncTypes[1] and DesyncTypes[1] + Vector3.new(0, GetCharacter(ACHAOTICDATA.Player.LocalPlayer).HumanoidRootPart.Size / 2 + 0.5, 0) or CFrame.new()
                end
            end
        end
        return oldIndex(self, key)
    end))
end

LoadingGUI.Content.Text = "Initializing Skin Changer System."

do 
    do
        do
            local OriginalSetSword = ACHAOTICASSETS.SwordController.SetSword
            ACHAOTICASSETS.SwordController.SetSword = function(self, anim)
                if SkinChanger.Enabled and SkinChanger.Targets.SwordAnimation.Enabled and SkinChanger.Targets.SwordAnimation.AnimationName and SkinChanger.Targets.SwordAnimation.AnimationName ~= "" then
                    anim = SkinChanger.Targets.SwordAnimation.AnimationName
                end
                return OriginalSetSword(self, anim)
            end
        end
        do 
            local OriginalEquipSwordTo = ACHAOTICASSETS.swordInstances.EquipSwordTo
            SkinChanger.System.OriginalEquipSwordTo = OriginalEquipSwordTo
            ACHAOTICASSETS.swordInstances.EquipSwordTo = function(self, char, swordName)
                if SkinChanger.Enabled and SkinChanger.Targets.SwordModel.Enabled and SkinChanger.Targets.SwordModel.ModelName and SkinChanger.Targets.SwordModel.ModelName ~= "" and char == GetCharacter(ACHAOTICDATA.Player.LocalPlayer) then
                    swordName = SkinChanger.Targets.SwordModel.ModelName
                end
                return OriginalEquipSwordTo(self, char, swordName)
            end
        end
    end

    NeverZen:Track(ReplicatedStorage.Remotes.ParrySuccessAll.OnClientEvent:Connect(function(...)
        if not SkinChanger.System.playParryFunc then
            return
        end

        local args = {...}
        if Optimization.NoRenderEnabled then
            args[1] = nil
            args[3] = nil
            return SkinChanger.System.playParryFunc(unpack(args))
        end
        if tostring(args[4]) ~= ACHAOTICDATA.Player.LocalPlayer.Name then
            SkinChanger.System.lastOtherParryTimestamp = tick()
        elseif SkinChanger.Enabled and SkinChanger.Targets.SwordFX.Enabled and SkinChanger.Targets.SwordFX.FXName and SkinChanger.Targets.SwordFX.FXName ~= "" then
            if SkinChanger.System.SlashName then
                args[1] = SkinChanger.System.SlashName
            end
            args[3] = SkinChanger.Targets.SwordFX.FXName
        end
        return SkinChanger.System.playParryFunc(unpack(args))
    end))
end

do
    NeverZen:Track(ACHAOTICASSETS.Runtime.ChildAdded:Connect(function(child)
        if Optimization.HideServerRendering then
            Debris:AddItem(child, 0)
        end
    end))
end

LoadingGUI.Content.Text = "Initializing Detection System."

do 
    NeverZen:Track(ReplicatedStorage.Remotes.DeathBall.OnClientEvent:Connect(function(_, value)
        ACHAOTICDATA.Config.ParrySettings.Detections.DeathSlashBall.Flag = value
    end))

    NeverZen:Track(ReplicatedStorage.Remotes.InfinityBall.OnClientEvent:Connect(function(_, value)
        ACHAOTICDATA.Config.ParrySettings.Detections.InfinityBall.Flag = value
    end))

    NeverZen:Track(ReplicatedStorage.Remotes.TimeHoleHoldBall.OnClientEvent:Connect(function(_, value)
        ACHAOTICDATA.Config.ParrySettings.Detections.TimeHole.Flag = value
    end))

    NeverZen:Track(ReplicatedStorage.Packages._Index["sleitnick_net@0.1.0"].net["RE/SlashesOfFuryActivate"].OnClientEvent:Connect(function(...)
        local args = {...}
        local player = args[1]
        
        if player == ACHAOTICDATA.Player.LocalPlayer or player == ACHAOTICDATA.Player.LocalPlayer.Name or (player and player.Name == ACHAOTICDATA.Player.LocalPlayer.Name) then
            ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Flag = true
            ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Count = 0
        end
    end))

    NeverZen:Track(ReplicatedStorage.Packages._Index["sleitnick_net@0.1.0"].net["RE/SlashesOfFuryEnd"].OnClientEvent:Connect(function()
        ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Flag = false
        ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Count = 0
    end))

    NeverZen:Track(ReplicatedStorage.Packages._Index["sleitnick_net@0.1.0"].net["RE/SlashesOfFuryParry"].OnClientEvent:Connect(function()
        ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Count = ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Count + 1
    end))

    NeverZen:Track(ReplicatedStorage.Packages._Index["sleitnick_net@0.1.0"].net["RE/SlashesOfFuryCatch"].OnClientEvent:Connect(function()
        task.spawn(function()
            while ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Flag and ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Count < ACHAOTICDATA.Config.ParrySettings.SlashesofFuryDetectionMaxParryCount do
                if ACHAOTICDATA.Config.ParrySettings.Detections.SlashesofFury.Enabled then
                    FireParry()
                    task.wait(ACHAOTICDATA.Config.ParrySettings.SlashesofFuryDetectionParryDelay)
                else
                    break
                end
            end
        end)
    end))
end

LoadingGUI.Content.Text = "Hooking Connections."

do
    for _, v in getconnections(ReplicatedStorage.Remotes.ParrySuccessAll.OnClientEvent) do
        if v.Function and debug.getinfo(v.Function).name == "parrySuccessAll" then
            SkinChanger.System.parrySuccessAllConnection = v
            SkinChanger.System.playParryFunc = v.Function
            print("[ACHAOTIC]:[DEBUG] Found parrySuccessAll connection")
            v:Disable()
            break
        end
    end

    for i,v in getconnections(ReplicatedStorage.Remotes.ParrySuccessClient.Event) do
        if v.Function and debug.getinfo(v.Function).name == "parrySuccessAll" then
            SkinChanger.System.parrySuccessClientConnection = v
            print("[ACHAOTIC]:[DEBUG] Found parrySuccessClient connection")
            v:Disable()
        end
    end
end

NeverZen:Track(ReplicatedStorage.Remotes.ParrySuccess.OnClientEvent:Connect(function()
    if ACHAOTICDATA.Config.Animation.SpamAnimationParries < 5 then
        ACHAOTICDATA.Config.Animation.SpamAnimationParries += 1
        task.delay(0.1, function()
            if ACHAOTICDATA.Config.Animation.SpamAnimationParries > 0 then
                ACHAOTICDATA.Config.Animation.SpamAnimationParries -= 1
            end
        end)
    end

    if ACHAOTICDATA.Config.ParrySettings.VisualiserParries < 10 then
        ACHAOTICDATA.Config.ParrySettings.VisualiserParries += 1
        task.delay(0.25, function()
            if ACHAOTICDATA.Config.ParrySettings.VisualiserParries > 0 then
                ACHAOTICDATA.Config.ParrySettings.VisualiserParries -= 1
            end
        end)
    end
    
    SpamAnimationFixBypass = true
    local humanoid = GetHumanoid()
    if humanoid and ACHAOTICDATA.Config.ParrySettings.ParryMethod ~= "Legit" then
        for _, track in pairs(humanoid.Animator:GetPlayingAnimationTracks()) do
            if track.Name == "GrabParry" or track.Name == "Grab" then
                if not ACHAOTICDATA.Config.Animation.AnimationSpammingMode then
                    track.TimePosition = 0
                end
                StopAnimation(track, 0.1)
            end
        end
    end
    
    if Visuals.HitEffectEnabled then
        for _, Ball in pairs(Get_Balls()) do
            Visuals.HitEffectService:Emit(Ball, Ball.Position)
        end
    end
end))

local LastIteration = 0
local FrameUpdateTable = {}
local FpsStart = tick()
local LastCPU = 0

local LastOneSecondrefresh = 0
local LastCPUUpdate = 0

local function RefreshVM(deltaTime)
    ACHAOTICDATA.Config.Animation.AnimationSpammingMode = ACHAOTICDATA.Config.Animation.SpamAnimationParries > 1
    CurrentCameraCFrame = ACHAOTICASSETS.CurrentCamera.CFrame

    do
        if tick() - Debug.Spamming.LastRepeat > 1 then
            Debug.Spamming.LastRepeat = tick()
            Debug.Spamming.Speed = Debug.Spamming.RepeatedAmount
            UI.SpamLoopRPSLabel:SetValue(string.format("Loop RPS: %d", Debug.Spamming.Speed))
            Debug.Spamming.RepeatedAmount = 0
        end
    end
    
    if Visuals.VisualisersEnabled then
        if GetCharacter(ACHAOTICDATA.Player.LocalPlayer) and GetCharacter(ACHAOTICDATA.Player.LocalPlayer):FindFirstChild("HumanoidRootPart") then
            local char = GetCharacter(ACHAOTICDATA.Player.LocalPlayer)
            local hrp = char.HumanoidRootPart
            local isclashing = ACHAOTICDATA.Config.AutoSpamParry.Spamming or ACHAOTICDATA.Config.ManualSpamParry.Spamming
            local color = isclashing and Color3.fromRGB(255, 0, 0) or Color3.fromRGB(255, 255, 255)
            local size = (isclashing and 40 + ACHAOTICDATA.Config.ParrySettings.VisualiserParries or math.clamp(ACHAOTICDATA.Global.AutoParryCurrentAccuracy, 10, 220))
            Visuals.VisualiserService:SetColor(color)
            Visuals.VisualiserService:Update(char, hrp.Position, size)
        end
    end

    if ACHAOTICDATA.Config.BallSpeed.Enabled then
        local BallsList = Get_Balls()
        local BallSpeed = 0
        for _, Ball in pairs(BallsList) do
            if Ball then
                local Zoomies = Ball:FindFirstChild('zoomies')
                local CacheSpeed = Zoomies.VectorVelocity.Magnitude
                local finalPeakSpeed = math.max(CacheSpeed, UI.BallSpeed.PeakSpeed)
                BallSpeed = CacheSpeed
                UI.BallSpeed.PeakSpeed = finalPeakSpeed
                break
            end
        end
        UI.BallSpeed.SpeedValue.Text = tostring(string.format("%.1f", BallSpeed))
        UI.BallSpeed.PeakSpeedValue.Text = tostring(string.format("%.1f", UI.BallSpeed.PeakSpeed))
    end

    if ACHAOTICDATA.Config.ClientStats.Enabled then
        local Fps = 0
        local Ping = 0
        local Cpu = 0
        local Memory = 0
        
        do
            LastIteration = tick()
            for Index = #FrameUpdateTable, 1, -1 do
                FrameUpdateTable[Index + 1] = FrameUpdateTable[Index] >= LastIteration - 1 and FrameUpdateTable[Index] or nil
            end

            FrameUpdateTable[1] = LastIteration
            Fps = (math.floor(tick() - FpsStart >= 1 and #FrameUpdateTable or #FrameUpdateTable / (tick() - FpsStart)))
        end

        Ping = Stats.Network.ServerStatsItem["Data Ping"]:GetValue()
        Memory = Stats:GetTotalMemoryUsageMb()
        Cpu = LastCPU

        UI.StatsUI.States.FPS.Text = tostring(math.floor(Fps))
        UI.StatsUI.States.PING.Text = string.format("%sms", tostring(math.floor(Ping)))
        UI.StatsUI.States.CPU.Text = string.format("%sms", tostring(math.floor(Cpu)))
        UI.StatsUI.States.MEMORY.Text = string.format("%smb", tostring(math.floor(Memory)))
    end

    if tick() - LastOneSecondrefresh > 1 then
        LastOneSecondrefresh = tick()
        if SkinChanger.Enabled and SkinChanger.Targets.SwordModel.Enabled and SkinChanger.Targets.SwordModel.ModelName ~= "" then
            if GetCharacter(ACHAOTICDATA.Player.LocalPlayer) then
                if ACHAOTICDATA.Player.LocalPlayer:GetAttribute("CurrentlyEquippedSword") ~= SkinChanger.Targets.SwordModel.ModelName then
                    SkinChanger.System.functions.setSword()
                end
                if not GetCharacter(ACHAOTICDATA.Player.LocalPlayer):FindFirstChild(SkinChanger.Targets.SwordModel.ModelName) then
                    SkinChanger.System.functions.setSword()
                end
                for _, v in pairs(GetCharacter(ACHAOTICDATA.Player.LocalPlayer):GetChildren()) do
                    if v:IsA("Model") and v.Name ~= SkinChanger.Targets.SwordModel.ModelName then
                        v:Destroy()
                    end
                    task.wait()
                end
            end
        end
    end

    if tick() - LastCPUUpdate > 0.5 then
        LastCPUUpdate = tick()
        LastCPU = Stats.PerformanceStats["CPU"]:GetValue()
    end
end

LoadingGUI.Content.Text = "Initializing Spam Parry System."

local RequestSpamParry = function()
    Debug.Spamming.RepeatedAmount += 1
    if ACHAOTICDATA.Config.AutoSpamParry.Spamming or ACHAOTICDATA.Config.ManualSpamParry.Spamming then  
        FireParry()
        if (ACHAOTICDATA.Config.AutoSpamParry.AnimationFix and ACHAOTICDATA.Config.AutoSpamParry.Spamming) or (ACHAOTICDATA.Config.ManualSpamParry.AnimationFix and ACHAOTICDATA.Config.ManualSpamParry.Spamming) and ACHAOTICDATA.Config.ParrySettings.ParryMethod ~= "Legit" then
            SpamParry_Animation()
        end
    end
end

local function LoopConnection(deltaTime)
    MainConnection()
    RefreshVM(deltaTime)
end

do
    local timeAccumulator = 0
    local SpamThread = nil
    SpamThread = function(deltaTime)
        local TargetSpeed = ACHAOTICDATA.Config.ParrySettings.SpammingRPS
        timeAccumulator += deltaTime
        UI.SpamAccumulatorLabel:SetValue(string.format("Accumulator: %.3f", timeAccumulator))
        local packetsToFire = math.floor(timeAccumulator * TargetSpeed)
        if packetsToFire > 0 then
            timeAccumulator -= (packetsToFire / TargetSpeed)
            for _=1, packetsToFire do
                task.spawn(RequestSpamParry)
            end
        end
    end
    RunService.PostSimulation:Connect(SpamThread)
    ResetAccumulator = function()
        timeAccumulator = 0
    end
end

ManualSpamParryUIService:Visible(ACHAOTICDATA.Config.ManualSpamParry.UI)
TriggerBotUIService:Visible(ACHAOTICDATA.Config.TriggerBot.UI)
ImmortalityUIService:Visible(Immortality.UI)

NeverZen:Track(RunService.Heartbeat:Connect(LoopConnection))

ClearCache = function()
    AnimationFixService.Cache = {}
    NZNotification.new('BB Achaotic', 'Cleared internal caches.', 5)
end

UnloadACHT = function()
    NeverZen:Unload()
    local ACHTConfig = ACHAOTICDATA.Config
    ACHTConfig.AutoParry.Enabled = false
    ACHTConfig.ManualSpamParry.Spamming = false
    ACHTConfig.TriggerBot.Enabled = false
    ACHTConfig.AutoSpamParry.Enabled = false
    Immortality.Enabled = false
    Visuals.VisualiserService:ClearAll()
    SkinChanger.Enabled = false
    SkinChanger.System.parrySuccessAllConnection:Enable()
    SkinChanger.System.parrySuccessClientConnection:Enable()
    UI.StatsUI.ScreenGui:Destroy()
    UI.BallSpeed.ScreenGui:Destroy()
    UI.SpamUI.ScreenGui:Destroy()
    UI.TriggerBotUI.ScreenGui:Destroy()
    UI.ImmortalityUI.ScreenGui:Destroy()

    NeverZen:Unload()
end

NeverZen:Track(ACHAOTICDATA.Player.LocalPlayer.CharacterAdded:Connect(function()
    Visuals.VisualiserService:ClearAll()
    task.delay(1.5, function()
        if SkinChanger.Targets.SwordModel.Enabled and SkinChanger.Targets.SwordModel.ModelName and SkinChanger.Targets.SwordModel.ModelName ~= "" then
            SkinChanger.System.functions.setSword()
        end
    end)
end))

LoadingGUI.Content.Text = "Finalizing."

task.delay(5, function()
    LoadingGUI.ScreenGui:Destroy()
end)

local autoloadName = NeverZen:GetAutoload()
if autoloadName then
    NeverZen:LoadConfig(autoloadName)
end

NZNotification.new('BB Achaotic', 'Loaded main script successfully.', 10)
UI.Window:Dialog({
    Title = "Notice", 
    Description = "Executing Achaotic from origins like scriptblox, tiktok, other than offical discord may contain mailous code, please be careful.", 
    Buttons = {
        {
            Name = "Proceed", 
            Callback = function() end
        }, 
    }
})