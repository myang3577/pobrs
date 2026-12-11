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

return install_inflate
