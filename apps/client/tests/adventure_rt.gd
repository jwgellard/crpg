extends SceneTree
# ART1-ART8 (T165d): AdventureRt.tscn / AdventureRt.gd against the real-time
# walk-then-fight session over campaigns/demo/adventure (n(1) Hero (3,0,5),
# n(2) Hero (3,0,7), n(3) Goblin (12,0,6)). The goblin waits until the fight
# starts, strikes on its own, and a click on it orders the selected hero's
# strike with no turns. One coroutine drives the scene; every state is read only
# after `await process_frame`, so never mid-`_process`. A runtime error in the
# coroutine would end it silently, so success is only ever printed from its last
# line, after a check that every case reached its own last line.
# T166c: a click on the far goblin walks the selected hero in
# Run: Godot4 --headless --path apps/client -s res://tests/adventure_rt.gd
# Exit 0 pass; 2 class missing; 3 open_code/stop_code non-zero or a call returned
# an unexpected code; 4 timeout (120 s overall); 6 a value check failed.
# Control: CRPG_CAMPAIGN set to a missing directory -> ART1 and ART2 pass and
# ART3's first frame reads open_code 20, exit 3.

const TIMEOUT_MS := 120000
const ADVENTURE_RT := "res://scenes/AdventureRt.tscn"
const ADVENTURE_RT_GD := "res://scripts/AdventureRt.gd"
const ADVENTURE_GD := "res://scripts/Adventure.gd"
const NO_ORDER := "No option targets Goblin"
const UP := Vector3(0, 0.6, 0)

var adv: Node = null
var cam: Camera3D = null
var _started_ms: int = 0
var _done: bool = false
var _reached: String = "none"
var _logged_rev: int = 0
var _revs: Array = []        # per observed revision: {"events", "receipts", "moves"}
var _ever_active: bool = false

func _initialize() -> void:
	if not ClassDB.class_exists("CrpgSession"):
		printerr("adventure_rt.gd: class CrpgSession is missing")
		quit(2)
		return
	if not _spawn():
		return
	_started_ms = Time.get_ticks_msec()
	_run()

func _process(_delta: float) -> bool:
	if not _done and _started_ms != 0 and Time.get_ticks_msec() - _started_ms >= TIMEOUT_MS:
		_quit(4, "not finished within 120 s (last case reached: %s)" % _reached)
	return false

# ---- failure and check helpers (each quits once and marks the run done) ----

func _quit(code: int, message: String) -> void:
	if _done:
		return
	_done = true
	printerr("adventure_rt.gd FAIL: ", message)
	quit(code)

func _want(label: String, ok: bool, detail: String) -> void:
	if not ok:
		_quit(6, "%s: %s" % [label, detail])

# Loads, instantiates and adds a fresh scene as `adv`.
func _spawn() -> bool:
	var scene: PackedScene = load(ADVENTURE_RT)
	if scene == null:
		_quit(6, "%s did not load" % ADVENTURE_RT)
		return false
	adv = scene.instantiate()
	root.add_child(adv)
	cam = adv.get_node("Camera3D")
	_logged_rev = 0
	_revs = []
	_ever_active = false
	return true

func _U(v: Vector3) -> Vector2:
	return cam.unproject_position(v)

func _P(i: int) -> Vector3:
	var node: Node3D = adv.get_node("Proxies").get_node_or_null("proxy_%d" % i)
	if node == null:
		_quit(6, "proxy_%d is missing" % i)
		return Vector3(1e9, 1e9, 1e9)
	return node.global_position

# Within 0.01 m horizontally.
func _near(a: Vector3, b: Vector3) -> bool:
	return Vector2(a.x - b.x, a.z - b.z).length() <= 0.01

func _log() -> String:
	return adv.get_node("Hud")._log.text

func _label() -> Label:
	return adv.get_node("MoveHud/MoveLabel")

func _mode() -> Label:
	return adv.get_node("MoveHud/ModeLabel")

func _waiting() -> Label:
	return adv.get_node("Hud").find_child("Waiting", true, false)

func _press(button: int, at: Vector2) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = button
	event.pressed = true
	event.position = at
	adv._unhandled_input(event)

# ---- frames, waiting and the revision log ----

