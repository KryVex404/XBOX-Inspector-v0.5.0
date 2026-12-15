-- XBOX-Inspector mod: Уличные гонки. Needs the GTAVI Master trainer (Insert menu, tab "Уличные гонки").
local t = gta6master.trainer
local status = ""

local max_speed = 120
local power = 2.0
local boost_speed = 80
local steer = 0.0
local traffic = 0

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function act(name, v, what)
    if v == nil then return end
    say(t.run(name, v), nil, what)
end

gta6master.register_tab("Уличные гонки", function(ui)
    ui.text("Разгон, скорость, нитро и ручник для дрифта. Помехи отключаются отдельно.")

    local c4, on = ui.checkbox("Нитро", t.enabled("nitro"))
    if c4 then
        local ok, err = t.set("nitro", on)
        say(ok, err, ok and (on and "Нитро включено" or "Нитро выключено") or nil)
    end

    local c5, off = ui.checkbox("Отключить помехи (трафик Density 0)", t.enabled("traffic_density"))
    if c5 then
        traffic = 0
        local ok, err = t.set("traffic_density", off)
        if ok then
            if off then
                say(t.run("set_traffic_density", 0), nil, "Помехи отключены")
            else
                say(t.run("set_traffic_density", 1), nil, "Помехи включены")
            end
        else
            say(ok, err, nil)
        end
    end

    ui.separator()
    local c1, s = ui.slider_int("Максимальная скорость, м/с", max_speed, 5, 300)
    if c1 then max_speed = s; act("set_max_speed", s, "Максимальная скорость " .. s .. " м/с") end
    local c2, p = ui.slider_int("Разгон, множитель x10", math.floor(power * 10), 5, 100)
    if c2 then
        power = p / 10
        act("set_power_increase", power, "Разгон x" .. string.format("%.1f", power))
    end
    local c3, b = ui.slider_int("Нитро, скорость рывка м/с", boost_speed, 5, 150)
    if c3 then boost_speed = b; act("boost_vehicle", b, "Рывок до " .. b .. " м/с") end

    ui.separator()
    local c6, v = ui.slider_int("Ручник для дрифта", steer, -100, 100)
    if c6 then
        steer = v / 100
        act("set_steer_bias", steer, "Увод руля " .. string.format("%+.2f", steer))
    end
    if ui.button("Ручник: включить") then act("vehicle_handbrake", true, "Ручник включён") end
    if ui.button("Ручник: выключить") then act("vehicle_handbrake", false, "Ручник выключен") end
    if ui.button("Буксовать на месте") then act("vehicle_burnout", true, "Буксование включено") end
    if ui.button("Сбросить буксование") then act("vehicle_burnout", false, "Буксование выключено") end

    if status ~= "" then ui.text(status) end
end)
