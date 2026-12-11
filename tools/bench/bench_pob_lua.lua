-- Timing harness for upstream Path of Building (PoE 1 or PoE 2) under headless LuaJIT.
-- Run in the PoB Docker image with working directory `<pob>/src`. `compare_luajit.sh` does this:
--   POB_GAME=poe1 BENCH_IN_DIR=/in BENCH_ITERATIONS=3 BENCH_SWEEP_NODES=50 luajit /tools/bench_pob_lua.lua
-- It does not change the upstream checkout. It prints one `BENCH<TAB>key<TAB>value` line per measurement.

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be poe1 or poe2")
local in_dir = assert(os.getenv("BENCH_IN_DIR"), "BENCH_IN_DIR must be set")
local iterations = assert(tonumber(os.getenv("BENCH_ITERATIONS")), "missing BENCH_ITERATIONS")
local sweep_limit = assert(tonumber(os.getenv("BENCH_SWEEP_NODES")), "missing BENCH_SWEEP_NODES")

local ffi = require("ffi")
ffi.cdef([[
	typedef struct { long tv_sec; long tv_nsec; } bench_timespec;
	int clock_gettime(int clk_id, bench_timespec *tp);
]])
local CLOCK_MONOTONIC = 1
local ts = ffi.new("bench_timespec")
local function now_ms()
	ffi.C.clock_gettime(CLOCK_MONOTONIC, ts)
	return tonumber(ts.tv_sec) * 1000 + tonumber(ts.tv_nsec) / 1e6
end

local function emit(key, value)
	io.write("BENCH\t", key, "\t", type(value) == "number" and string.format("%.4f", value) or value, "\n")
end

-- Statistics use the nearest-rank percentile, like `pob-parity bench`.
local function emit_summary(prefix, samples)
	table.sort(samples)
	local count, sum = #samples, 0
	for _, value in ipairs(samples) do
		sum = sum + value
	end
	local function rank(percent)
		return samples[math.max(1, math.ceil(percent * count / 100))]
	end
	emit(prefix .. "_n", count)
	emit(prefix .. "_min", samples[1])
	emit(prefix .. "_p50", rank(50))
	emit(prefix .. "_mean", sum / count)
	emit(prefix .. "_p95", rank(95))
	emit(prefix .. "_max", samples[count])
end

local function read_file(path)
	local file = assert(io.open(path, "r"))
	local text = file:read("*a")
	file:close()
	return text
end

-- Peak resident set size of this process, in kB. Docker on macOS cannot use `/usr/bin/time -l`.
local function peak_rss_kb()
	for line in io.lines("/proc/self/status") do
		local kb = line:match("^VmHWM:%s*(%d+) kB")
		if kb then
			return tonumber(kb)
		end
	end
	return 0
end