# Records the events, receipts and move receipts of a revision not yet logged,
# and whether any observed view had a turn head.
func _observe() -> void:
	if adv == null or adv.view == null:
		return
	var rev: int = adv.view.revision()
	if adv.view.active() != 0:
		_ever_active = true
	if rev != _logged_rev:
		_logged_rev = rev
		_revs.append({
			"events": Array(adv.view.events()),
			"receipts": Array(adv.view.receipts()),
			"moves": Array(adv.view.move_receipts()),
		})

# One frame: a short sleep, the frame, then the codes check and the log.
func _frame(label: String) -> bool:
	if _done:
		return false
	if Time.get_ticks_msec() - _started_ms >= TIMEOUT_MS:
		_quit(4, "%s: not reached within 120 s" % label)
		return false
	OS.delay_msec(5)
	await process_frame
	if adv != null and (adv.open_code != 0 or adv.stop_code != 0):
		_quit(3, "%s: open_code=%d stop_code=%d" % [label, adv.open_code, adv.stop_code])
		return false
	_observe()
	return not _done

# Waits (one frame at a time, at most `ms`) until `cond` is true; false after
# quitting.
func _wait(label: String, cond: Callable, ms: int = 20000) -> bool:
	var until: int = Time.get_ticks_msec() + ms
	while not _done:
		if Time.get_ticks_msec() >= until:
			_quit(4, "%s: not reached within %d ms" % [label, ms])
			return false
		if not await _frame(label):
			return false
		if adv.view != null and cond.call():
			return true
	return false

# `count` frames in which nothing new arrives: no revision holds a receipt or a
# move receipt and the HUD log is unchanged.
func _quiet(label: String, count: int) -> bool:
	var mark: int = _revs.size()
	var before: String = _log()
	for i in range(count):
		if not await _frame(label):
			return false
	for i in range(mark, _revs.size()):
		_want(label + " no receipt", _revs[i]["receipts"].is_empty() and _revs[i]["moves"].is_empty(), str(_revs[i]))
	_want(label + " log unchanged", _log() == before, _log())
	return not _done

# Is there a move receipt for `actor` with `outcome` in the revisions from `mark`?
func _has_move(mark: int, actor: int, outcome: String) -> bool:
	for i in range(mark, _revs.size()):
		for r in _revs[i]["moves"]:
			if r["actor"] == actor and r["outcome"] == outcome:
				return true
	return false

# Is there a revision from `mark` whose events hold `action_resolved` by `actor`
# against `target`?
func _has_resolved(mark: int, actor: int, target: int) -> bool:
	for i in range(mark, _revs.size()):
		for e in _revs[i]["events"]:
			if e.get("kind", "") == "action_resolved" and e.get("actor", 0) == actor and e.get("target", 0) == target:
				return true
	return false

func _ready_and_known() -> bool:
	return adv.view.revision() >= 1 and adv.view.position_known() == PackedByteArray([1, 1, 1])

func _count(text: String, line: String) -> int:
	return text.count(line)

# ---- the cases ----

func _run() -> void:
	_reached = "ART0"
	if _done:
		return
	if not await _art1_frame():
		return
	_art2()
	if _done:
		return
	if not await _art3():
		return
	if not await _art4():
		return
	if not await _art5():
		return
	if not await _art6():
		return
	if not await _art7():
		return
	_art8()
	if _done:
		return
	_want("every case reached its last line", _reached == "ART8", _reached)
	if _done:
		return
	print("adventure_rt.gd OK")
	_done = true
	quit(0)

# ART1 runs one frame after spawn.
func _art1_frame() -> bool:
	# No code check here: the control run (a missing campaign) must pass ART1 and
	# ART2 and fail in ART3.
	if _done:
		return false
	await process_frame
	var names: Array = []
	for child in adv.get_children():
		names.append(String(child.name))
	_want("ART1 root script", adv.get_script().resource_path == ADVENTURE_RT_GD, str(adv.get_script().resource_path))
	if _done:
		return false
	_want("ART1 base script", adv.get_script().get_base_script().resource_path == ADVENTURE_GD, str(adv.get_script().get_base_script().resource_path))
	if _done:
		return false
	_want("ART1 root children", names == ["Camera3D", "Sun", "Environment", "Ground", "Marker", "Proxies", "Hud", "Pick", "Feedback", "MoveHud"], str(names))
	if _done:
		return false
	_want("ART1 root node name", String(adv.name) == "AdventureRt", String(adv.name))
	if _done:
		return false
	var move_hud: Node = adv.get_node("MoveHud")
	var move_hud_children: Array = []
	for child in move_hud.get_children():
		move_hud_children.append(String(child.name))
	_want("ART1 MoveHud children", move_hud_children == ["MoveLabel", "ModeLabel"], str(move_hud_children))
	if _done:
		return false
	var pick: Node = adv.get_node("Pick")
	_want("ART1 Pick's own input is off", pick.is_processing_unhandled_input() == false, "on")
	_reached = "ART1"
	return not _done

