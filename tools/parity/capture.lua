-- Headless golden snapshot capture script for PathOfBuilding (PoE 1) and PathOfBuilding-PoE2.
-- Run inside the official PoB Docker container with working directory `/pob/src`:
--   POB_GAME=poe1 POB_COMMIT=<sha> PARITY_IN_DIR=/in PARITY_OUT_DIR=/out luajit /tools/capture.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local in_dir = assert(os.getenv("PARITY_IN_DIR"), "PARITY_IN_DIR must be set")
local out_dir = assert(os.getenv("PARITY_OUT_DIR"), "PARITY_OUT_DIR must be set")

dofile("HeadlessWrapper.lua")

-- HeadlessWrapper stubs Inflate as a function that returns "". SimpleGraphic implements it with
-- zlib, so bind libz here. PoE 1 needs it to load the Timeless Jewel lookup tables
-- (`Data/TimelessJewelData/*.zip.part*`). Window bits 15 + 32 detect a zlib or gzip header, as
-- SimpleGraphic does. Raw deflate data is not supported.
local function install_inflate()
	local ffi = require("ffi")
	ffi.cdef([[
		typedef struct {
			const unsigned char *next_in;
			unsigned int avail_in;
			unsigned long total_in;
			unsigned char *next_out;
			unsigned int avail_out;
			unsigned long total_out;
			const char *msg;
			void *state;
			void *zalloc;
			void *zfree;
			void *opaque;
			int data_type;
			unsigned long adler;
			unsigned long reserved;
		} z_stream;
		const char *zlibVersion(void);
		int inflateInit2_(z_stream *strm, int windowBits, const char *version, int stream_size);
		int inflate(z_stream *strm, int flush);
		int inflateEnd(z_stream *strm);
	]])

	local zlib
	for _, name in ipairs({ "z", "libz.so.1", "libz.1.dylib" }) do
		local ok, lib = pcall(ffi.load, name)
		if ok then
			zlib = lib
			break
		end
	end
	if not zlib then
		io.stderr:write("[capture] zlib not found, Inflate stays a stub\n")
		return
	end

	local Z_OK, Z_STREAM_END, Z_NO_FLUSH = 0, 1, 0
	local AUTO_HEADER_WINDOW_BITS = 15 + 32
	local CHUNK_SIZE = 1024 * 1024

	function Inflate(data)
		if type(data) ~= "string" then
			return nil, "data must be a string"
		end
		local stream = ffi.new("z_stream")
		local status = zlib.inflateInit2_(stream, AUTO_HEADER_WINDOW_BITS, zlib.zlibVersion(), ffi.sizeof(stream))
		if status ~= Z_OK then
			return nil, "inflateInit2 failed: " .. status
		end

		local input = ffi.new("unsigned char[?]", #data)
		ffi.copy(input, data, #data)
		stream.next_in = input
		stream.avail_in = #data

		local chunk = ffi.new("unsigned char[?]", CHUNK_SIZE)
		local parts = {}
		repeat
			stream.next_out = chunk
			stream.avail_out = CHUNK_SIZE
			status = zlib.inflate(stream, Z_NO_FLUSH)
			if status ~= Z_OK and status ~= Z_STREAM_END then
				zlib.inflateEnd(stream)
				return nil, "inflate failed: " .. status
			end
			parts[#parts + 1] = ffi.string(chunk, CHUNK_SIZE - stream.avail_out)
			-- Truncated input leaves avail_in at 0 without Z_STREAM_END.
			if status == Z_OK and stream.avail_in == 0 and stream.avail_out > 0 then
				zlib.inflateEnd(stream)
				return nil, "inflate failed: truncated data"
			end
		until status == Z_STREAM_END
		zlib.inflateEnd(stream)
		return table.concat(parts)
	end
end

install_inflate()

local lfs = require("lfs")

local function json_escape(str)
	return (str:gsub('[\\"%z\001-\031]', function(ch)
		local named = {
			["\\"] = "\\\\",
			['"'] = '\\"',
			["\b"] = "\\b",
			["\f"] = "\\f",
			["\n"] = "\\n",
			["\r"] = "\\r",
			["\t"] = "\\t",
		}
		return named[ch] or string.format("\\u%04x", string.byte(ch))
	end))
end

local function is_finite(num)
	return num == num and num ~= math.huge and num ~= -math.huge
end

local function encode_value(val)
	local t = type(val)
	if t == "boolean" then
		return val and "true" or "false"
	elseif t == "number" then
		if not is_finite(val) then
			return nil, "non_finite"
		end
		if val == math.floor(val) and math.abs(val) < 1e15 then
			return string.format("%.1f", val)
		end
		return string.format("%.17g", val)
	elseif t == "string" then
		return '"' .. json_escape(val) .. '"'
	end
	return nil, t
end

local function encode_optional_str(val)
	if type(val) == "string" and val ~= "" then
		return '"' .. json_escape(val) .. '"'
	end
	return "null"
end

local function sorted_keys(tbl)
	local keys = {}
	for k in pairs(tbl) do
		if type(k) == "string" then
			keys[#keys + 1] = k
		end
	end
	table.sort(keys)
	return keys
end

local function capture_build(xml_path, build_id)
	local f = assert(io.open(xml_path, "r"))
	local xml_text = f:read("*a")
	f:close()

	loadBuildFromXML(xml_text, build_id)
	runCallback("OnFrame")

	local main_output = (build and build.calcsTab and build.calcsTab.mainOutput) or {}
	local tree_version = build and build.spec and build.spec.treeVersion or nil
	local class_name = build and build.spec and build.spec.curClassName or nil
	local ascendancy_name = build and build.spec and build.spec.curAscendClassName or nil
	local level = build and build.characterLevel or nil

	local out_lines = {
		"{",
		'  "build_id": "' .. json_escape(build_id) .. '",',
		'  "game": "' .. json_escape(game) .. '",',
		'  "upstream_commit": "' .. json_escape(upstream_commit) .. '",',
		'  "tree_version": ' .. encode_optional_str(tree_version) .. ",",
		'  "class_name": ' .. encode_optional_str(class_name) .. ",",
		'  "ascendancy_name": ' .. encode_optional_str(ascendancy_name) .. ",",
		'  "level": ' .. (type(level) == "number" and tostring(math.floor(level)) or "null") .. ",",
		'  "output": {',
	}

	local entries = {}
	local non_finite_count = 0
	for _, key in ipairs(sorted_keys(main_output)) do
		local encoded, skip_reason = encode_value(main_output[key])
		if encoded then
			entries[#entries + 1] = '    "' .. json_escape(key) .. '": ' .. encoded
		elseif skip_reason == "non_finite" then
			non_finite_count = non_finite_count + 1
		end
	end

	for i, line in ipairs(entries) do
		local suffix = (i < #entries) and "," or ""
		out_lines[#out_lines + 1] = line .. suffix
	end
	out_lines[#out_lines + 1] = "  }"
	out_lines[#out_lines + 1] = "}"

	local out_path = out_dir .. "/" .. build_id .. ".json"
	local out_f = assert(io.open(out_path, "w"))
	out_f:write(table.concat(out_lines, "\n") .. "\n")
	out_f:close()
	io.stderr:write(
		string.format(
			"[capture:%s] %s -> %d scalar stats (%d non-finite skipped)\n",
			game,
			build_id,
			#entries,
			non_finite_count
		)
	)
end

local xml_files = {}
for entry in lfs.dir(in_dir) do
	if entry:match("%.xml$") then
		xml_files[#xml_files + 1] = entry
	end
end
table.sort(xml_files)

local failures = 0
for _, fname in ipairs(xml_files) do
	local build_id = fname:gsub("%.xml$", "")
	local ok, err = pcall(capture_build, in_dir .. "/" .. fname, build_id)
	if not ok then
		failures = failures + 1
		io.stderr:write(string.format("[capture:%s] ERROR %s: %s\n", game, build_id, tostring(err)))
	end
end

if failures > 0 then
	error(string.format("capture failed for %d/%d builds", failures, #xml_files))
end
