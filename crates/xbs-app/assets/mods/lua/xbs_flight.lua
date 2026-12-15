-- XBOX-Inspector mod: Свободный полёт. Needs the GTAVI Master trainer (Insert menu, tab "Полёт").
local t = gta6master.trainer
local speed = 10
local status = ""

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function setopt(name, v, what) local ok, err = t.set(name, v); say(ok, err, what) end

gta6master.register_tab("Полёт", function(ui)
    ui.text("Как лететь: поставьте галочку ниже, затем ЗАКРОЙТЕ меню (Esc или Insert).")
    ui.text("W / S - вперёд / назад (куда смотрит камера), A / D - влево / вправо")
    ui.text("Пробел - вверх, Ctrl - вниз, Shift - в 3 раза быстрее. При открытом меню полёт стоит.")
    local changed, on = ui.checkbox("Свободный полёт (сквозь стены)", t.enabled("noclip"))
    if changed then setopt("noclip", on, on and "Полёт включён" or "Полёт выключен") end
    local c2, inv = ui.checkbox("Невидимость", t.enabled("invisible"))
    if c2 then setopt("invisible", inv, "Готово") end
    local c3, god = ui.checkbox("Бессмертие во время полёта", t.enabled("invincibility"))
    if c3 then setopt("invincibility", god, "Готово") end
    local c4, s = ui.slider_int("Скорость полёта", speed, 1, 100)
    if c4 then speed = s; say(t.run("set_noclip_speed", s), nil, "Скорость " .. s) end
    ui.separator()
    if ui.button("Вверх на 50 м") then say(t.run("teleport_up", 50)) end
    if ui.button("Под карту на 30 м") then say(t.run("teleport_down", 30)) end
    if ui.button("К метке на карте") then say(t.run("teleport_to_waypoint")) end
    if ui.button("Вернуться (отменить телепорт)") then say(t.run("undo_teleport")) end
    if ui.button("Выбраться, если застрял") then say(t.run("get_unstuck")) end
    if status ~= "" then ui.text(status) end
end)