# ART2: the source of AdventureRt.gd, comments stripped, scanned as
# adventure.gd's AD2 does.
func _scan(path: String) -> Dictionary:
	var kept := PackedStringArray()
	for line in FileAccess.get_file_as_string(path).split("\n"):
		var cut: int = line.find("#")
		kept.append(line if cut < 0 else line.substr(0, cut))
	var source := "\n".join(kept)
	var out := {"opens": [], "session": [], "view": [], "pick": [], "tokens": []}
	for spec in [["opens", r"session\.(open[a-z0-9_]*)\("], ["session", r"session\.([a-z_]+)\("],
			["view", r"view\.([a-z_]+)\("], ["pick", r"\$Pick\.([a-z_]+)\("],
			["tokens", r"[A-Za-z_][A-Za-z0-9_]*"]]:
		var re := RegEx.new()
		re.compile(spec[1])
		for m in re.search_all(source):
			out[spec[0]].append(m.get_string(1 if spec[0] != "tokens" else 0))
	return out

func _art2() -> void:
	var got := _scan(ADVENTURE_RT_GD)
	_want("ART2 exactly one open call", got["opens"].size() == 1, str(got["opens"]))
	if _done:
		return
	_want("ART2 the open is open_v4_walk_rt", got["opens"] == ["open_v4_walk_rt"], str(got["opens"]))
	if _done:
		return
	for member in got["session"]:
		_want("ART2 session." + member, member in ["controlled", "view", "last_error"], member)
	if _done:
		return
	for member in got["view"]:
		_want("ART2 view." + member, member in ["ended", "names", "net_ids", "option_targets", "option_actors"], member)
	if _done:
		return
	for member in got["pick"]:
		_want("ART2 $Pick." + member, member in ["pick_proxy", "set_process_unhandled_input"], member)
	if _done:
		return
	for token in got["tokens"]:
		_want("ART2 banned token " + token, not (token in ["submit_option", "move_to", "halt", "poll", "sides", "request_mode", "declare_move"]), token)
	if _done:
		return
	# Control: the same scan does see the calls it is looking for.
	_want("ART2 control finds option_actors", "option_actors" in got["view"], str(got["view"]))
	if _done:
		return
	_want("ART2 control finds pick_proxy", "pick_proxy" in got["pick"], str(got["pick"]))
	_reached = "ART2"

func _art3() -> bool:
	if not await _wait("ART3 revision >= 1 and positions known", _ready_and_known, 10000):
		return false
	_want("ART3 P(1)", _near(_P(1), Vector3(3, 0, 5)), str(_P(1)))
	if _done:
		return false
	_want("ART3 P(2)", _near(_P(2), Vector3(3, 0, 7)), str(_P(2)))
	if _done:
		return false
	_want("ART3 P(3)", _near(_P(3), Vector3(12, 0, 6)), str(_P(3)))
	if _done:
		return false
	_want("ART3 controlled", adv.controlled == PackedInt64Array([1, 2]), str(adv.controlled))
	_want("ART3 selected", adv.selected == 1, str(adv.selected))
	_want("ART3 active", adv.view.active() == 0, str(adv.view.active()))
	_want("ART3 MoveLabel hidden", _label().visible == false, "visible")
	_want("ART3 mode real time", _mode().visible and _mode().text == "Real time", "%s/%s" % [str(_mode().visible), _mode().text])
	_want("ART3 Waiting hidden", _waiting().visible == false, "visible")
	if _done:
		return false
	for i in range(60):
		if not await _frame("ART3 hold"):
			return false
		_want("ART3 P(3) still at spawn", _near(_P(3), Vector3(12, 0, 6)), str(_P(3)))
		if _done:
			return false
	_reached = "ART3"
	return not _done

