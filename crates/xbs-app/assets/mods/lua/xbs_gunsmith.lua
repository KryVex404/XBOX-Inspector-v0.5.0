-- XBOX-Inspector mod: Оружейник. Needs the GTAVI Master trainer (Insert menu, вкладка "Оружейник").
local t = gta6master.trainer
local status = ""

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function runact(name, what, ...)
    say(t.run(name, ...), nil, what)
end

gta6master.register_tab("Оружейник", function(ui)
    ui.text("Арсенал: выдача оружия, боезапас по типам, точность и коллекции.")

    local weapons = t.catalog("weapons") or {}
    local ammo_types = t.catalog("ammo_types") or {}
    local collections = t.catalog("weapon_collections") or {}

    ui.text("Оружия в каталоге: " .. tostring(#weapons) ..
            " | Типов патронов: " .. tostring(#ammo_types) ..
            " | Коллекций: " .. tostring(#collections))

    local weapon_pick, weapon_idx = ui.slider_int("Номер оружия в каталоге", weapon_idx or 1, 1, math.max(1, #weapons))
    local weapon_name = weapons[weapon_idx]
    if weapon_name then ui.text("Выбрано: " .. tostring(weapon_name)) end

    local ammo_pick, ammo = ui.slider_int("Боезапас при выдаче", ammo or 30, 1, 999)
    local type_pick, type_idx = ui.slider_int("Номер типа патронов", type_idx or 1, 1, math.max(1, #ammo_types))
    local type_name = ammo_types[type_idx]
    if type_name then ui.text("Тип патронов: " .. tostring(type_name)) end
    local amount_pick, amount = ui.slider_int("Количество патронов типа", amount or 500, 0, 9999)
    local acc_pick, accuracy = ui.slider_int("Точность", accuracy or 100, 0, 100)
    local coll_pick, coll_idx = ui.slider_int("Номер коллекции", coll_idx or 1, 1, math.max(1, #collections))
    local coll_name = collections[coll_idx]
    if coll_name then ui.text("Коллекция: " .. tostring(coll_name)) end

    ui.separator()
    ui.text("Выдача и экипировка")
    if ui.button("Выдать выбранное оружие") then
        if weapon_name then runact("acquire_weapon", "Оружие выдано: " .. tostring(weapon_name), weapon_name, ammo)
        else say(nil, "пустой каталог оружия") end
    end
    if ui.button("Взять в руки выбранное") then
        if weapon_name then runact("equip_weapon", "Оружие в руках: " .. tostring(weapon_name), weapon_name)
        else say(nil, "пустой каталог оружия") end
    end
    if ui.button("Первое оружие из каталога") then
        if weapons[1] then runact("acquire_weapon", "Выдано первое оружие", weapons[1], ammo)
        else say(nil, "пустой каталог оружия") end
    end
    ui.separator()

    ui.text("Боезапас")
    if ui.button("Пополнить боезапас выбранного типа") then
        if type_name then runact("set_ammo_by_type", "Патроны: " .. tostring(type_name) .. " = " .. tostring(amount), type_name, amount)
        else say(nil, "пустой каталог типов патронов") end
    end
    if ui.button("Дозарядить лучший ствол") then runact("fill_best_weapon_clip", "Обойма пополнена") end
    if ui.button("Бесконечные патроны (вкл/выкл)") then
        local c, on = t.enabled("infinite_ammo")
        say(t.set("infinite_ammo", not on), nil, (not on) and "Бесконечные патроны включены" or "Бесконечные патроны выключены")
    end
    if ui.button("Спрятать оружие на персонаже") then runact("hide_carried_weapons", "Оружие скрыто") end
    ui.separator()

    ui.text("Коллекции и точность")
    if ui.button("Выдать выбранную коллекцию") then
        if coll_name then runact("give_weapon_collection", "Коллекция выдана: " .. tostring(coll_name), coll_name)
        else say(nil, "пустой каталог коллекций") end
    end
    if ui.button("Выдать самую большую коллекцию") then runact("give_largest_weapon_collection", "Крупнейшая коллекция выдана") end
    if ui.button("Установить точность") then runact("set_accuracy", "Точность: " .. tostring(accuracy), accuracy) end

    if status ~= "" then ui.text(status) end
end)
