extends SceneTree
# AA1-AA5 (T166g): Adventure.tscn / Adventure.gd against the turn-based
# walk-then-fight session over campaigns/demo/adventure (n(1) Hero (3,0,5),
# n(2) Hero (3,0,7), n(3) Goblin (12,0,6)). The engage click starts the fight;
# on hero 1's turn the options are the end of the turn and the walk-up strike,
# and one click on the far goblin is one move plus one strike: hero 1 walks
# into reach, the walk spends movement points, and the strike lands in the same
# turn (T166e's approach, T166f's read_walk; no scene or script change). One
# coroutine drives the scene; every state is read only after
# `await process_frame`, so never mid-`_process`. A runtime error in the
# coroutine would end it silently, so success is only ever printed from its
# last line, after a check that every case reached its own last line.
# Run: Godot4 --headless --path apps/client -s res://tests/adventure_approach.gd
# Exit 0 pass; 2 class missing; 3 open_code/stop_code non-zero or a call returned
# an unexpected code; 4 timeout (120 s overall); 6 a value check failed.
# Control: CRPG_CAMPAIGN set to a missing directory -> AA1 passes and AA2 exits
# 3 (its first frame reads open_code 20).

const TIMEOUT_MS := 120000
const ADVENTURE := "res://scenes/Adventure.tscn"
const ADVENTURE_GD := "res://scripts/Adventure.gd"
const ENGAGE_LINE := "You engage Goblin: the fight starts at the next round."
const NO_OPTION := "No option targets Goblin"
const UP := Vector3(0, 0.6, 0)
const RAW := 65536.0

var adv: Node = null
var cam: Camera3D = null
var _started_ms: int = 0
var _done: bool = false
var _reached: String = "none"
var _logged_rev: int = 0
var _revs: Array = []        # per observed revision: {"events", "receipts", "moves"}

func _initialize() -> void:
	if not ClassDB.class_exists("CrpgSession"):
		printerr("adventure_approach.gd: class CrpgSession is missing")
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
	printerr("adventure_approach.gd FAIL: ", message)
	quit(code)

func _want(label: String, ok: bool, detail: String) -> void:
	if not ok:
		_quit(6, "%s: %s" % [label, detail])

# Loads, instantiates and adds a fresh scene as `adv`.
func _spawn() -> bool:
	var scene: PackedScene = load(ADVENTURE)
	if scene == null:
		_quit(6, "%s did not load" % ADVENTURE)
		return false
	adv = scene.instantiate()
	root.add_child(adv)
	cam = adv.get_node("Camera3D")
	_logged_rev = 0
	_revs = []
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

func _press(button: int, at: Vector2) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = button
	event.pressed = true
	event.position = at
	adv._unhandled_input(event)

# ---- frames, waiting and the revision log ----

# Records the events, receipts and move receipts of a revision not yet logged.
func _observe() -> void:
	if adv == null or adv.view == null:
		return
	var rev: int = adv.view.revision()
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

# Is there a revision from `mark` whose events hold `moved` by `entity`?
func _has_moved(mark: int, entity: int) -> bool:
	for i in range(mark, _revs.size()):
		for e in _revs[i]["events"]:
			if e.get("kind", "") == "moved" and e.get("entity", 0) == entity:
				return true
	return false

# Is there a revision from `mark` that holds `moved` by `entity` and a receipt
# with applied true?
func _has_applied_moved(mark: int, entity: int) -> bool:
	for i in range(mark, _revs.size()):
		var moved := false
		var applied := false
		for e in _revs[i]["events"]:
			if e.get("kind", "") == "moved" and e.get("entity", 0) == entity:
				moved = true
		for r in _revs[i]["receipts"]:
			if r.get("applied", false) == true:
				applied = true
		if moved and applied:
			return true
	return false

# Is there a lane-0 receipt that applied in the revisions from `mark`?
func _has_applied(mark: int) -> bool:
	for i in range(mark, _revs.size()):
		for r in _revs[i]["receipts"]:
			if r.get("applied", false) == true:
				return true
	return false

# Is there a revision from `mark` whose events hold `action_resolved` by `actor`
# against `target`?
func _has_resolved(mark: int, actor: int, target: int) -> bool:
	return _rev_of_resolved(mark, actor, target) >= 0

# The index in `_revs` of the first revision from `mark` that holds
# `action_resolved` by `actor` against `target`, or -1.
func _rev_of_resolved(mark: int, actor: int, target: int) -> int:
	for i in range(mark, _revs.size()):
		for e in _revs[i]["events"]:
			if e.get("kind", "") == "action_resolved" and e.get("actor", 0) == actor and e.get("target", 0) == target:
				return i
	return -1

# The index in `_revs` of the first revision from `mark` that holds `moved` by
# `entity`, or -1.
func _rev_of_moved(mark: int, entity: int) -> int:
	for i in range(mark, _revs.size()):
		for e in _revs[i]["events"]:
			if e.get("kind", "") == "moved" and e.get("entity", 0) == entity:
				return i
	return -1