func _art4() -> bool:
	var s: Vector2 = _U(Vector3(9, 0, 6))
	var mark: int = _revs.size()
	_press(MOUSE_BUTTON_LEFT, s)
	var accepted := func() -> bool:
		return _has_move(mark, 1, "accepted")
	if not await _wait("ART4 hero 1's move is accepted", accepted, 10000):
		return false
	var goblin_moved := func() -> bool:
		return not _near(_P(3), Vector3(12, 0, 6))
	if not await _wait("ART4 the Goblin comes at us", goblin_moved, 10000):
		return false
	_want("ART4 mode still real time", _mode().text == "Real time", _mode().text)
	_reached = "ART4"
	return not _done

func _art5() -> bool:
	var offered := func() -> bool:
		return adv.order_index(3) >= 0
	if not await _wait("ART5 an order on the Goblin is offered", offered, 20000):
		return false
	_press(MOUSE_BUTTON_LEFT, _U(_P(2) + UP))
	_want("ART5 selected 2", adv.selected == 2, str(adv.selected))
	if _done:
		return false
	var mark2: int = _revs.size()
	_press(MOUSE_BUTTON_LEFT, _U(_P(3) + UP))
	var hero2_struck := func() -> bool:
		return _has_resolved(mark2, 2, 3)
	if not await _wait("ART5 hero 2 walks in and strikes the Goblin", hero2_struck, 20000):
		return false
	_press(MOUSE_BUTTON_LEFT, _U(_P(1) + UP))
	_want("ART5 selected 1", adv.selected == 1, str(adv.selected))
	if _done:
		return false
	var mark: int = _revs.size()
	_press(MOUSE_BUTTON_LEFT, _U(_P(3) + UP))
	var struck := func() -> bool:
		return _has_resolved(mark, 1, 3)
	if not await _wait("ART5 hero 1 strikes the Goblin", struck, 10000):
		return false
	var answered := func() -> bool:
		return _has_resolved(0, 3, 1) or _has_resolved(0, 3, 2)
	if not await _wait("ART5 the Goblin strikes back", answered, 30000):
		return false
	_reached = "ART5"
	return not _done

func _art6() -> bool:
	var ended := func() -> bool:
		return adv.view.ended()
	if not await _wait("ART6 the fight ends", ended, 90000):
		return false
	_want("ART6 dead", Array(adv.view.dead()) == [0, 0, 1], str(adv.view.dead()))
	if _done:
		return false
	_want("ART6 no turn head was ever active", _ever_active == false, "a turn head appeared")
	_want("ART6 numbers spawned", adv.get_node("Feedback").numbers_spawned >= 2, str(adv.get_node("Feedback").numbers_spawned))
	if _done:
		return false
	if not await _frame("ART6 one frame after the end"):
		return false
	_want("ART6 mode exploring", _mode().text == "Exploring", _mode().text)
	_reached = "ART6"
	return not _done

func _art7() -> bool:
	_press(MOUSE_BUTTON_LEFT, _U(_P(1) + UP))
	_want("ART7 selected 1", adv.selected == 1, str(adv.selected))
	if _done:
		return false
	# AD8's first block, one metre on. The dead Goblin stops at Strike's reach
	# (1.5 m) east of hero 1, inside Pick's 0.7 m of the +x click at AD8's own
	# offset, so "on" is +z here: a click on the corpse is an order, not a move.
	var s: Vector2 = _U(_P(1) + Vector3(0, 0, 1))
	var mark: int = _revs.size()
	_press(MOUSE_BUTTON_LEFT, s)
	var arrived := func() -> bool:
		return _has_move(mark, 1, "accepted") and adv.view.moving()[0] == 0 and _near(_P(1), adv.ground_point(s))
	if not await _wait("ART7 hero 1 walks one metre on", arrived, 15000):
		return false
	var before: int = _count(_log(), NO_ORDER)
	_press(MOUSE_BUTTON_LEFT, _U(_P(3) + UP))
	_want("ART7 no order for the dead Goblin", _count(_log(), NO_ORDER) == before + 1, _log())
	_reached = "ART7"
	return not _done

func _art8() -> void:
	root.remove_child(adv)
	_want("ART8 session is null", adv.session == null, str(adv.session))
	if _done:
		return
	adv.free()
	adv = null
	_reached = "ART8"
