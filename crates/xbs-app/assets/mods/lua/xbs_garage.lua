-- XBOX-Inspector mod: Гараж. Needs the GTAVI Master trainer (Insert menu, tab "Гараж").
local t = gta6master.trainer
local status = ""
local catalog = {}
local spawn_distance = 6
local spawn_enter = true
local spawn_unlocked = false

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function act(name, ...)
    say(t.run(name, ...))
end

local function refresh()
    local list = t.catalog("vehicles")
    if type(list) == "table" then
        catalog = list
        say(true, nil, "Каталог: " .. tostring(#list) .. " моделей")
    else
        catalog = {}
        say(false, "пустой каталог", nil)
    end
end

local function spawn(model, distance, enter, unlocked)
    if model == nil or model == "" then
        say(t.run("spawn_vehicle", distance, enter, unlocked))
    else
        say(t.run("spawn_vehicle", model, distance, enter, unlocked))
    end
end

gta6master.register_tab("Гараж", function(ui)
    ui.text("Спавн, тюнинг и обслуживание транспорта рядом с игроком.")
    if ui.button("Обновить каталог моделей") then refresh() end
    if #catalog == 0 and ui.button("Собрать модели вокруг") then
        act("collect_nearby_vehicle_models")
    end
    ui.separator()
    local c1, d = ui.slider_int("Дистанция спавна, м", spawn_distance, 1, 50)
    if c1 then spawn_distance = d end
    local c2, e = ui.checkbox("Садиться сразу в машину", spawn_enter)
    if c2 then spawn_enter = e end
    local c3, u = ui.checkbox("Спавнить открытой (без замка)", spawn_unlocked)
    if c3 then spawn_unlocked = u end
    if ui.button("Спавнуть выбранную модель") then spawn(nil, spawn_distance, spawn_enter, spawn_unlocked) end
    if ui.button("Спавнуть (текущая модель)") then spawn("current", spawn_distance, spawn_enter, spawn_unlocked) end
    if ui.button("Отменить спавн") then act("cancel_vehicle_spawn") end
    if #catalog > 0 then
        ui.separator()
        for i = 1, #catalog do
            if ui.button(catalog[i]) then spawn(catalog[i], spawn_distance, spawn_enter, spawn_unlocked) end
        end
    end
    ui.separator()
    if ui.button("Ремонт машины") then act("repair_vehicle") end
    if ui.button("Починить все машины рядом") then act("repair_nearby_vehicles", 30) end
    if ui.button("Заправить полный бак") then act("fill_fuel") end
    if ui.button("Слить топливо") then act("empty_fuel") end
    if ui.button("Отмыть машину") then act("clean_vehicle") end
    if ui.button("Загрязнить машину") then act("dirty_vehicle") end
    ui.separator()
    if ui.button("Завести двигатель") then act("vehicle_engine", true) end
    if ui.button("Заглушить двигатель") then act("vehicle_engine", false) end
    if ui.button("Фары: обычный режим") then act("set_vehicle_lights", 0) end
    if ui.button("Фары: выключить") then act("set_vehicle_lights", 1) end
    if ui.button("Фары: включить") then act("set_vehicle_lights", 2) end
    if ui.button("Фары: постоянный свет") then act("set_vehicle_lights", 3) end
    if ui.button("Замки: снять") then act("set_door_lock", 0) end
    if ui.button("Замки: отпереть") then act("set_door_lock", 1) end
    if ui.button("Замки: запереть") then act("set_door_lock", 2) end
    if ui.button("Замки: запереть для игрока") then act("set_door_lock", 3) end
    if ui.button("Замки: игрок заперт внутри") then act("set_door_lock", 4) end
    if ui.button("Открыть двери") then act("open_doors") end
    if ui.button("Закрыть двери") then act("close_doors") end
    ui.separator()
    if ui.button("Записать машину как свою") then act("mark_vehicle_owned") end
    if ui.button("Открыть доступ (unlock)") then act("unlock_vehicle") end
    if status ~= "" then ui.text(status) end
end)
