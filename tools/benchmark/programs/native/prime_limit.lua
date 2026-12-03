local function is_prime(n)
    local d = 2
    while d * d <= n do
        if n % d == 0 then
            return false
        end
        d = d + 1
    end
    return true
end

local limit = assert(math.tointeger(arg[1]))
assert(limit <= 2147483647 and math.maxinteger >= 9223372036854775807)
local count = 0
for n = 2, limit do
    if is_prime(n) then
        count = count + 1
    end
end
print(count)
