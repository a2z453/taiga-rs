-- TaigaRS Quick Watch. Loaded only by the app's ani-cli process.
local mp = require "mp"
local assdraw = require "mp.assdraw"
local osd = mp.create_osd_overlay("ass-events")
local get, num, flag = mp.get_property, mp.get_property_number, mp.get_property_bool
local min, max, floor = math.min, math.max, math.floor
local fmt = string.format
local w, h, scale, mx, my = 0, 0, 1, -1, -1
local opacity, ass, menu, drag, target, hint, timer, popup_active
local last, shown, last_seek = mp.get_time(), false, 0
local dark, surface, white, muted, accent = "080B14", "151A28", "FFFFFF", "CCD2E3", "B1A3FF"

local function clamp(n, lo, hi) return max(lo, min(n, hi)) end
local function clock(seconds)
    local n = max(0, floor(seconds))
    return (n >= 3600 and fmt("%d:", floor(n/3600)) or "") .. fmt("%02d:%02d", floor(n/60)%60, n%60)
end

-- ASS uses BGR and inverted alpha.
local function style(rgb, alpha)
    return fmt("\\1c&H%s%s%s&\\alpha&H%02X&\\bord0\\shad0",
        rgb:sub(5,6), rgb:sub(3,4), rgb:sub(1,2), floor(255*(1-opacity*(alpha or 1))+.5))
end

local function box(x,y,width,height,radius,color,alpha)
    if width <= 0 or height <= 0 then return end
    ass:new_event()
    ass:append("{\\an7\\pos(0,0)"..style(color,alpha).."}")
    ass:draw_start()
    if radius==0 then ass:rect_cw(x,y,x+width,y+height)
    else ass:round_rect_cw(x,y,x+width,y+height,min(width/2,height/2,radius)) end
    ass:draw_stop()
end

local function label(x,y,str,size,color,align,font,limit)
    local clip = limit and fmt("\\clip(0,0,%d,%d)",floor(limit),floor(h)) or ""
    ass:new_event()
    ass:append(fmt("{\\an%d\\pos(%.2f,%.2f)\\fn%s\\fs%d\\q2%s%s}%s",
        align or 5,x,y,font or "Segoe UI Semibold",size,style(color),clip,
        mp.command_native({"escape-ass",str})))
end

local function icon(x,y,code,size,color)
    -- Segoe Fluent Icons and Segoe MDL2 Assets share these Windows glyphs.
    local glyph = string.char(0xE0+floor(code/4096),0x80+floor(code/64)%64,0x80+code%64)
    label(x,y,glyph,size,color,5,"Segoe Fluent Icons")
end

local function hit(x,y,width,height)
    return math.abs(mx-x)<=width/2 and math.abs(my-y)<=height/2
end

local function button(x,y,width,tooltip,action,active,fill)
    local hover = hit(x,y,width,36)
    if hover then
        target = action
        hint = {x=x,y=y,text=tooltip}
    end
    if hover or active or fill then
        box(x-width/2,y-17,width,34,9,fill or (active and accent or white),
            hover and (fill and 0.95 or 0.22) or 0.14)
    end
    return active and accent or white
end

local function toggle(prop) return function() mp.commandv("cycle",prop) end end
local first_row=1
local function open(name)
    return function()
        first_row=1
        menu=menu~=name and name or nil
    end
end

local function header()
    local title = get("media-title","Quick Watch")
    local show, ep = title:match("^(.-) Episode ([%d%.]+)$")
    local start = 26
    if show then
        local badge = "EP "..ep
        local width = 36+#ep*10
        box(start,17,width,27,7,accent,1)
        label(start+width/2,30,badge,15,dark)
        start=start+width+12
    end
    local controls=w-183
    label(start,30,show or title,21,white,4,nil,controls-16)
    box(controls,11,164,39,12,dark,.68)
    local pin = flag("ontop")
    local full = flag("fullscreen")
    local maxed = flag("window-maximized")
    local function win(i,code,tip,action,active,fill)
        local x=controls+22+40*i
        local color=button(x,30,36,tip,action,active,fill)
        icon(x,30,code,i==0 and 17 or 14,color)
    end
    win(0,0xE718,pin and "Unpin window  ·  T" or "Keep on top  ·  T",toggle("ontop"),pin)
    win(1,0xE921,"Minimize",function() mp.set_property_bool("window-minimized",true) end)
    win(2,(full or maxed) and 0xE923 or 0xE922,(full or maxed) and "Restore" or "Maximize",
        toggle(full and "fullscreen" or "window-maximized"))
    win(3,0xE8BB,"Close",function() mp.commandv("quit") end,false,hit(controls+142,30,36,36) and "DC435C" or nil)
