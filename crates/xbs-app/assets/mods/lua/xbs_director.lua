-- XBOX-Inspector mod: Режиссёр. Needs the GTAVI Master trainer (Insert menu, tab "Режиссёр").
local t = gta6master.trainer
local status = ""

local hour, minute = 12, 0
local speed = 1.0
local wind_deg = 90
local cycle = 1.0

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function act(name, ...)
    say(t.run(name, ...))
end

local function setopt(name, v, what)
    local ok, err = t.set(name, v)
    say(ok, err, what)
end

local function weathers()
    local ok, list = pcall(t.catalog, "weather")
    if ok and type(list) == "table" and #list > 0 then
        return list
    end
    return {}
end

local function clamp(v, lo, hi)
    if v < lo then return lo end
    if v > hi then return hi end
    return v
end

local function rad(deg)
    return (deg % 360) * 3.14159265358979 / 180
end

local function fmt_speed(v)
    return string.format("%.1f", v)
end

gta6master.register_tab("Режиссёр", function(ui)
    ui.text("Время, погода, ветер и сила таймлайна — как у постановщика.")

    ui.text("Часы и время")
    local ch, h = ui.slider_int("Час (0-23)", hour, 0, 23)
    if ch then hour = h; say(true, nil, "Час: " .. hour) end
    local cm, m = ui.slider_int("Минута (0-59)", minute, 0, 59)
    if cm then minute = m; say(true, nil, "Минута: " .. minute) end
    if ui.button("Поставить время") then act("set_clock", hour, minute) end
    if ui.button("Прибавить 1 час") then act("clock_add_hours", 1) end
    if ui.button("Прибавить 6 часов") then act("clock_add_hours", 6) end
    if ui.button("Отнять 1 час") then act("clock_add_hours", -1) end
    local cs = ui.slider_int("Скорость времени (x10, 1-300)", math.floor(speed * 10 + 0.5), 1, 300)
    if cs then
        speed = cs / 10
        if t.run("set_clock_speed", speed) then say(true, nil, "Скорость времени x" .. fmt_speed(speed)) end
    end
    if ui.button("Вернуть скорость времени") then act("restore_clock_speed") end
    local c1, f = ui.checkbox("Системные часы вместо игровых", t.enabled("follow_system_clock"))
    if c1 then setopt("follow_system_clock", f, f and "Системные часы включены" or "Системные часы выключены") end
    local c2, pc = ui.checkbox("Остановить часы", t.enabled("pause_clock"))
    if c2 then setopt("pause_clock", pc, pc and "Часы остановлены" or "Часы идут") end
    local c3, hc = ui.checkbox("Держать заданное время", t.enabled("hold_clock"))
    if c3 then setopt("hold_clock", hc, hc and ("Время держится: " .. hour .. ":" .. string.format("%02d", minute)) or "Время не держится") end

    ui.separator()
    ui.text("Погода")
    local list = weathers()
    if #list > 0 then
        for i = 1, #list do
            if ui.button("Погода: " .. tostring(list[i])) then act("set_weather", list[i]) end
        end
    else
        ui.text("Каталог погоды недоступен")
    end
    if ui.button("Случайная погода") then act("random_weather") end
    if ui.button("Вернуть погоду") then act("restore_weather") end
    local c4, hw = ui.checkbox("Держать выбранную погоду", t.enabled("hold_weather"))
    if c4 then setopt("hold_weather", hw, hw and "Погода держится" or "Погода не держится") end

    ui.separator()
    ui.text("Ветер")
    local cw, d = ui.slider_int("Направление ветра (0-359)", wind_deg, 0, 359)
    if cw then
        wind_deg = d
        if t.run("set_wind_direction", rad(wind_deg)) then say(true, nil, "Ветер: " .. wind_deg .. "°") end
    end
    if ui.button("Ветер с юга (180°)") then wind_deg = 180; act("set_wind_direction", rad(wind_deg)) end
    if ui.button("Ветер с запада (270°)") then wind_deg = 270; act("set_wind_direction", rad(wind_deg)) end

    ui.separator()
    ui.text("Сила таймлайна")
    local ct, s100 = ui.slider_int("Сила таймлайна (0-200)", math.floor(cycle * 100 + 0.5), 0, 200)
    if ct then
        cycle = s100 / 100
        if t.run("set_timecycle_strength", cycle) then say(true, nil, "Сила таймлайна: " .. fmt_speed(cycle)) end
    end
    if ui.button("Таймлайн на максимум (2.0)") then cycle = 2; act("set_timecycle_strength", cycle) end
    if ui.button("Таймлайн в ноль (0.0)") then cycle = 0; act("set_timecycle_strength", cycle) end

    if status ~= "" then ui.text(status) end
end)
