-- Runs work in forked processes. Upstream keeps state between builds, so every case starts from a
-- copy of a process that has not loaded a build.
local ffi = require("ffi")

ffi.cdef([[
	int fork(void);
	int waitpid(int pid, int *status, int options);
	void _exit(int status);
]])

local process = {}

local RESULT_DIR = "/tmp/matrix"
os.execute("mkdir -p " .. RESULT_DIR)

local function write_file(path, text)
	local file = assert(io.open(path, "wb"))
	file:write(text)
	file:close()
end

local function read_file(path)
	local file = assert(io.open(path, "rb"))
	local text = file:read("*a")
	file:close()
	return text
end

local function start(index, work)
	local pid = ffi.C.fork()
	if pid ~= 0 then
		assert(pid > 0, "fork failed")
		return pid
	end
	-- The process ends soon. Collection would copy the pages that it shares with the parent.
	collectgarbage("stop")
	local ok, result = xpcall(work, debug.traceback)
	write_file(RESULT_DIR .. "/" .. index, tostring(result))
	ffi.C._exit(ok and 0 or 1)
end

--- Calls `work(tasks[i])` in one process per task. `work` returns a string. Returns the strings in
--- task order. Failed tasks have `nil` and an entry in the second result.
function process.map(tasks, jobs, work)
	local results, failures, running = {}, {}, {}
	local status = ffi.new("int[1]")
	local next_task, active, done = 1, 0, 0
	while done < #tasks do
		while active < jobs and next_task <= #tasks do
			local index = next_task
			local pid = start(index, function()
				return work(tasks[index])
			end)
			running[pid] = index
			next_task = next_task + 1
			active = active + 1
		end
		local pid = ffi.C.waitpid(-1, status, 0)
		assert(pid > 0, "waitpid failed")
		local index = assert(running[pid], "unknown child")
		running[pid] = nil
		active = active - 1
		done = done + 1
		local path = RESULT_DIR .. "/" .. index
		if status[0] == 0 then
			results[index] = read_file(path)
		else
			local file = io.open(path, "rb")
			failures[index] = file and file:read("*a") or ("process status " .. status[0])
			if file then
				file:close()
			end
		end
		os.remove(path)
		if done % 2000 == 0 then
			io.stderr:write(string.format("[matrix] %d of %d\n", done, #tasks))
		end
	end
	return results, failures
end

--- Calls `work` in one process and returns its string.
function process.call(work)
	local results, failures = process.map({ true }, 1, work)
	return results[1] or error(failures[1])
end

return process