end

local function seek(x,final)
    local duration=num("duration",0)
    if duration<=0 then return end
    if final or mp.get_time()-last_seek>.10 then
        last_seek=mp.get_time()
        mp.commandv("seek",clamp((x-26)/(w-52),0,1)*duration,final and "absolute+exact" or "absolute+keyframes")
    end
end

local function volume(x)
    mp.set_property_number("volume",math.floor(clamp((x-218)/86,0,1)*100+.5))
    mp.set_property_bool("mute",false)
end

local function timeline()
    local duration=num("duration",0)
    local pos=num("time-pos",0)
    local track=w-52
    local y=h-77
    local over=not menu and hit(w/2,y,track+14,25) and duration>0
    local thick=(over or drag=="time") and 7 or 4
    local pct=clamp(pos/max(.01,duration),0,1)
    if drag=="time" then pct=clamp((mx-26)/track,0,1) end
    local buffered=clamp((pos+num("demuxer-cache-duration",0))/max(.01,duration),0,1)
    box(26,y-thick/2,track,thick,4,white,.24)
    box(26,y-thick/2,track*buffered,thick,4,white,.32)
    box(26,y-thick/2,track*pct,thick,4,accent)
    box(26+track*pct-6,y-6,12,12,6,white)
    if over or drag=="time" then
        target="time"
        local x=clamp(mx,47,w-47)
        box(x-41,y-48,82,32,8,surface,.97)
        label(x,y-32,clock(duration*clamp((mx-26)/track,0,1)),16,white)
    end
    return clock(pos).."   /   "..(duration>0 and clock(duration) or "--:--")
end

local function controls()
    local stamp=timeline()
    local y=h-38
    local paused=flag("pause")
    local hovering=hit(45,y,44,44)
    if hovering then target=toggle("pause");hint={x=45,y=y,text=paused and "Play" or "Pause"} end
    box(24,y-21,42,42,21,hovering and white or accent)
    icon(45+(paused and 1 or 0),y,paused and 0xE768 or 0xE769,21,dark)
    local function tool(x,code,title,action,active)
        local c=button(x,y,40,title,action,active)
        icon(x,y,code,22,c)
    end
    tool(96,0xED3C,"Back 10 seconds",function() mp.commandv("seek",-10,"relative+exact") end)
    tool(141,0xED3D,"Forward 30 seconds",function() mp.commandv("seek",30,"relative+exact") end)
    local silent=flag("mute") or num("volume",0)==0
    tool(190,silent and 0xE74F or 0xE767,silent and "Unmute" or "Mute",toggle("mute"))
    local wide=w>=770
    if wide then
        local vol=silent and 0 or num("volume",0)
        local fill=86*clamp(vol/100,0,1)
        box(218,y-2,86,4,2,white,.3)
        box(218,y-2,fill,4,2,white)
        box(218+fill-5,y-5,10,10,5,white)
        if hit(261,y,96,28) or drag=="volume" then
            target="volume"
            hint={x=261,y=y,text=fmt("%.0f%%",vol)}
        end
    end
    label(wide and 327 or 216,y,stamp,17,muted,4,"Segoe UI Semibold",w-220)
    local speed=fmt("%g×",num("speed",1))
    local col=button(w-198,y,62,"Playback speed",open("speed"),menu=="speed")
    label(w-198,y,speed,17,col)
    tool(w-137,0xE7F6,"Audio tracks",open("audio"),menu=="audio")
    local cc=button(w-90,y,40,"Subtitles",open("sub"),menu=="sub")
    box(w-103,y-9,26,18,4,cc)
    label(w-90,y,"CC",15,dark,5,"Segoe UI Bold")
    local full=flag("fullscreen")
    tool(w-43,full and 0xE73F or 0xE740,full and "Exit fullscreen" or "Fullscreen",toggle("fullscreen"))
end

