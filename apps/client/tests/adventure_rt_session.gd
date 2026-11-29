extends SceneTree
# G1-G4 (T165c): the shell's two new functions, `CrpgSession.open_v4_walk_rt` and
# `CrpgView.option_actors`, against the two-hero adventure campaign (n(1) Hero
# (3,0,5), n(2) Hero (3,0,7), n(3) Goblin (12,0,6); movement pool of 6). The
# real-time fight plays live: the goblin waits until a hero comes near, hero 1 is
# ordered to strike it and the strike resolves, with `active() == 0` in every
# frame. G4 is the control: the turn-based walk open still hands the fight to a
# turn head. One coroutine drives everything; every session state is read only
# after `await process_frame`. A runtime error in the coroutine would end it
# silently, so success is only ever printed from its last line, after a check
# that every case reached its own last line, and the overall timeout (a
# `_process` of this script) catches the rest.
# Run: Godot4 --headless --path apps/client -s res://tests/adventure_rt_session.gd
# Exit 0 pass; 2 class missing; 3 a call returned an unexpected code; 4 timeout
# (30 s overall); 6 a value check failed.
# The environment is not read: the campaign paths are fixed below.

const TIMEOUT_MS := 30000

var _started_ms: int = 0
var _done: bool = false
var _reached: String = "none"
var _dir: String = ""
var _basic: String = ""

func _initialize() -> void:
	if not ClassDB.class_exists("CrpgSession"):
		printerr("adventure_rt_session.gd: class CrpgSession is missing")
		quit(2)
		return
	var res: String = ProjectSettings.globalize_path("res://")
	_dir = res.path_join("../../campaigns/demo/adventure").simplify_path()
	_basic = res.path_join("../../campaigns/fixtures/combat_basic").simplify_path()
	_started_ms = Time.get_ticks_msec()
	_run()

func _process(_delta: float) -> bool:
	if not _done and Time.get_ticks_msec() - _started_ms >= TIMEOUT_MS:
		_quit(4, "not finished within 30 s (last case reached: %s)" % _reached)
	return false

# ---- failure and check helpers (each quits once and marks the run done) ----

func _quit(code: int, message: String) -> void:
	if _done:
		return
	_done = true
	printerr("adventure_rt_session.gd FAIL: ", message)
	quit(code)

func _want(label: String, ok: bool, detail: String) -> void:
	if not ok:
		_quit(6, "%s: %s" % [label, detail])

# A call that must return `want`; any other code is exit 3.
func _want_code(label: String, got: int, want: int, s) -> void:
	if got != want:
		_quit(3, "%s = %d, want %d (%s)" % [label, got, want, s.last_error()])

# Polls `s` one frame at a time until `cond` holds on its view; false after
# quitting (a poll code other than 0 is exit 3, no luck within `ms` is exit 4).
# `each`, when valid, is called with every frame's view before `cond` is.
func _poll_until(label: String, s, ms: int, cond: Callable, each: Callable = Callable()) -> bool:
	var until: int = Time.get_ticks_msec() + ms
	while not _done:
		if Time.get_ticks_msec() >= until:
			_quit(4, "%s: not reached within %d ms (%s)" % [label, ms, s.last_error()])
			return false
		OS.delay_msec(5)
		await process_frame
		var code: int = s.poll()
		if code != 0:
			_quit(3, "%s: poll = %d (%s)" % [label, code, s.last_error()])
			return false
		var view = s.view()
		if each.is_valid():
			each.call(view)
			if _done:
				return false
		if cond.call(view):
			return true
	return false

# ---- the cases ----

func _run() -> void:
	_g1()
	if _done:
		return
	if not await _g2():
		return
	if not await _g3():
		return
	if not await _g4():
		return
	_want("every case reached its last line", _reached == "G4", _reached)
	if _done:
		return
	print("adventure_rt_session.gd OK")
	_done = true
	quit(0)

func _g1() -> void:
	_want("G1 class exists", ClassDB.class_exists("CrpgSession"), "missing")
	_want("G1 open_v4_walk_rt is a method", ClassDB.class_has_method("CrpgSession", "open_v4_walk_rt"), "no such method")
	_want("G1 CrpgView.option_actors is a method", ClassDB.class_has_method("CrpgView", "option_actors"), "no such method")
	_reached = "G1"

# The four failing opens, then the one that works and its repeat.
func _g2() -> bool:
	var s = ClassDB.instantiate("CrpgSession")
	_want("G2 instantiated", s != null, "null")
	if _done:
		return false
	_want_code("G2 missing campaign", s.open_v4_walk_rt("/no/such/dir", "", "", 1), 20, s)
	_want_code("G2 negative seed", s.open_v4_walk_rt(_dir, "", "", -1), 3, s)
	_want_code("G2 unknown side", s.open_v4_walk_rt(_dir, "", "Nobody", 1), 24, s)
	_want_code("G2 combat_basic has no round_ticks", s.open_v4_walk_rt(_basic, "", "", 1), 25, s)
	if _done:
		return false
	_want_code("G2 open", s.open_v4_walk_rt(_dir, "", "", 1), 0, s)
	_want_code("G2 second open", s.open_v4_walk_rt(_dir, "", "", 1), 2, s)
	if _done:
		return false
	s.close()
	_reached = "G2"
	return true