-- HeadlessWrapper stubs `Inflate`. Bind libz so PoE 1 can read the timeless jewel tables.
local function bind_inflate()
	ffi.cdef([[
		typedef struct {
			const unsigned char *next_in; unsigned int avail_in; unsigned long total_in;
			unsigned char *next_out; unsigned int avail_out; unsigned long total_out;
			const char *msg; void *state; void *zalloc; void *zfree; void *opaque;
			int data_type; unsigned long adler; unsigned long reserved;
		} bench_z_stream;
		const char *zlibVersion(void);
		int inflateInit2_(bench_z_stream *strm, int windowBits, const char *version, int size);
		int inflate(bench_z_stream *strm, int flush);
		int inflateEnd(bench_z_stream *strm);
	]])
	local zlib
	for _, name in ipairs({ "z", "libz.so.1" }) do
		local ok, lib = pcall(ffi.load, name)
		if ok then
			zlib = lib
			break
		end
	end
	assert(zlib, "zlib not found")
	local chunk_size = 1024 * 1024
	function Inflate(data)
		local stream = ffi.new("bench_z_stream")
		-- Window bits 15 + 32 detect a zlib or gzip header.
		if zlib.inflateInit2_(stream, 15 + 32, zlib.zlibVersion(), ffi.sizeof(stream)) ~= 0 then
			return nil, "inflateInit2 failed"
		end
		local input = ffi.new("unsigned char[?]", #data)
		ffi.copy(input, data, #data)
		stream.next_in, stream.avail_in = input, #data
		local chunk = ffi.new("unsigned char[?]", chunk_size)
		local parts, status = {}, 0
		while status == 0 do
			stream.next_out, stream.avail_out = chunk, chunk_size
			status = zlib.inflate(stream, 0)
			if status ~= 0 and status ~= 1 then
				zlib.inflateEnd(stream)
				return nil, "inflate failed: " .. status
			end
			parts[#parts + 1] = ffi.string(chunk, chunk_size - stream.avail_out)
			if status == 0 and stream.avail_in == 0 and stream.avail_out > 0 then
				zlib.inflateEnd(stream)
				return nil, "inflate failed: truncated data"
			end
		end
		zlib.inflateEnd(stream)
		return table.concat(parts)
	end
end

-- Startup: the load of `HeadlessWrapper.lua`. It reads all game data and the passive tree.
local startup_start = now_ms()
dofile("HeadlessWrapper.lua")
emit("startup_ms", now_ms() - startup_start)
bind_inflate()

local lfs = require("lfs")
local builds = {}
for name in lfs.dir(in_dir) do
	if name:match("%.xml$") then
		builds[#builds + 1] = { id = name:gsub("%.xml$", ""), xml = read_file(in_dir .. "/" .. name) }
	end
end
table.sort(builds, function(a, b)
	return a.id < b.id
end)

-- Loads a build and calculates it once, like opening it in the UI. It returns the elapsed ms.
local function load_build(entry)
	local start = now_ms()
	local ok = pcall(loadBuildFromXML, entry.xml, entry.id)
	local elapsed = now_ms() - start
	return ok and build and build.calcsTab and build.calcsTab.mainOutput ~= nil, elapsed
end

local function allocated_count()
	local count = 0
	for _ in pairs(build.spec.allocNodes) do
		count = count + 1
	end
	return count
end

-- Warmup pass. It drops builds that fail to load and finds the build with most allocated nodes.
local valid, heaviest = {}, nil
for _, entry in ipairs(builds) do
	if load_build(entry) then
		entry.size = allocated_count()
		valid[#valid + 1] = entry
		if not heaviest or entry.size > heaviest.size then
			heaviest = entry
		end
	else
		io.stderr:write("[bench] skipped build ", entry.id, "\n")
	end
end
local ids = {}
for _, entry in ipairs(valid) do
	ids[#ids + 1] = entry.id
end
emit("valid", table.concat(ids, ","))
emit("builds", #valid)
emit("skipped", #builds - #valid)

-- Measured passes. `load_calc` opens each build. `main` is one MAIN calculation pass on the
-- loaded build. `build_output` is `calcsTab:BuildOutput()`, which runs the MAIN and CALCS passes.
local load_calc, main, build_output, pass_total = {}, {}, {}, 0
for _ = 1, iterations do
	local pass_ms = 0
	for _, entry in ipairs(valid) do
		local _, elapsed = load_build(entry)
		load_calc[#load_calc + 1] = elapsed
		pass_ms = pass_ms + elapsed

		local start = now_ms()
		build.calcsTab.calcs.buildOutput(build, "MAIN")
		main[#main + 1] = now_ms() - start

		start = now_ms()
		build.calcsTab:BuildOutput()
		build_output[#build_output + 1] = now_ms() - start
	end
	pass_total = pass_total + pass_ms
end
emit("pass_ms", pass_total / iterations)
emit_summary("load_calc", load_calc)
emit_summary("main", main)
emit_summary("build_output", build_output)

-- Preview sweep: the hover preview of PassiveTreeView adds one node to the misc calculator.
local function sweep()
	if sweep_limit == 0 then
		return
	end
	local calc_func = build.calcsTab:GetMiscCalculator()
	local candidates = {}
	for id, node in pairs(build.spec.nodes) do
		if node.group and not node.alloc and node.type ~= "ClassStart" and node.type ~= "AscendClassStart" then
			candidates[#candidates + 1] = { id = id, node = node }
		end
	end
	table.sort(candidates, function(a, b)
		return a.id < b.id
	end)
	local start, done = now_ms(), 0
	for index = 1, math.min(sweep_limit, #candidates) do
		if pcall(calc_func, { addNodes = { [candidates[index].node] = true } }) then
			done = done + 1
		end
	end
	emit("sweep_build", heaviest.id)
	emit("sweep_nodes", done)
	emit("sweep_ms", now_ms() - start)
end
assert(heaviest, "no valid real builds")
assert(load_build(heaviest), "heaviest build failed to reload")
sweep()
emit("interactive_build", heaviest.id)
dofile("/tools/bench_interactive.lua").run(build, game, now_ms, emit, iterations)
if game == "poe1" then
	dofile("/tools/bench_timeless.lua").run(build, now_ms, emit, iterations)
end

emit("peak_rss_kb", peak_rss_kb())
io.flush()
os.exit(0)