local function popup()
    local items={}
    local heading=({audio="Audio",sub="Subtitles",speed="Playback speed"})[menu]
    local function row(title,selected,fn)
        items[#items+1]={title=title,selected=selected,fn=fn}
    end
    if menu=="speed" then
        for _,speed in ipairs({0.5,0.75,1,1.25,1.5,1.75,2}) do
            row(fmt("%g×",speed),num("speed")==speed,function() mp.set_property_number("speed",speed) end)
        end
    else
        local prop=menu=="audio" and "aid" or "sid"
        local off=get(prop)=="no" or (menu=="sub" and not flag("sub-visibility"))
        row("Off",off,function() mp.set_property(prop,"no") end)
        for _,t in ipairs(mp.get_property_native("track-list",{})) do
            if t.type==menu then
                local name=t.title or ("Track "..t.id)
                if name:find("://",1,true) then name="Track "..t.id end
                if t.lang then name=t.lang:upper().."   "..name end
                row(name,t.selected and not off,function()
                    mp.set_property_number(prop,t.id)
                    if prop=="sid" then mp.set_property_bool("sub-visibility",true) end
                end)
            end
        end
    end
    local count=min(#items,max(1,floor((h-200)/34)))
    first_row=clamp(first_row,1,#items-count+1)
    local width=menu=="speed" and 192 or 284
    local x=w-22-width
    local y=h-146-count*34
    box(x,y,width,count*34+53,14,surface,.98)
    label(x+16,y+21,heading,17,white,4)
    if #items>count then label(w-35,y+21,"Scroll",13,muted,6) end
    for i=first_row,first_row+count-1 do
        local item=items[i]
        local cy=y+59+(i-first_row)*34
        local over=hit(x+width/2,cy,width-12,33)
        if over or item.selected then box(x+7,cy-16,width-14,32,7,over and white or accent,.14) end
        if over then target=item.fn end
        label(x+17,cy,item.title,16,item.selected and accent or white,4,nil,w-59)
        if item.selected then icon(w-45,cy,0xE73E,15,accent) end
    end
    return x,y
end

local function tooltip()
    if not hint or drag or menu then return end
    local width=#hint.text*7+26
    local x=clamp(hint.x,width/2+10,w-width/2-10)
    local y=hint.y<58 and 75 or h-111
    box(x-width/2,y-15,width,30,8,surface,.97)
    label(x,y,hint.text,15,white)
end

local function area(id,x1,y1,x2,y2)
    mp.set_mouse_area(floor(x1*scale),floor(y1*scale),floor(x2*scale),floor(y2*scale),id)
end
local function pointer()
    local pos=mp.get_property_native("mouse-pos")
    if pos and pos.hover~=false then mx,my=pos.x/scale,pos.y/scale else mx,my=-1,-1 end
end

local function render()
    local width,height=mp.get_osd_size()
    if not width or not height or width<1 or height<1 then return end
    scale=clamp(width/1280,.8,1.55)
    scale=min(scale,width/620,height/350)
    w,h=width/scale,height/scale
    pointer()
    local linger=drag or menu or (my>=0 and (my>h-91 or my<56))
    local age=mp.get_time()-last
    opacity=(linger or flag("pause")) and 1 or clamp((2.25-age)/.25,0,1)
    if opacity<=0 then
        if shown then
            osd:remove()
            shown=false
            popup_active=false
            osd.data=""
            for _,id in ipairs({"taiga-top","taiga-bottom","taiga-popup"}) do mp.disable_key_bindings(id) end
        end
        timer:stop()
        return
    end
    if not shown then
        mp.enable_key_bindings("taiga-top")
        mp.enable_key_bindings("taiga-bottom")
        shown=true
    end
    area("taiga-top",w-185,6,w-12,55)
    area("taiga-bottom",0,h-93,w,h)
    target,hint=nil,nil
    ass=assdraw.ass_new()
    -- Subtle edge fades keep text readable on bright scenes.
    for i=0,39 do
        local a=(1-i/40)^1.5
        box(0,i*3,w,3,0,dark,.84*a)
        box(0,h-(i+1)*4,w,4,0,dark,.96*a)
    end
    header()
    controls()
    if menu then
        local x,y=popup()
        area("taiga-popup",x,y,w-20,h-93)
        if not popup_active then mp.enable_key_bindings("taiga-popup"); popup_active=true end
    elseif popup_active then
        mp.disable_key_bindings("taiga-popup")
        popup_active=false
    end
    tooltip()
    if osd.data~=ass.text or osd.res_x~=w or osd.res_y~=h then
        osd.res_x,osd.res_y=w,h
        osd.data=ass.text
        osd:update()
    end
    -- A paused frame needs no further work until a property or the mouse changes.
    if flag("pause") and not drag and age>.2 then timer:stop() end
end

local function wake()
    last=mp.get_time()
    if not timer:is_enabled() then timer:resume() end
end
local function motion()
    wake()
    pointer()
    if drag=="time" then seek(mx,false) elseif drag=="volume" then volume(mx) end
end
local function down()
    wake()
    render()
    if target=="time" or target=="volume" then
        drag=target
        motion()
    elseif not target then menu=nil end
end
local function up()
    wake()
    render()
    if drag=="time" then seek(mx,true)
    elseif drag=="volume" then volume(mx)
    elseif type(target)=="function" then
        local action,previous=target,menu
        action()
        if previous==menu then menu=nil end
    end
    drag=nil
end
local function scroll(n)
    wake()
    if menu then first_row=first_row+n else mp.commandv("add","volume",-n*3) end
end
timer=mp.add_periodic_timer(1/30,render)
mp.set_key_bindings({
    {"mouse_move",motion},
    {"mouse_leave",function() drag=nil;menu=nil;wake();last=0 end}
},"taiga-motion","force")
mp.enable_key_bindings("taiga-motion","allow-vo-dragging+allow-hide-cursor")
for _,id in ipairs({"taiga-top","taiga-bottom","taiga-popup"}) do
    mp.set_key_bindings({
        {"mbtn_left",up,down},{"mbtn_left_dbl","ignore"},
        {"wheel_up",function() scroll(-1) end},{"wheel_down",function() scroll(1) end}
    },id,"force")
end
for _,prop in ipairs({"pause","fullscreen","ontop","volume","mute","osd-dimensions","speed"}) do
    mp.observe_property(prop,"native",wake)
end
mp.observe_property("time-pos","number",function()
    if flag("pause") then wake() end
end)
mp.register_event("file-loaded",wake)
mp.register_event("shutdown",function() osd:remove() end)

if flag("ontop") and not flag("border") and not flag("osc") then mp.msg.verbose("Quick Watch ready") end

-- A per-launch file in QuickWatch contains only playback timing, never a URL.
-- The Rust controller owns the title, privacy settings and Discord connection.
local signal = os.getenv("TAIGA_PLAYBACK_SIGNAL")
if signal and signal:match("^taiga%-%d+%-%d+%.status$") then
    local loaded = false
    local function update_clock()
        if not loaded then return end
        local pos = num("time-pos", 0)
        local duration = num("duration", 0)
        local speed = max(0.01, num("speed", 1))
        local now = os.time()
        local start = now - floor(pos / speed)
        local finish = duration > 0 and start + floor(duration / speed) or 0
        local file = io.open(signal, "w")
        if file then
            file:write(fmt("%d %d %d", start, finish, flag("pause") and 1 or 0))
            file:close()
        end
    end
    local function clear_clock()
        loaded = false
        os.remove(signal)
    end
    mp.register_event("file-loaded", function() loaded=true; update_clock() end)
    mp.register_event("playback-restart", update_clock)
    mp.register_event("end-file", clear_clock)
    mp.register_event("shutdown", clear_clock)
    mp.observe_property("pause", "bool", update_clock)
    mp.observe_property("speed", "number", update_clock)
end

-- Optional per-series controls. Keep state local and key files by AniList ID.
if signal and signal:match("^taiga%-%d+%-%d+%.status$") then
    local base = signal:sub(1,-8)
    local series, episode = os.getenv("TAIGA_SERIES") or "", os.getenv("TAIGA_EPISODE") or ""
    local known = series:match("^%d+$") and episode:match("^%d+$")
    local can_next = os.getenv("TAIGA_NEXT")=="1"
    local utils = require "mp.utils"
    local function read(path)
        local f=io.open(path,"r")
        if not f then return nil end
        local contents=f:read("*a")
        f:close()
        return contents
    end
    local function write(path,data)
        local f=io.open(path,"w")
        if not f then mp.osd_message("Could not save Quick Watch data"); return false end
        local ok=f:write(data)
        f:close()
        return ok
    end
    local path="series-"..series..".json"
    local data=known and utils.parse_json(read(path) or "{}") or {}
    if type(data)~="table" then data={} end
    data.scenes=data.scenes or {}
    local scenes=data.scenes[episode] or {}
    local function save()
        if known then
            data.scenes[episode]=scenes
            write(path,utils.format_json(data))
        else mp.osd_message("No AniList ID. Changes apply to this session only.") end
    end
    local function seek_to(t) mp.commandv("seek",t,"absolute+exact") end
    mp.add_forced_key_binding("b","scene-save",function()
        local t=floor(num("time-pos",0))
        for _,s in ipairs(scenes) do if s==t then return end end
        table.insert(scenes,t);table.sort(scenes)
        mp.osd_message("Scene saved   "..clock(t).."    ·    Shift+B to revisit")
        save()
    end)
    mp.add_forced_key_binding("B","scene-next",function()
        if #scenes==0 then mp.osd_message("No scenes saved. Press B to save one.");return end
        local next_scene=scenes[1]
        for _,s in ipairs(scenes) do if s>num("time-pos",0)+1 then next_scene=s;break end end
        seek_to(next_scene);mp.osd_message("Saved scene   "..clock(next_scene))
    end)
    mp.add_forced_key_binding("Ctrl+b","scene-remove",function()
        local i,d=nil,4
        for j,s in ipairs(scenes) do
            local diff=math.abs(s-num("time-pos",0))
            if diff<d then i,d=j,diff end
        end
        if not i then mp.osd_message("Jump to a bookmark first with Shift+B");return end
        table.remove(scenes,i);mp.osd_message("Scene removed");save()
    end)
    local start
    data.ranges=data.ranges or {}
    mp.add_forced_key_binding("Ctrl+1","skip-start",function()
        start=num("time-pos",0);mp.osd_message("Skip from "..clock(start).."    ·    Ctrl+2 to finish")
    end)
    mp.add_forced_key_binding("Ctrl+2","skip-end",function()
        local finish=num("time-pos",0)
        if not start or finish<=start then mp.osd_message("Set an earlier start with Ctrl+1");return end
        table.insert(data.ranges,{start,finish});start=nil;data.skip=true
        mp.osd_message("Series skip saved");save()
    end)
    mp.add_forced_key_binding("Ctrl+0","skip-clear",function()
        data.ranges={};start=nil;mp.osd_message("Custom skips cleared");save()
    end)
    mp.add_forced_key_binding("i","skip-toggle",function()
        data.skip=not data.skip;mp.osd_message(data.skip and "Skip marked intros and endings" or "Skipping off");save()
    end)
    local countdown
    local function apply_next()
        if can_next then mp.set_property("keep-open",data.auto and "yes" or "no") end
    end
    mp.add_forced_key_binding("n","next-toggle",function()
        if not can_next then mp.osd_message("No confirmed next episode");return end
        data.auto=not data.auto
        countdown=nil
        mp.osd_message(data.auto and "Auto-play on" or "Auto-play off")
        save();apply_next()
    end)
    local chapters={}
    mp.register_event("file-loaded",function()
        apply_next()
        local list=mp.get_property_native("chapter-list") or {}
        for i,ch in ipairs(list) do
            local title=(ch.title or ""):lower():match("^%s*(%a+)") or ""
            if title=="op" or title=="opening" or title=="intro" or title=="ed" or title=="ending" or title=="outro" then
                local finish=list[i+1] and list[i+1].time or num("duration",0)
                if finish>ch.time and finish-ch.time<240 then table.insert(chapters,{ch.time,finish,title=="opening" or title=="op"}) end
            end
        end
    end)
    local tracked,previous,credited=nil,nil,false
    mp.register_event("seek",function() tracked=nil;previous=nil end)
    local tint,attempts,last_skip=false,0,-1
    mp.add_periodic_timer(.25,function()
        if not tint and attempts<40 then
            attempts=attempts+1
            local rgb=read(base..".accent")
            if rgb and rgb:match("^%x%x%x%x%x%x$") then accent=rgb;tint=true;wake() end
        end
        if data.auto and can_next and flag("eof-reached") then
            countdown=countdown or mp.get_time()+8
            local left=math.ceil(countdown-mp.get_time())
            if left<=0 then
                data.auto=false
                if write(base..".next","1") then mp.commandv("quit") end
            else mp.osd_message("Next episode in "..left.."    ·    N to cancel",.35) end
            return
        end
        countdown=nil
        if flag("pause") or flag("seeking") then return end
        local t=num("time-pos",-1)
        if not credited and known then
            for _,ch in ipairs(chapters) do
                if ch[3] and ch[2]-ch[1]>=10 then
                    if t>=ch[1] and t<ch[1]+1 and not tracked then tracked=ch end
                    if tracked==ch and previous and (t<previous-.25 or t-previous>max(2,num("speed",1))) then tracked=nil end
                    if tracked==ch and t>=ch[2]-.3 then credited=write(base..".opening","1");tracked=nil end
                end
            end
            previous=t
        end
        if not data.skip then return end
        for _,ranges in ipairs({chapters,data.ranges}) do
            for _,r in ipairs(ranges) do
                if t>=r[1] and t<r[2] and r[2]<=num("duration",0)+.1 and last_skip~=r[1] then
                    last_skip=r[1];seek_to(r[2]);mp.osd_message("Skipped to "..clock(r[2]).."    ·    I to disable")
                    return
                end
            end
        end
    end)
end
