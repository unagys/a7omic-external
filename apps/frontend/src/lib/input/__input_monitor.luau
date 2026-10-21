local config = {
    keyboard = true,
    mouse = true,
    cps = true,
    x = 28,
    y = 280,
    scale = 1,
    color = Color3.fromRGB(80, 144, 245),
    opacity = 0.9,
}
local running = true
local was_focused = false
local clicks = {{}, {}}
local cells = {
    {key = Enum.KeyCode.W, text = "W", x = 40, y = 0, width = 36},
    {key = Enum.KeyCode.A, text = "A", x = 0, y = 40, width = 36},
    {key = Enum.KeyCode.S, text = "S", x = 40, y = 40, width = 36},
    {key = Enum.KeyCode.D, text = "D", x = 80, y = 40, width = 36},
    {key = Enum.KeyCode.Space, text = "SPACE", x = 0, y = 80, width = 116},
    {key = Enum.KeyCode.MouseButton1, text = "LMB", x = 0, y = 120, width = 56, button = 1},
    {key = Enum.KeyCode.MouseButton2, text = "RMB", x = 60, y = 120, width = 56, button = 2},
}

for _, cell in ipairs(cells) do
    cell.box = Drawing.new("Square")
    cell.box.Filled = true
    cell.box.Corner = 6
    cell.label = Drawing.new("Text")
    cell.label.Center = true
    cell.label.Color = Color3.new(1, 1, 1)
    cell.label.Outline = true
    cell.label.ZIndex = 1
    cell.down = false
end

local counter = Drawing.new("Text")
counter.Center = true
counter.Outline = true
counter.Color = Color3.new(1, 1, 1)
counter.ZIndex = 1

UI.AddTab("Input monitor", function(tab)
    local display = tab:Section("Display", "Left")
    config.keyboard = display:Toggle("keyboard", "Keystrokes", true).value
    display:ColorPicker("pressed", 80 / 255, 144 / 255, 245 / 255, 0.9, function(color, alpha)
        config.color = color
        config.opacity = alpha
    end)
    config.mouse = display:Toggle("mouse", "Mouse buttons", true).value
    config.cps = display:Toggle("cps", "Clicks per second", true).value
    display:Tip("Counts physical mouse presses while the attached game has focus.")
    display:Button("Close monitor", function()
        running = false
        UI.RemoveTab("Input monitor")
    end)
    local layout = tab:Section("Layout", "Right")
    config.x = layout:SliderInt("x", "Horizontal position", 0, 7680, 28).value
    config.y = layout:SliderInt("y", "Vertical position", 0, 4320, 280).value
    config.scale = layout:SliderFloat("scale", "Scale", 0.5, 2.5, 1, "%.2f").value
end)

while running do
    local focused = isrbxactive()
    local now = tick()
    for _, cell in ipairs(cells) do
        local down = focused and iskeypressed(cell.key)
        if cell.button and down and was_focused and not cell.down then
            local history = clicks[cell.button]
            if #history < 1024 then table.insert(history, now) end
        end
        cell.down = down
        local visible = focused and (cell.button and config.mouse or not cell.button and config.keyboard)
        cell.box.Visible = visible
        cell.label.Visible = visible
        cell.box.Position = Vector2.new(config.x + cell.x * config.scale, config.y + cell.y * config.scale)
        cell.box.Size = Vector2.new(cell.width * config.scale, 36 * config.scale)
        cell.box.Color = down and config.color or Color3.fromRGB(32, 34, 40)
        cell.box.Transparency = config.opacity
        cell.label.Position = Vector2.new(config.x + (cell.x + cell.width / 2) * config.scale, config.y + (cell.y + 9) * config.scale)
        cell.label.Size = 12 * config.scale
        cell.label.Text = cell.text
    end
    for _, history in ipairs(clicks) do
        while history[1] and now - history[1] >= 1 do table.remove(history, 1) end
    end
    counter.Visible = focused and config.cps
    counter.Position = Vector2.new(config.x + 58 * config.scale, config.y + 164 * config.scale)
    counter.Size = 12 * config.scale
    counter.Text = string.format("%d L / %d R CPS", #clicks[1], #clicks[2])
    was_focused = focused
    wait()
end

for _, cell in ipairs(cells) do
    cell.box:Remove()
    cell.label:Remove()
end
counter:Remove()
