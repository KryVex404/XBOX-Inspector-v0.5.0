-- XBOX-Inspector mod: Фоторежим. Needs the GTAVI Master trainer (Insert menu, tab "Фоторежим").
local t = gta6master.trainer
local hour, minute = 12, 0
local weather = ""
local shake = 0
local opacity = 255
local strength = 1
local status = ""

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function setopt(name, v, what) local ok, err = t.set(name, v); say(ok, err, what) end
local function act(name, ...) local ok, err = t.run(name, ...); say(ok, err, name .. " выполнено") end

local function weather_list()
    local out = {}
    local ok = pcall(function()
        local c = t.catalog("weather")
        if type(c) == "table" then
            for i = 1, #c do out[#out + 1] = tostring(c[i]) end
        end
    end)
    if not ok then out = {} end
    return out
end

gta6master.register_tab("Фоторежим", function(ui)
    ui.text("Заморозка мира, время и погода, чистый кадр для скриншота.")

    local c1, on = ui.checkbox("Заморозить мир", t.enabled("pause_game"))
    if c1 then setopt("pause_game", on, on and "Мир заморожен" or "Мир снова живёт") end

    local c2, clk = ui.checkbox("Фиксированное время", t.enabled("hold_clock"))
    if c2 then setopt("hold_clock", clk, clk and ("Время удерживается: " .. hour .. ":" .. string.format("%02d", minute)) or "Время свободно") end
    local h2, h = ui.slider_int("Час", hour, 0, 23)
    if h2 then hour = h; say(true, nil, "Час " .. h) end
    local m2, m = ui.slider_int("Минута", minute, 0, 59)
    if m2 then minute = m; say(true, nil, "Минута " .. m) end
    if ui.button("Поставить это время") then
        if t.enabled("hold_clock") then setopt("hold_clock", true, "Время " .. hour .. ":" .. string.format("%02d", minute))
        else say(act("set_clock", hour, minute), nil, "Время " .. hour .. ":" .. string.format("%02d", minute)) end
    end

    local list = weather_list()
    local c3, wx = ui.checkbox("Фиксированная погода", t.enabled("hold_weather"))
    if c3 then
        if #list > 0 and weather == "" then weather = list[1] end
        setopt("hold_weather", wx and (#list == 0 or weather ~= "") or not wx, wx and "Погода удерживается" or "Погода свободна")
    end
    if #list > 0 then
        local c4, i = ui.slider_int("Погода (индекс в списке)", 0, 0, #list - 1)
        if c4 then weather = list[i + 1]; say(true, nil, "Погода: " .. tostring(weather)) end
    end
    if ui.button("Поставить эту погоду") then
        if #list == 0 then say(false, "список погоды пуст", nil)
        elseif t.enabled("hold_weather") then setopt("hold_weather", true, "Погода: " .. tostring(weather))
        else say(act("set_weather", weather), nil, "Погода: " .. tostring(weather)) end
    end
    if ui.button("Снять переопределение погоды") then act("clear_weather_override") end

    ui.separator()
    local c5, fp = ui.checkbox("Вид от первого лица", t.enabled("first_person"))
    if c5 then setopt("first_person", fp, fp and "Вид от первого лица" or "Обычный вид") end
    local c6, inv = ui.checkbox("Невидимость", t.enabled("invisible"))
    if c6 then setopt("invisible", inv, inv and "Персонаж скрыт" or "Персонаж виден") end
    local s2, a = ui.slider_int("Прозрачность персонажа", opacity, 0, 255)
    if s2 then opacity = a; say(true, nil, "Прозрачность " .. a) end
    if ui.button("Применить прозрачность") then act("set_opacity", opacity) end

    local s3, s = ui.slider_int("Сила времени суток (0-2)", strength, 0, 2)
    if s3 then strength = s; say(true, nil, "Сила времени " .. s) end
    if ui.button("Применить силу времени суток") then act("set_timecycle_strength", strength) end

    local s4, k = ui.slider_int("Тряска камеры (0-5)", shake, 0, 5)
    if s4 then shake = k; say(true, nil, "Тряска " .. k) end
    if ui.button("Задать тряску камеры") then act("set_camera_shake", shake) end
    if ui.button("Убрать тряску камеры") then act("stop_camera_shake") end

    ui.separator()
    if ui.button("Скриншот: убрать эффекты экрана") then act("clear_screen_effects") end
    if status ~= "" then ui.text(status) end
end)