# The points of the last `moved` by `entity` in the revisions from `mark`, or an
# empty array.
func _moved_tail(mark: int, entity: int) -> PackedInt64Array:
	var points := PackedInt64Array()
	for i in range(mark, _revs.size()):
		for e in _revs[i]["events"]:
			if e.get("kind", "") == "moved" and e.get("entity", 0) == entity:
				points = e.get("points", PackedInt64Array())
	return points

func _ready_and_known() -> bool:
	return adv.view.revision() >= 1 and adv.view.position_known() == PackedByteArray([1, 1, 1])

func _count(text: String, line: String) -> int:
	return text.count(line)

# ---- the cases ----

func _run() -> void:
	_reached = "AA0"
	if await _aa1_frame():
		_reached = "AA1"
	if _done:
		return
	if not await _aa2():
		return
	_reached = "AA2"
	if not await _aa3():
		return
	_reached = "AA3"
	if not await _aa4():
		return
	_reached = "AA4"
	_aa5()
	if _done:
		return
	_want("every case reached its last line", _reached == "AA5", _reached)
	if _done:
		return
	print("adventure_approach.gd OK")
	_done = true
	quit(0)

# AA1 runs one frame after spawn.
func _aa1_frame() -> bool:
	# No code check here: the control run (a missing campaign) must pass AA1 and
	# fail in AA2.
	if _done:
		return false
	await process_frame
	_want("AA1 root script", adv.get_script().resource_path == ADVENTURE_GD, str(adv.get_script().resource_path))
	return not _done

func _aa2() -> bool:
	if not await _wait("AA2 revision >= 1 and positions known", _ready_and_known, 10000):
		return false
	_want("AA2 P(1)", _near(_P(1), Vector3(3, 0, 5)), str(_P(1)))
	if _done:
		return false
	_want("AA2 P(3)", _near(_P(3), Vector3(12, 0, 6)), str(_P(3)))
	return not _done

func _aa3() -> bool:
	_want("AA3 no engage line yet", _count(_log(), ENGAGE_LINE) == 0, _log())
	if _done:
		return false
	_press(MOUSE_BUTTON_LEFT, _U(_P(3) + UP))
	_want("AA3 the engage line", _count(_log(), ENGAGE_LINE) == 1, _log())
	if _done:
		return false
	var goblin_turn := func() -> bool:
		return adv.view.active() == 3
	if not await _wait("AA3 the Goblin's turn", goblin_turn, 5000):
		return false
	var hero_turn := func() -> bool:
		return adv.view.active() == 1 and Array(adv.view.option_labels()) == ["End turn", "Strike -> Goblin"]
	if not await _wait("AA3 hero 1's turn offers the walk-up strike", hero_turn, 10000):
		return false
	_want("AA3 hero 1 is out of reach", _P(1).distance_to(_P(3)) > 1.5, str(_P(1).distance_to(_P(3))))
	if _done:
		return false
	_want("AA3 label before the walk", _label().text == "Movement: 6 / 6", _label().text)
	return not _done

func _aa4() -> bool:
	var no_option_before: int = _count(_log(), NO_OPTION)
	var mark: int = _revs.size()
	_press(MOUSE_BUTTON_LEFT, _U(_P(3) + UP))
	var applied := func() -> bool:
		return _has_applied(mark)
	if not await _wait("AA4 the far-goblin click is applied", applied, 5000):
		return false
	var moved := func() -> bool:
		return _has_moved(mark, 1)
	if not await _wait("AA4 hero 1's move arrives", moved, 5000):
		return false
	var resolved := func() -> bool:
		return _has_resolved(mark, 1, 3)
	if not await _wait("AA4 hero 1 strikes the Goblin", resolved, 5000):
		return false
	var moved_rev: int = _rev_of_moved(mark, 1)
	var resolved_rev: int = _rev_of_resolved(mark, 1, 3)
	_want("AA4 the Moved comes at or before the resolution", moved_rev >= 0 and moved_rev <= resolved_rev, "%d vs %d" % [moved_rev, resolved_rev])
	if _done:
		return false
	var points: PackedInt64Array = _moved_tail(mark, 1)
	_want("AA4 the Moved holds points", points.size() >= 6, str(points))
	if _done:
		return false
	var last: int = points.size() - 3
	var end := Vector3(points[last] / RAW, 0.0, points[last + 2] / RAW)
	var walked := func() -> bool:
		return _near(_P(1), end)
	if not await _wait("AA4 hero 1's walk ends", walked, 5000):
		return false
	_want("AA4 hero 1 in reach", _P(1).distance_to(_P(3)) <= 1.55, str(_P(1).distance_to(_P(3))))
	if _done:
		return false
	_want("AA4 movement spent", int(adv.view.movement()[0]) < 6, str(adv.view.movement()[0]))
	if _done:
		return false
	_want("AA4 no No-option notice", _count(_log(), NO_OPTION) == no_option_before, _log())
	return not _done

func _aa5() -> void:
	root.remove_child(adv)
	_want("AA5 session is null", adv.session == null, str(adv.session))
	if _done:
		return
	adv.free()
	adv = null
	_reached = "AA5"
