-- XBOX-Inspector mod: Полиция под контролем. Needs the GTAVI Master trainer (Insert menu, tab "Полиция").
local t = gta6master.trainer
local status = ""

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function setopt(name, v, what) local ok, err = t.set(name, v); say(ok, err, what) end
local function runact(name, ...) local ok, err = t.run(name, ...); say(ok, err, name .. " выполнено") end

gta6master.register_tab("Полиция", function(ui)
    ui.text("Управление розыском: от полного покоя до тотальной погони.")
    ui.separator()

    -- Переключатели уровня розыска
    local changed, nw = ui.checkbox("Полный покой (розыска нет)", t.enabled("never_wanted"))
    if changed then setopt("never_wanted", nw, nw and "Розыск отключён" or "Розыск включён") end

    local c2, dw = ui.checkbox("Отключить розыск (без очистки)", t.enabled("disable_wanted"))
    if c2 then setopt("disable_wanted", dw, dw and "Розыск отключён" or "Розыск включён") end

    local c3, pi = ui.checkbox("Полиция игнорирует", t.enabled("police_ignore"))
    if c3 then setopt("police_ignore", pi, pi and "Полиция игнорирует" or "Полиция не игнорирует") end

    local c4, ei = ui.checkbox("Все игнорируют (толпа и полиция)", t.enabled("everyone_ignore"))
    if c4 then setopt("everyone_ignore", ei, ei and "Все игнорируют" or "Все не игнорируют") end

    ui.separator()

    -- Уровень розыска
    ui.text("Уровень розыска (0-5):")
    local wl = 0
    local c5, w = ui.slider_int("Установить розыск", wl, 0, 5)
    if c5 then wl = w; say(t.run("set_wanted_level", wl), nil, "Розыск " .. wl) end

    local ml = 6
    local c6, m = ui.slider_int("Максимальный розыск", ml, 0, 6)
    if c6 then ml = m; say(t.run("set_max_wanted_level", ml), nil, "Макс. розыск " .. ml) end

    if ui.button("Сбросить розыск (в ноль)") then runact("clear_wanted_level") end

    ui.separator()

    -- Патрули и случайные вызовы
    local c7, rp = ui.checkbox("Случайные патрули", t.enabled("random_police"))
    if c7 then setopt("random_police", rp, rp and "Патрули включены" or "Патрули выключены") end

    if ui.button("Тотальная погони (розыск 5, макс 6)") then
        say(t.run("set_wanted_level", 5), nil, "Установлен розыск 5")
        say(t.run("set_max_wanted_level", 6), nil, "Установлен макс. розыск 6")
    end

    if ui.button("Полный мир (розыск 0, покой)") then
        say(t.run("clear_wanted_level"), nil, "Розыск сброшен")
        say(t.run("set_wanted_level", 0), nil, "Розыск 0")
    end

    ui.separator()

    -- Тряска камеры
    ui.text("Тряска камеры (0 — нет, 5 — максимум):")
    local shake = 0
    local c8, s = ui.slider_int("Тряска камеры", shake, 0, 5)
    if c8 then shake = s; say(t.run("set_camera_shake", shake), nil, "Тряска " .. shake) end

    if status ~= "" then ui.text(status) end
end)
