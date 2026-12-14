--!strict
-- GTAVIMap waypoint bridge for VISE v0.4.x (GTA VI 1.0.2.1).
-- GTAVIMap rewrites this file when you double-click its map, with the clicked
-- coordinates baked in below. VISE hot-reloads it, and the fresh copy places
-- the waypoint on its first tick. The shipped copy is disabled.
--
-- Install: copy this file to <runner>/scripts/ (VODKA: vodka\scripts\,
-- LarpCity: bin\scripts\), next to gtavimap_sync.luau.
local ENABLED = false
local WAYPOINT_X = 0.0
local WAYPOINT_Y = 0.0

if ENABLED then
    local done = false
    vise.on_tick(function()
        if done or not vise.native.available() then
            return
        end
        local ok_ped, ped = pcall(vise.native.call, "PLAYER::PLAYER_PED_ID", "->h")
        if not ok_ped or type(ped) ~= "string" then
            return
        end
        local ok_pos, _, _, pz = pcall(vise.native.call, "ENTITY::GET_ENTITY_COORDS", "h,b->v3", ped, true)
        local z = if ok_pos and type(pz) == "number" then pz else 0.0
        local ok = pcall(
            vise.native.call,
            "HUD::_SET_NEW_WAYPOINT_AT_COORD",
            "f32,f32,f32,i32->",
            WAYPOINT_X,
            WAYPOINT_Y,
            z,
            0
        )
        done = true
        vise.log("gtavimap_waypoint: set (" .. tostring(WAYPOINT_X) .. ", " .. tostring(WAYPOINT_Y) .. ") ok=" .. tostring(ok))
    end)
end
