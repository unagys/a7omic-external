-- generated from the captured avatar description
local players = game:GetService("Players")
local description = Instance.new("HumanoidDescription")

description.HeightScale = 0.95
description.WidthScale = 0.8
description.HeadScale = 1
description.DepthScale = 0.9
description.ProportionScale = 1
description.BodyTypeScale = 0.66
description.HeadColor = BrickColor.new(125).Color
description.TorsoColor = BrickColor.new(125).Color
description.RightArmColor = BrickColor.new(125).Color
description.LeftArmColor = BrickColor.new(125).Color
description.RightLegColor = BrickColor.new(125).Color
description.LeftLegColor = BrickColor.new(125).Color

description.Pants = 10546832797
description.MoodAnimation = 14618207727
description.Shirt = 17013631047
description.Head = 109457593852612
description.HairAccessory = "13433353255"
description.FaceAccessory = "14315043500"
description.HatAccessory = "17725090842"

local character = players:CreateHumanoidModelFromDescription(description, Enum.HumanoidRigType.R15)
character.Name = "biixiann"
character.Parent = workspace

return character
