-- XBOX-Inspector mod: Призрак. Needs the GTAVI Master trainer (Insert menu, tab "Призрак").
local t = gta6master.trainer
local opacity = 0
local status = ""

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function setopt(name, v, what) local ok, err = t.set(name, v); say(ok, err, what) end

gta6master.register_tab("Призрак", function(ui)
    ui.text("Полная неуязвимость и скрытность: никто не видит и не замечает игрока.")
    local c1, inv = ui.checkbox("Полная неуязвимость", t.enabled("invincibility"))
    if c1 then setopt("invincibility", inv, on and "Неуязвимость включена" or "Неуязвимость выключена") end
    local c2, nd = ui.checkbox("Урон проходит мимо (ноль урона)", t.enabled("no_damage"))
    if c2 then setopt("no_damage", nd, "Готово") end
    local c3, iv = ui.checkbox("Невидимость", t.enabled("invisible"))
    if c3 then setopt("invisible", iv, "Готово") end
    local c4, op = ui.checkbox("Прозрачность тела", t.enabled("no_ragdoll"))
    if c4 then setopt("no_ragdoll", op, "Готово") end
    local c5, nw = ui.checkbox("Никогда не быть в розыске", t.enabled("never_wanted"))
    if c5 then setopt("never_wanted", nw, "Готово") end
    local c6, pi = ui.checkbox("Полицейские игнорируют", t.enabled("police_ignore"))
    if c6 then setopt("police_ignore", pi, "Готово") end
    local c7, vi = ui.checkbox("Невидимая машина", t.enabled("vehicle_invisible"))
    if c7 then setopt("vehicle_invisible", vi, "Готово") end
    local c8, bt = ui.checkbox("Непробиваемые шины", t.enabled("bulletproof_tyres"))
    if c8 then setopt("bulletproof_tyres", bt, "Готово") end
    local c9, od = ui.checkbox("Бьют только по игроку", t.enabled("only_player_damage"))
    if c9 then setopt("only_player_damage", od, "Готово") end
    ui.separator()
    local s1, a = ui.slider_int("Прозрачность тела (0 - невидим, 255 - обычный)", opacity, 0, 255)
    if s1 then opacity = a; say(t.run("set_opacity", a), nil, "Прозрачность " .. a) end
    if ui.button("Включить весь режим «Призрак»") then
        local all = { "invincibility", "no_damage", "invisible", "never_wanted", "police_ignore", "vehicle_invisible", "bulletproof_tyres", "only_player_damage" }
        local bad = ""
        for i = 1, #all do
            local ok, err = t.set(all[i], true)
            if not ok then bad = bad .. all[i] .. " " end
        end
        say(bad == "", nil, bad == "" and "Режим «Призрак» включён" or ("Часть не включилась: " .. bad))
    end
    if ui.button("Сбросить розыск") then say(t.run("clear_wanted_level")) end
    if ui.button("Сбросить всё (выключить режим)") then
        local all = { "invincibility", "no_damage", "invisible", "never_wanted", "police_ignore", "vehicle_invisible", "bulletproof_tyres", "only_player_damage" }
        local bad = ""
        for i = 1, #all do
            local ok, err = t.set(all[i], false)
            if not ok then bad = bad .. all[i] .. " " end
        end
        say(bad == "", nil, bad == "" and "Режим «Призрак» выключен" or ("Часть не выключилась: " .. bad))
    end
    if status ~= "" then ui.text(status) end
end)
