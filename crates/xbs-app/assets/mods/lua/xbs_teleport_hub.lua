-- XBOX-Inspector mod: Телепорт-хаб. Нужен трейнер GTAVI Master (Insert, вкладка "Телепорт-хаб").
local t = gta6master.trainer
local status = ""

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function doact(name, ...)
    say(t.run(name, ...))
end

local function setopt(name, v, what)
    say(t.set(name, v), nil, what)
end

local function runopt(name)
    say(t.run(name))
end

gta6master.register_tab("Телепорт-хаб", function(ui)
    ui.text("Быстрые перемещения, координаты, сохранённые точки и отмена телепорта.")
    ui.separator()

    ui.text("Быстрые перемещения")
    local _, fwd50 = ui.slider_int("Вперёд, метров", 50, 1, 500)
    if ui.button("Вперёд") then doact("teleport_forward", fwd50) end
    local _, up50 = ui.slider_int("Вверх, метров", 50, 1, 500)
    if ui.button("Вверх") then doact("teleport_up", up50) end
    local _, down50 = ui.slider_int("Вниз, метров", 50, 1, 500)
    if ui.button("Вниз") then doact("teleport_down", down50) end
    if ui.button("К метке на карте") then runopt("teleport_to_waypoint") end
    ui.separator()

    ui.text("Поворот")
    local _, heading = ui.slider_int("Курс, градусов", 0, 0, 359)
    if ui.button("Повернуть по курсу") then doact("set_heading", heading) end
    ui.separator()

    ui.text("Телепорт по координатам")
    local _, x = ui.slider_int("Координата X", 0, -100000, 100000)
    local _, y = ui.slider_int("Координата Y", 0, -100000, 100000)
    local _, z = ui.slider_int("Координата Z", 0, -100000, 100000)
    if ui.button("Телепорт к координатам") then doact("teleport_to", x, y, z) end
    ui.separator()

    ui.text("Сохранённые точки")
    local _, name = ui.slider_int("Номер точки", 1, 1, 99)
    if ui.button("Сохранить текущее место") then doact("save_location", "точка_" .. name) end
    if ui.button("Перейти к точке") then doact("teleport_to_location", "точка_" .. name) end
    if ui.button("Удалить точку") then doact("delete_location", "точка_" .. name) end
    ui.separator()

    ui.text("Отмена и метка")
    if ui.button("Вернуться (отменить телепорт)") then runopt("undo_teleport") end
    if ui.button("Отменить текущий телепорт") then runopt("cancel_teleport") end
    if ui.button("Снять метку с карты") then runopt("clear_waypoint") end
    local c1, aw = ui.checkbox("Авто-телепорт к метке", t.enabled("auto_waypoint"))
    if c1 then setopt("auto_waypoint", aw, aw and "Авто-телепорт включён" or "Авто-телепорт выключен") end

    if status ~= "" then ui.text(status) end
end)
