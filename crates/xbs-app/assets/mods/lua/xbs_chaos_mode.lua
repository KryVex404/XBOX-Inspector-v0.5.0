-- XBOX-Inspector mod: Хаос-режим. Needs the GTAVI Master trainer (Insert menu, tab "Хаос-режим").
local t = gta6master.trainer
local status = ""
local radius = 80
local shake = 2.0
local wanted = 3
local scale = 1.0

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function act(name, what)
    local ok, err = t.run(name, what)
    if ok then
        say(true, nil, what and (what .. ": " .. name) or name)
    else
        say(nil, err, name)
    end
end

local function opt(name, on, what)
    say(t.set(name, on), nil, on and what or (what .. " — выкл"))
end

gta6master.register_tab("Хаос-режим", function(ui)
    ui.text("Полный хаос на дороге: взрывы машин, паника пешеходов, тряска камеры и случайный розыск.")
    local r1, r = ui.slider_int("Радиус взрыва машин, м", radius, 5, 300)
    if r1 then radius = r end
    local r2, s = ui.slider_int("Тряска камеры (амплитуда x10)", 20, 0, 50)
    if r2 then shake = s / 10 end
    local r3, w = ui.slider_int("Уровень розыска", wanted, 0, 5)
    if r3 then wanted = w end
    local r4, ts = ui.slider_int("Скорость времени (x100)", 100, 10, 100)
    if r4 then scale = ts / 100 end
    ui.separator()
    if ui.button("Взрывы машин вокруг") then act("explode_nearby_vehicles", radius) end
    if ui.button("Подбросить машины вокруг") then act("launch_nearby_vehicles", radius) end
    if ui.button("Взрыв впереди") then act("explosion_ahead") end
    ui.separator()
    local c1, on = ui.checkbox("Паника пешеходов (бегут)", t.enabled("random_peds_flee"))
    if c1 then opt("random_peds_flee", on, "Паника пешеходов") end
    local c2, on2 = ui.checkbox("Случайные патрули вокруг", t.enabled("random_police"))
    if c2 then opt("random_police", on2, "Случайные патрули") end
    ui.separator()
    if ui.button("Случайный розыск") then act("set_wanted_level", wanted) end
    if ui.button("Тряска камеры") then act("set_camera_shake", shake) end
    if ui.button("Убрать тряску камеры") then act("stop_camera_shake") end
    local c3, on3 = ui.slider_int("Скорость времени", 100, 10, 100)
    if c3 then act("set_time_scale", c3 / 100) end
    if ui.button("Вернуть скорость времени") then act("restore_time_scale") end
    if status ~= "" then ui.text(status) end
end)
