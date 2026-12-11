-- Edits of a build file. An edit replaces the only occurrence of a text: `{ find, replace }`.
local edits = {}

--- Returns the position of the only occurrence of `find`, or nil and the number of occurrences.
local function only(text, find)
	local first = text:find(find, 1, true)
	if not first then
		return nil, 0
	end
	if text:find(find, first + 1, true) then
		return nil, 2
	end
	return first
end

--- Applies edits in order. Each `find` must occur once in the text that the edits before it give.
function edits.apply(text, list)
	for index, edit in ipairs(list) do
		local start, count = only(text, edit.find)
		if not start then
			error(string.format("edit %d: the text occurs %d times", index, count))
		end
		text = text:sub(1, start - 1) .. edit.replace .. text:sub(start + #edit.find)
	end
	return text
end

--- Returns an edit that replaces `text[a, b)` (1-based, `b` exclusive) with `new`. It adds whole lines
--- around the span until the span occurs once.
function edits.make(text, a, b, new)
	while true do
		local find = text:sub(a, b - 1)
		if find ~= "" and only(text, find) then
			return { find = find, replace = new }
		end
		local before = a
		while before > 1 and text:sub(before - 1, before - 1) ~= "\n" do
			before = before - 1
		end
		if before == a and a > 1 then
			before = a - 1
			while before > 1 and text:sub(before - 1, before - 1) ~= "\n" do
				before = before - 1
			end
		end
		local after = text:find("\n", b, true)
		after = after and after + 1 or #text + 1
		assert(before < a or after > b, "no span of the text occurs once")
		new = text:sub(before, a - 1) .. new .. text:sub(b, after - 1)
		a, b = before, after
	end
end

--- Returns the start and end (exclusive) of each element `<name ...>...</name>` or `<name .../>`
--- between `from` and `to`, in order. Elements of the same name must not nest.
function edits.elements(text, name, from, to)
	local list = {}
	local pos = from or 1
	to = to or #text + 1
	while true do
		local start, tag_end = text:find("<" .. name .. "[%s/>][^>]*>", pos)
		if not start or start >= to then
			return list
		end
		local stop = tag_end + 1
		if text:sub(tag_end - 1, tag_end) ~= "/>" then
			local _, close = text:find("</" .. name .. ">", tag_end, true)
			stop = assert(close, "no end of <" .. name .. ">") + 1
		end
		list[#list + 1] = { start = start, tag_end = tag_end, stop = stop }
		pos = stop
	end
end

--- Returns the value of an attribute of the tag at `[start, tag_end]`.
function edits.attribute(text, element, name)
	return text:sub(element.start, element.tag_end):match("%s" .. name .. '="([^"]*)"')
end

--- Returns an edit that sets an attribute of the tag of an element.
function edits.set_attribute(text, element, name, value)
	local tag = text:sub(element.start, element.tag_end)
	local a, b = tag:find("%s" .. name .. '="[^"]*"')
	local new
	if a then
		new = tag:sub(1, a) .. name .. '="' .. value .. '"' .. tag:sub(b + 1)
	else
		local close = tag:sub(-2) == "/>" and #tag - 1 or #tag
		new = tag:sub(1, close - 1) .. " " .. name .. '="' .. value .. '"' .. tag:sub(close)
	end
	return edits.make(text, element.start, element.tag_end + 1, new)
end

--- Returns the active skill set: the element, and the span in which its groups are. A build of the
--- old format has its groups in `<Skills>`.
function edits.active_skill_set(text)
	local skills = assert(edits.elements(text, "Skills")[1], "the build has no <Skills>")
	local active = edits.attribute(text, skills, "activeSkillSet") or "1"
	for _, set in ipairs(edits.elements(text, "SkillSet", skills.tag_end, skills.stop)) do
		if edits.attribute(text, set, "id") == active then
			return set
		end
	end
	return skills
end

--- Returns the groups of the active skill set, in order.
function edits.groups(text)
	local set = edits.active_skill_set(text)
	return edits.elements(text, "Skill", set.tag_end + 1, set.stop)
end

--- Returns an edit that adds a group at the end of the active skill set.
function edits.add_group(text, group)
	local set = edits.active_skill_set(text)
	local tag = text:sub(set.start, set.tag_end)
	if tag:sub(-2) == "/>" then
		local name = tag:match("^<(%w+)")
		local new = tag:sub(1, -3) .. ">\n" .. group .. "</" .. name .. ">"
		return edits.make(text, set.start, set.tag_end + 1, new)
	end
	local close = text:sub(1, set.stop - 1):match(".*()</")
	return edits.make(text, close, close, group)
end

--- Returns the element of the item with an ID.
function edits.item(text, id)
	for _, item in ipairs(edits.elements(text, "Item")) do
		if edits.attribute(text, item, "id") == tostring(id) then
			return item
		end
	end
	error("the build has no item " .. tostring(id))
end

--- Returns an edit that replaces the content of an item element with the text of another item.
function edits.replace_item(text, id, raw)
	local item = edits.item(text, id)
	local escaped = raw:gsub("&", "&amp;"):gsub("<", "&lt;"):gsub(">", "&gt;")
	return edits.make(text, item.tag_end + 1, item.stop - #"</Item>", "\n" .. escaped .. "\n")
end

return edits
