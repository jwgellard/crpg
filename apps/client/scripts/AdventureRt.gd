extends "res://scripts/Adventure.gd"
# T165d: the adventure room with real-time fights (AdventureRt.tscn). The party
# walks as in Adventure.tscn, but a fight that starts in place stays in real
# time: the goblin waits until the fight starts, then walks up and strikes on its
# own, and a click on it orders the selected hero's strike, with no turns. The
# mode line reads "Real time" while the encounter runs and "Exploring" once it
# has ended. The client decides no rule: the host's option list, whose actor the
# option_actors column names, is the whole rule. Pick's own handler is switched
# off here as in Adventure.gd, because a child's _unhandled_input runs first.

const MODE_REAL_TIME := "Real time"
const NO_ORDER := "No option targets %s"  # Pick.NO_OPTION's text

# V-1: Adventure._ready line for line, with the real-time walk open.
func _ready() -> void:
	$Hud.waiting_needs_turn = true
	$Pick.set_process_unhandled_input(false)
	$Camera3D.look_at_from_position(CAMERA_AT, LOOK_AT, Vector3.UP)
	session = ClassDB.instantiate("CrpgSession")
	if session == null:
		open_code = 2
		$Hud.show_error("CrpgSession is not available")
		return
	var code: int = session.open_v4_walk_rt(_campaign_dir(), "", "", OPEN_SEED)
	if code != 0:
		open_code = code
		$Hud.show_error(session.last_error())
		return
	controlled = session.controlled()
	selected = int(controlled[0]) if controlled.size() > 0 else 0
	view = session.view()

# V-2: "Real time" while the encounter runs, "Exploring" once it has ended, ""
# when there is no live view.
func mode_text() -> String:
	if session == null or open_code != 0 or stop_code != 0 or view == null:
		return ""
	return MODE_EXPLORING if view.ended() else MODE_REAL_TIME

# V-3: a click on your own hero selects it, a click on anyone else orders the
# selected hero's strike, a click on the floor is a move. It never asks for a
# mode: the fight starts and ends by the host's rule.
func walk_click(screen: Vector2, point: Vector3) -> int:
	if session == null or open_code != 0:
		return 1
	var id: int = $Pick.pick_proxy($Camera3D, $Proxies, screen)
	if controlled.has(id):
		selected = id
		return SELECTED
	if id != 0:
		return order(id)
	return click_ground(point)

# V-4: the first option against `target` that belongs to the selected actor,
# else -1.
func order_index(target: int) -> int:
	if view == null or target == 0:
		return -1
	var targets = view.option_targets()
	var actors = view.option_actors()
	for i in range(targets.size()):
		if i < actors.size() and int(targets[i]) == target and int(actors[i]) == selected:
			return i
	return -1

# V-5: submits the selected hero's order against `target`, following
# Pick.attack's result handling. No option is a HUD notice and -1.
func order(target: int) -> int:
	if session == null:
		return 1
	var index: int = order_index(target)
	if index < 0:
		var who := "-"
		if view != null:
			var row: int = view.net_ids().find(target)
			if row >= 0:
				who = view.names()[row]
		$Hud.show_notice(NO_ORDER % who)
		return -1
	var code: int = choose(index)
	if code == 0 or code == 4 or code == 5:
		return code
	if code == 30:
		$Hud.show_notice(session.last_error())
	else:
		$Hud.show_error(session.last_error())
	return code
