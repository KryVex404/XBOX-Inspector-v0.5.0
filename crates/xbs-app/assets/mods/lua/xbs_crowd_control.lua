-- XBOX-Inspector mod: Улица без толпы. Нужен трейнер GTAVI Master (Insert, вкладка «Улица без толпы»).
local t = gta6master.trainer
local traffic = 100
local peds = 100
local ambient = 100
local radius = 60
local status = ""

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function setopt(name, v, what) local ok, err = t.set(name, v); say(ok, err, what) end

local function runact(name, v, what) local ok, err = t.run(name, v); say(ok, err, what) end

local function density(name, v, label)
    local on = t.enabled(name)
    if v > 0 and not on then setopt(name, true) end
    local ok, err = t.run("set_" .. name, v / 100)
    if ok then status = label .. ": " .. (v / 100) .. "x"
    else say(false, err, label) end
    if v == 0 and on then setopt(name, false) end
end

local function empty_city()
    local a, b = t.set("traffic_density", true)
    local c, d = t.set("pedestrian_density", true)
    local e, f = t.set("ambient_density", true)
    local g, h = t.run("set_traffic_density", 0)
    local i, j = t.run("set_pedestrian_density", 0)
    if not (a and c and e and g and i) then
        say(false, b or d or f or h or j, "Пустой город")
        return
    end
    status = "Пустой город: трафик и пешеходы на нуле"
end

local function full_city()
    local a, b = t.set("traffic_density", true)
    local c, d = t.set("pedestrian_density", true)
    local e, f = t.set("ambient_density", true)
    local g, h = t.run("set_traffic_density", 3)
    local i, j = t.run("set_pedestrian_density", 3)
    if not (a and c and e and g and i) then
        say(false, b or d or f or h or j, "Мегаполис")
        return
    end
    status = "Мегаполис: трафик и пешеходы 2.0x"
end

gta6master.register_tab("Улица без толпы", function(ui)
    ui.text("Плотность машин и пешеходов, пустой город или мегаполис, зачистка района.")
    local c1, on = ui.checkbox("Плотность трафика (вкл/выкл)", t.enabled("traffic_density"))
    if c1 then setopt("traffic_density", on, on and "Трафик включён" or "Трафик выключен") end
    local c2, v = ui.slider_int("Плотность трафика", traffic, 0, 300)
    if c2 then traffic = v; density("traffic_density", v, "Трафик") end
    local c3, on2 = ui.checkbox("Плотность пешеходов (вкл/выкл)", t.enabled("pedestrian_density"))
    if c3 then setopt("pedestrian_density", on2, on2 and "Пешеходы включены" or "Пешеходы выключены") end
    local c4, v2 = ui.slider_int("Плотность пешеходов", peds, 0, 300)
    if c4 then peds = v2; density("pedestrian_density", v2, "Пешеходы") end
    local c5, on3 = ui.checkbox("Народная активность (вкл/выкл)", t.enabled("ambient_density"))
    if c5 then setopt("ambient_density", on3, on3 and "Активность включена" or "Активность выключена") end
    ui.separator()
    if ui.button("Пустой город (трафик и пешеходы = 0)") then empty_city() end
    if ui.button("Мегаполис (трафик и пешеходы = 3x)") then full_city() end
    local c7, run = ui.checkbox("Пешеходы в панике от игрока", t.enabled("random_peds_flee"))
    if c7 then setopt("random_peds_flee", run, run and "Паника включена" or "Паника выключена") end
    ui.separator()
    local c8, r = ui.slider_int("Радиус зачистки, м", radius, 5, 300)
    if c8 then radius = r end
    if ui.button("Зачистить район (убрать людей)") then runact("clear_area", radius, "Район зачищен, радиус " .. radius) end
    if ui.button("Убрать всех spawned-пешеходов") then runact("delete_spawned_peds") end
    if status ~= "" then ui.text(status) end
end)
