-- XBOX-Inspector mod: Чит-коды. Needs the GTAVI Master trainer (Insert menu, tab "Чит-коды").
-- The game's own cheat codes live in its encrypted scripts and have no engine route, so this
-- card gives the same effects through the trainer, at any point of the story.
local t = gta6master.trainer
local status = ""

local toggles = {
    { "invincibility", "Бессмертие" },
    { "infinite_ammo", "Бесконечные патроны" },
    { "infinite_ammo_clip", "Без перезарядки" },
    { "never_wanted", "Полиция не ищет" },
    { "infinite_stamina", "Бесконечная выносливость" },
    { "fast_run", "Быстрый бег" },
    { "no_ragdoll", "Не падать" },
    { "infinite_breath", "Бесконечный воздух под водой" },
    { "one_shot_kill", "Убийство с одного выстрела" },
    { "vehicle_invincible", "Неуязвимая машина" },
    { "nitro", "Нитро в машине" },
    { "drunk_effect", "Пьяный режим" },
}

local function try(ok, err, what) status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err)) end

local function setopt(name, v, what) local ok, err = t.set(name, v); try(ok, err, what) end

gta6master.register_tab("Чит-коды", function(ui)
    ui.text("Галочка включает чит сразу. Закройте меню (Esc или Insert) и играйте.")
    ui.text("Кнопки ниже срабатывают один раз при нажатии.")
    for _, row in ipairs(toggles) do
        local name, label = row[1], row[2]
        if t.available(name) then
            local changed, on = ui.checkbox(label, t.enabled(name))
            if changed then setopt(name, on, label .. (on and ": вкл" or ": выкл")) end
        end
    end
    ui.separator()
    if ui.button("+ $250 000") then try(t.run("add_cash", 250000)) end
    if ui.button("+ $1 000 000") then try(t.run("add_cash", 1000000)) end
    if ui.button("Полная броня") then try(t.run("refill_armour")) end
    if ui.button("Всё здоровье") then try(t.run("restore_health")) end
    if ui.button("Лучший набор оружия") then try(t.run("give_largest_weapon_collection")) end
    if ui.button("Высокий прыжок (подбросить вверх)") then try(t.run("launch_upward")) end
    if ui.button("Низкая гравитация") then try(t.run("set_gravity_level", 2)) end
    if ui.button("Обычная гравитация") then try(t.run("set_gravity_level", 0)) end
    if ui.button("Снять розыск") then try(t.run("clear_wanted_level")) end
    if ui.button("Сменить погоду") then try(t.run("random_weather")) end
    if status ~= "" then ui.text(status) end
end)
