-- XBOX-Inspector mod: Атлет и режим тела. Тренировка выносливости и темпа бега.
local t = gta6master.trainer
local status = ""

local move_rate = 1.5
local sweat = 60
local depletion = 0
local recharge = 5
local auto_sweat = false

local function say(ok, err, what)
    status = ok and (what or "Готово") or ("Нельзя сейчас: " .. tostring(err))
end

local function setopt(name, v, what)
    local ok, err = t.set(name, v)
    say(ok, err, what)
end

gta6master.register_tab("Атлет и режим тела", function(ui)
    ui.text("Режим тела: выносливость, темп бега, потливость и модификаторы усталости.")

    local c1, inf = ui.checkbox("Бесконечная выносливость", t.enabled("infinite_stamina"))
    if c1 then setopt("infinite_stamina", inf, inf and "Выносливость бесконечна" or "Выносливость обычная") end

    local c2, foc = ui.checkbox("Бесконечный фокус", t.enabled("infinite_focus"))
    if c2 then setopt("infinite_focus", foc, foc and "Фокус бесконечен" or "Фокус обычный") end

    local c3, fr = ui.checkbox("Быстрый бег", t.enabled("fast_run"))
    if c3 then setopt("fast_run", fr, fr and "Быстрый бег включён" or "Быстрый бег выключен") end

    local c4, aw = ui.checkbox("Авто-ходьба", t.enabled("auto_walk"))
    if c4 then setopt("auto_walk", aw, aw and "Авто-ходьба включена" or "Авто-ходьба выключена") end

    local c5, sa = ui.checkbox("Отключить особую способность", t.enabled("disable_special_ability"))
    if c5 then setopt("disable_special_ability", sa, sa and "Особая способность отключена" or "Особая способность включена") end

    ui.separator()
    ui.text("Темп движения (работает при быстром беге):")
    local c6, mr = ui.slider_int("Множитель скорости бега (x100)", math.floor(move_rate * 100), 20, 500)
    if c6 then
        move_rate = mr / 100
        say(t.run("set_move_rate", move_rate), nil, "Темп движения x" .. string.format("%.2f", move_rate))
    end

    ui.separator()
    ui.text("Потливость:")
    local c7, sw = ui.slider_int("Уровень потливости", sweat, 0, 100)
    if c7 then
        sweat = sw
        say(t.run("set_sweat", sweat), nil, "Потливость " .. sweat)
    end
    local c8, asw = ui.checkbox("Держать потливость", auto_sweat)
    if c8 then auto_sweat = asw; say(true, nil, asw and "Потливость будет поддерживаться" or "Поддержка потливости снята") end

    ui.separator()
    ui.text("Модификаторы выносливости:")
    local c9, dep = ui.slider_int("Расход выносливости (0-5)", depletion, 0, 5)
    if c9 then
        depletion = dep
        say(t.run("set_stamina_modifiers", depletion, recharge), nil,
            "Расход x" .. depletion .. ", восстановление x" .. recharge)
    end
    local c10, rec = ui.slider_int("Восстановление выносливости (0-5)", recharge, 0, 5)
    if c10 then
        recharge = rec
        say(t.run("set_stamina_modifiers", depletion, recharge), nil,
            "Расход x" .. depletion .. ", восстановление x" .. recharge)
    end

    ui.separator()
    if ui.button("Полностью восстановить выносливость") then
        say(t.run("restore_stamina"), nil, "Выносливость восстановлена")
    end
    if ui.button("Сбросить модификаторы выносливости") then
        say(t.run("reset_stamina_modifiers"), nil, "Модификаторы сброшены")
    end
    if ui.button("Выйти из застревания") then
        say(t.run("get_unstuck"), nil, "Готово")
    end

    if auto_sweat then
        local c11, sw2 = ui.slider_int("Целевая потливость", sweat, 0, 100)
        if c11 then sweat = sw2 end
    end

    if status ~= "" then ui.text(status) end
end)

gta6master.on_tick(2000, function()
    if auto_sweat then
        t.run("set_sweat", sweat)
    end
end)
