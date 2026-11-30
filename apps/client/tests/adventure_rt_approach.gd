extends SceneTree
# RA1-RA7 (T166d): AdventureRt.tscn / AdventureRt.gd against the real-time
# walk-then-fight session over campaigns/demo/adventure (n(1) Hero (3,0,5),
# n(2) Hero (3,0,7), n(3) Goblin (12,0,6)). A click on the far goblin is one
# standing intent: hero 1 walks into reach and strikes, keeps striking with no
# turns while the order repeats, and a floor click stops it where it lands
# (T166b's approach, T166c's merged orders; no scene or script change). One
# coroutine drives the scene; every state is read only after
# `await process_frame`, so never mid-`_process`. A runtime error in the
# coroutine would end it silently, so success is only ever printed from its
# last line, after a check that every case reached its own last line.
# Run: Godot4 --headless --path apps/client -s res://tests/adventure_rt_approach.gd
# Exit 0 pass; 2 class missing; 3 open_code/stop_code non-zero or a call returned
# an unexpected code; 4 timeout (120 s overall); 6 a value check failed.
# Control: CRPG_CAMPAIGN set to a missing directory -> RA1 passes and RA2 exits
# 3 (its first frame reads open_code 20).

const TIMEOUT_MS := 120000
const ADVENTURE_RT := "res://scenes/AdventureRt.tscn"
const ADVENTURE_RT_GD := "res://scripts/AdventureRt.gd"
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
var _mark: int = 0           # RA3's revision mark, reused by RA4 and RA5

func _initialize() -> void:
	if not ClassDB.class_exists("CrpgSession"):
		printerr("adventure_rt_approach.gd: class CrpgSession is missing")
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
	printerr("adventure_rt_approach.gd FAIL: ", message)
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

func _mode() -> Label:
	return adv.get_node("MoveHud/ModeLabel")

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
	for i in range(mark, _revs.size()):
		for e in _revs[i]["events"]:
			if e.get("kind", "") == "action_resolved" and e.get("actor", 0) == actor and e.get("target", 0) == target:
				return true
	return false

# How many `action_resolved` events by `actor` against `target` the revisions
# from `mark` hold.
func _resolved_count(mark: int, actor: int, target: int) -> int:
	var count: int = 0
	for i in range(mark, _revs.size()):
		for e in _revs[i]["events"]:
			if e.get("kind", "") == "action_resolved" and e.get("actor", 0) == actor and e.get("target", 0) == target:
				count += 1
	return count

func _count(text: String, line: String) -> int:
	return text.count(line)

# ---- the cases ----

func _run() -> void:
	_reached = "RA0"
	if await _ra1_frame():
		_reached = "RA1"
	if _done:
		return
	if not await _ra2():
		return
	_reached = "RA2"
	if not await _ra3():
		return
	_reached = "RA3"
	if not await _ra4():
		return
	_reached = "RA4"
	if not await _ra5():
		return
	_reached = "RA5"
	if not await _ra6():
		return
	_reached = "RA6"
	_ra7()
	if _done:
		return
	_want("every case reached its last line", _reached == "RA7", _reached)
	if _done:
		return
	print("adventure_rt_approach.gd OK")
	_done = true
	quit(0)

# RA1 runs one frame after spawn.
func _ra1_frame() -> bool:
	# No code check here: the control run (a missing campaign) must pass RA1 and
	# fail in RA2.
	if _done:
		return false
	await process_frame
	_want("RA1 root script", adv.get_script().resource_path == ADVENTURE_RT_GD, str(adv.get_script().resource_path))
	return not _done

func _ra2() -> bool:
	var known := func() -> bool:
		return adv.view.revision() >= 1 and adv.view.position_known() == PackedByteArray([1, 1, 1])
	if not await _wait("RA2 revision >= 1 and positions known", known, 10000):
		return false
	_want("RA2 P(1)", _near(_P(1), Vector3(3, 0, 5)), str(_P(1)))
	if _done:
		return false
	_want("RA2 P(3)", _near(_P(3), Vector3(12, 0, 6)), str(_P(3)))
	if _done:
		return false
	_want("RA2 selected", adv.selected == 1, str(adv.selected))
	if _done:
		return false
	_want("RA2 hero 1 is out of reach", _P(1).distance_to(_P(3)) > 1.5, str(_P(1).distance_to(_P(3))))
	return not _done

func _ra3() -> bool:
	var offered := func() -> bool:
		return adv.order_index(3) >= 0
	if not await _wait("RA3 a walk-up strike on the Goblin is offered", offered, 5000):
		return false
	var before: int = _count(_log(), NO_ORDER)
	_mark = _revs.size()
	_press(MOUSE_BUTTON_LEFT, _U(_P(3) + UP))
	var applied := func() -> bool:
		return _has_applied(_mark)
	if not await _wait("RA3 the far-goblin click is applied", applied, 5000):
		return false
	_want("RA3 no No-option notice", _count(_log(), NO_ORDER) == before, _log())
	return not _done

func _ra4() -> bool:
	var walking := func() -> bool:
		return _P(1).distance_to(Vector3(12, 0, 6)) < 8.0
	if not await _wait("RA4 hero 1 is walking", walking, 5000):
		return false
	var struck := func() -> bool:
		return _has_resolved(_mark, 1, 3)
	if not await _wait("RA4 hero 1 strikes the Goblin", struck, 20000):
		return false
	_want("RA4 hero 1 in reach", _P(1).distance_to(_P(3)) <= 2.0, str(_P(1).distance_to(_P(3))))
	if _done:
		return false
	_want("RA4 no turn head was ever active", _ever_active == false, "a turn head appeared")
	if _done:
		return false
	_want("RA4 mode real time", _mode().text == "Real time", _mode().text)
	return not _done

func _ra5() -> bool:
	var repeated := func() -> bool:
		return _resolved_count(_mark, 1, 3) >= 2
	if not await _wait("RA5 Strike repeats with no further press", repeated, 10000):
		return false
	return not _done

func _ra6() -> bool:
	var s: Vector2 = _U(_P(1) + Vector3(-2, 0, 0))
	var stop: Vector3 = adv.ground_point(s)
	var mark: int = _revs.size()
	_press(MOUSE_BUTTON_LEFT, s)
	var arrived := func() -> bool:
		return _has_move(mark, 1, "accepted") and adv.view.moving()[0] == 0 and _near(_P(1), stop)
	if not await _wait("RA6 hero 1 walks to the floor click and stops", arrived, 10000):
		return false
	var stop_at: Vector3 = _P(1)
	for i in range(60):
		if not await _frame("RA6 hold"):
			return false
		var now: Vector3 = _P(1)
		_want("RA6 hero 1 stays where it stopped", Vector2(now.x - stop_at.x, now.z - stop_at.z).length() <= 0.1, str(now))
		if _done:
			return false
	return not _done

func _ra7() -> void:
	root.remove_child(adv)
	_want("RA7 session is null", adv.session == null, str(adv.session))
	if _done:
		return
	adv.free()
	adv = null
	_reached = "RA7"