# The real-time fight: the goblin waits, hero 1 walks up, the order is offered
# and submitted, and the strike resolves; no turn head in any frame.
func _g3() -> bool:
	var s = ClassDB.instantiate("CrpgSession")
	_want("G3 instantiated", s != null, "null")
	if _done:
		return false
	_want_code("G3 open", s.open_v4_walk_rt(_dir, "", "", 1), 0, s)
	if _done:
		return false
	var first_view := func(v) -> bool:
		return v.revision() >= 1
	if not await _poll_until("G3 the first revision", s, 3000, first_view):
		return false
	var v = s.view()
	_want("G3 no turn head", v.active() == 0, str(v.active()))
	_want("G3 names", Array(v.names()) == ["Hero", "Hero", "Goblin"], str(v.names()))
	_want("G3 controlled", Array(s.controlled()) == [1, 2], str(s.controlled()))
	_want("G3 movement", Array(v.movement()) == [6, 6, -1], str(v.movement()))
	_want("G3 option_actors parallel to option_labels", v.option_actors().size() == v.option_labels().size(),
			"%d vs %d" % [v.option_actors().size(), v.option_labels().size()])
	if _done:
		return false
	# The goblin waits: three seconds of frames, still at its spawn.
	var waiting := func(view) -> void:
		_want("G3 waiting: active() == 0", view.active() == 0, str(view.active()))
		var row: int = Array(view.net_ids()).find(3)
		_want("G3 waiting: goblin row", row >= 0, str(view.net_ids()))
		if row >= 0:
			var pos := Array(view.positions()).slice(row * 3, row * 3 + 3)
			_want("G3 the goblin stays at spawn", pos == [786432, 0, 393216], str(pos))
	var wait_until: int = Time.get_ticks_msec() + 3000
	var not_yet := func(_view) -> bool:
		return Time.get_ticks_msec() >= wait_until
	if not await _poll_until("G3 the goblin waits", s, 4000, not_yet, waiting):
		return false
	_want_code("G3 move_to", s.move_to(1, 589824, 0, 393216), 0, s)
	if _done:
		return false
	var each_frame := func(view) -> void:
		_want("G3 active() == 0", view.active() == 0, str(view.active()))
		_want("G3 option columns equal", view.option_actors().size() == view.option_labels().size()
				and view.option_targets().size() == view.option_labels().size(),
				"%d, %d, %d" % [view.option_actors().size(), view.option_targets().size(), view.option_labels().size()])
	var strike_offered := func(view) -> bool:
		return _strike_index(view) >= 0
	if not await _poll_until("G3 hero 1's strike on the goblin offered", s, 20000, strike_offered, each_frame):
		return false
	var offered = s.view()
	var index: int = _strike_index(offered)
	_want_code("G3 submit_option", s.submit_option(offered.revision(), index), 0, s)
	if _done:
		return false
	var resolved := func(view) -> bool:
		for e in view.events():
			if e.get("kind", "") == "action_resolved" and e.get("actor", 0) == 1 and e.get("target", 0) == 3:
				return true
		return false
	if not await _poll_until("G3 hero 1's strike resolves", s, 10000, resolved, each_frame):
		return false
	s.close()
	_reached = "G3"
	return true

# The index of an option acting as replica 1 against replica 3, or -1.
func _strike_index(view) -> int:
	var actors = view.option_actors()
	var targets = view.option_targets()
	for i in range(mini(actors.size(), targets.size())):
		if actors[i] == 1 and targets[i] == 3:
			return i
	return -1

# Control: the turn-based walk open hands the same walk to a turn head.
func _g4() -> bool:
	var s = ClassDB.instantiate("CrpgSession")
	_want("G4 instantiated", s != null, "null")
	if _done:
		return false
	_want_code("G4 open_v4_walk", s.open_v4_walk(_dir, "", "", 1), 0, s)
	if _done:
		return false
	var first_view := func(v) -> bool:
		return v.revision() >= 1
	if not await _poll_until("G4 the first revision", s, 3000, first_view):
		return false
	_want_code("G4 move_to", s.move_to(1, 589824, 0, 393216), 0, s)
	if _done:
		return false
	var goblin_turn := func(view) -> bool:
		return view.active() == 3
	if not await _poll_until("G4 the Goblin's turn", s, 10000, goblin_turn):
		return false
	var hero_turn := func(view) -> bool:
		return view.active() == 1 and view.option_labels().size() > 0
	if not await _poll_until("G4 hero 1's turn", s, 10000, hero_turn):
		return false
	var turn = s.view()
	var actors := Array(turn.option_actors())
	_want("G4 option_actors as long as option_labels", actors.size() == turn.option_labels().size(),
			"%d vs %d" % [actors.size(), turn.option_labels().size()])
	_want("G4 option_actors all 1", actors.all(func(a): return a == 1), str(actors))
	if _done:
		return false
	s.close()
	_reached = "G4"
	return true
