local t = gta6master.trainer
local status = ""
local clone_count = 0
local auto_clone = false
local clone_interval = 2000
local last_clone = 0

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function setopt(name, v, what) local ok, err = t.set(name, v); say(ok, err, what) end

local function do_clone()
    local ok, err = t.run("clone_player")
    if ok then
        clone_count = clone_count + 1
        say(true, nil, "Клон создан. Всего клонов: " .. clone_count)
    else
        say(false, err, nil)
    end
end

local function do_spawn_and_clone()
    local ok, err = t.run("spawn_ped", "0x00000000")
    if ok then
        say(true, nil, "NPC призван")
        do_clone()
    else
        say(false, err, nil)
    end
end

local function do_delete_all()
    local ok, err = t.run("delete_spawned_peds")
    if ok then
        clone_count = 0
        say(true, nil, "Все призывы удалены")
    else
        say(false, err, nil)
    end
end

local function do_set_relation(points)
    local ok, err = t.run("set_relationship", points)
    say(ok, err, "Отношения установлены на " .. points)
end

local function do_set_record(char, level)
    local ok, err = t.run("set_criminal_record", char, level)
    say(ok, err, "Судимость: " .. char .. " = " .. level)
end

local function do_set_attr(char, attr, val)
    local ok, err = t.run("set_attributes", char, attr, val)
    say(ok, err, "Атрибут " .. attr .. " для " .. char .. " = " .. val)
end

gta6master.register_tab("Отряд клонов", function(ui)
    ui.text("Армия двойников: клонируйте игрока, призываете NPC и управляете отношением.")

    ui.separator()
    ui.text("Клонирование")

    local c1, on = ui.checkbox("Автоматическое клонирование (каждые 2 сек)", auto_clone)
    if c1 then auto_clone = on; say(true, nil, on and "Автоклон включён" or "Автоклон выключен") end

    local c2, ms = ui.slider_int("Интервал автоклона (мс)", clone_interval, 1000, 10000)
    if c2 then clone_interval = ms end

    if ui.button("Клонировать игрока") then
        do_clone()
    end

    if ui.button("Клонировать x5") then
        local success = 0
        for i = 1, 5 do
            local ok, err = t.run("clone_player")
            if ok then success = success + 1; clone_count = clone_count + 1 end
        end
        say(success > 0, nil, "Клонировано " .. success .. " из 5. Всего: " .. clone_count)
    end

    ui.separator()
    ui.text("Призыв NPC")

    if ui.button("Призвать NPC") then
        local ok, err = t.run("spawn_ped", "0x00000000")
        say(ok, err, "NPC призван")
    end

    if ui.button("Призвать + клонировать") then
        do_spawn_and_clone()
    end

    if ui.button("Удалить всех призывов") then
        do_delete_all()
    end

    ui.separator()
    ui.text("Управление отрядом")

    if ui.button("Дружелюбие 100 (союзники)") then
        do_set_relation(100)
    end

    if ui.button("Нейтралитет 50") then
        do_set_relation(50)
    end

    if ui.button("Враждебность 0 (враги)") then
        do_set_relation(0)
    end

    ui.separator()
    ui.text("Характеристики и судимость")

    if ui.button("Установить судимость: игрок = 0") then
        do_set_record("player", 0)
    end

    if ui.button("Установить судимость: игрок = 5") then
        do_set_record("player", 5)
    end

    if ui.button("Атрибуты: здоровье = 200") then
        do_set_attr("player", "health", 200)
    end

    if ui.button("Атрибуты: скорость бега = 1.5") then
        do_set_attr("player", "move_rate", 1.5)
    end

    ui.separator()
    ui.text("Защита")

    local c3, kw = ui.checkbox("Сохранять оружие при смерти", t.enabled("keep_weapons_on_death"))
    if c3 then setopt("keep_weapons_on_death", kw, kw and "Оружие сохраняется" or "Оружие теряется") end

    local c4, inv = ui.checkbox("Бессмертие для отряда", t.enabled("invincibility"))
    if c4 then setopt("invincibility", inv, inv and "Бессмертие включено" or "Бессмертие выключено") end

    local c5, never = ui.checkbox("Никто не хочет вас арестовать", t.enabled("never_wanted"))
    if c5 then setopt("never_wanted", never, never and "Розыск отключён" or "Розыск включён") end

    local c6, ignore = ui.checkbox("Все игнорируют игрока", t.enabled("everyone_ignore"))
    if c6 then setopt("everyone_ignore", ignore, ignore and "Иgnore включён" or "Иgnore выключен") end

    ui.separator()

    if status ~= "" then
        ui.text(status)
    end
end)

gta6master.on_tick(100, function()
    if auto_clone and clone_count < 20 then  -- at most 20 clones (each one is a full ped)
        local now = os.clock()
        if now - last_clone >= clone_interval / 1000 then
            last_clone = now
            do_clone()
        end
    end
end)
