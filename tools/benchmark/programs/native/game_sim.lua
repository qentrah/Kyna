local actors = math.tointeger(tonumber(arg[1]))
local frames = math.tointeger(tonumber(arg[2]))
if #arg ~= 2 or not actors or not frames or actors < 1 or actors > 65536
    or frames < 1 or frames > 10000 then
    os.exit(1)
end

local positions, velocities, occupancy = {}, {}, {}
local seed = 17
for i = 1, actors do
    seed = (seed * 48271) % 2147483647
    positions[i] = seed % 4096
    velocities[i] = 1 + seed % 3
end

local checksum = 0
for _ = 1, frames do
    for i = 1, 4096 do
        occupancy[i] = 0
    end
    local pairs_count = 0
    for i = 1, actors do
        local cell, dx = positions[i], velocities[i]
        local next_cell = (cell % 64 + dx) % 64 + (cell - cell % 64 + 64) % 4096
        positions[i] = next_cell
        local slot = next_cell + 1
        local crowd = occupancy[slot]
        pairs_count = pairs_count + crowd
        occupancy[slot] = crowd + 1
        if crowd > 0 then
            velocities[i] = 4 - dx
        end
        checksum = (checksum + next_cell + dx) % 2147483647
    end
    checksum = (checksum + pairs_count) % 2147483647
end
print(checksum)
