-- XBOX-Inspector mod: Выживание. Needs the GTAVI Master trainer (Insert menu, tab "Выживание").
local t = gta6master.trainer
local status = ""
local max_health = 10000
local recharge = 5
local auto_on = false

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function setopt(name, v, what) local ok, err = t.set(name, v); say(ok, err, what) end

gta6master.register_tab("Выживание", function(ui)
    ui.text("Жёсткий режим выживания: запас здоровья, автолечение и защита от воздуха и витальных.")
    ui.separator()

    local c1, mh = ui.slider_int("Максимум здоровья", max_health, 100, 10000)
    if c1 then max_health = mh; say(t.run("set_max_health", mh), nil, "Максимум здоровья " .. mh) end

    local c2, rc = ui.slider_int("Скорость восстановления (множитель)", recharge, 0, 20)
    if c2 then recharge = rc; say(t.run("set_health_recharge", rc), nil, "Восстановление x" .. rc) end

    ui.separator()

    local c3, ah = ui.checkbox("Автолечение", t.enabled("auto_heal"))
    if c3 then auto_on = ah; setopt("auto_heal", ah, ah and "Автолечение включено" or "Автолечение выключено") end

    local c4, kv = ui.checkbox("Держать витальные показатели", t.enabled("keep_vitals"))
    if c4 then setopt("keep_vitals", kv, kv and "Витальные держатся" or "Витальные выключены") end

    local c5, ib = ui.checkbox("Бесконечное дыхание (под водой)", t.enabled("infinite_breath"))
    if c5 then setopt("infinite_breath", ib, ib and "Дыхание включено" or "Дыхание выключено") end

    local c6, st = ui.checkbox("Бесконечная выносливость", t.enabled("infinite_stamina"))
    if c6 then setopt("infinite_stamina", st, st and "Выносливость включена" or "Выносливость выключена") end

    local c7, nr = ui.checkbox("Без рэгдолла (не падать в нокаут)", t.enabled("no_ragdoll"))
    if c7 then setopt("no_ragdoll", nr, nr and "Рэгдолл выключен" or "Рэгдолл включен") end

    local c8, aw = ui.checkbox("Автоходьба", t.enabled("auto_walk"))
    if c8 then setopt("auto_walk", aw, aw and "Автоходьба включена" or "Автоходьба выключена") end

    ui.separator()

    if ui.button("Восстановить здоровье") then say(t.run("restore_health")) end
    if ui.button("Восстановить витальные показатели") then say(t.run("restore_vitals")) end
    if ui.button("Всё сразу (здоровье, витальные, выносливость)") then
        say(t.run("restore_health"), nil, "Здоровье восстановлено")
        say(t.run("restore_vitals"), nil, "Витальные восстановлены")
        say(t.run("restore_stamina"), nil, "Выносливость восстановлена")
    end

    if status ~= "" then ui.text(status) end
end)
