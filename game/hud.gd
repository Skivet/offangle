extends CanvasLayer
## Crosshair, movement readout, and the live tuning panel (F1).

@onready var player: Player = $"../Player"
@onready var readout: Label = $Readout
@onready var ammo: Label = $Ammo
@onready var panel: PanelContainer = $Tuning

var refresh_sliders: Array[Callable] = []


func _ready() -> void:
	panel.hide()
	var rows := VBoxContainer.new()
	panel.add_child(rows)
	for field in player.get_tuning_fields():
		rows.add_child(_slider_row(field[0], field[1], field[2]))

	var auto_bhop := CheckBox.new()
	auto_bhop.text = "auto bhop (hold jump)"
	auto_bhop.focus_mode = Control.FOCUS_NONE
	auto_bhop.toggled.connect(player.set_auto_bhop)
	rows.add_child(auto_bhop)

	var reset := Button.new()
	reset.text = "Reset to defaults"
	reset.focus_mode = Control.FOCUS_NONE
	reset.pressed.connect(func() -> void:
		player.reset_tuning()
		auto_bhop.set_pressed_no_signal(false)
		for refresh in refresh_sliders:
			refresh.call())
	rows.add_child(reset)

	var copy := Button.new()
	copy.text = "Copy values to clipboard"
	copy.focus_mode = Control.FOCUS_NONE
	copy.pressed.connect(func() -> void:
		var lines := PackedStringArray(["auto_bhop = %s" % auto_bhop.button_pressed])
		for field in player.get_tuning_fields():
			lines.append("%s = %.3f" % [field[0], player.get_tuning(field[0])])
		DisplayServer.clipboard_set("\n".join(lines)))
	rows.add_child(copy)


func _slider_row(field: String, low: float, high: float) -> Control:
	var row := HBoxContainer.new()
	var title := Label.new()
	title.text = field.replace("_", " ")
	title.custom_minimum_size.x = 180
	var slider := HSlider.new()
	slider.min_value = low
	slider.max_value = high
	slider.step = (high - low) / 500.0
	slider.custom_minimum_size.x = 260
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	slider.focus_mode = Control.FOCUS_NONE
	var value := Label.new()
	value.custom_minimum_size.x = 70

	var refresh := func() -> void:
		slider.set_value_no_signal(player.get_tuning(field))
		value.text = "%.2f" % player.get_tuning(field)
	slider.value_changed.connect(func(new_value: float) -> void:
		player.set_tuning(field, new_value)
		value.text = "%.2f" % new_value)
	refresh.call()
	refresh_sliders.append(refresh)

	for control: Control in [title, slider, value]:
		row.add_child(control)
	return row


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_pressed() and not event.is_echo() and event.physical_keycode == KEY_F1:
		panel.visible = not panel.visible
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE if panel.visible else Input.MOUSE_MODE_CAPTURED


func _process(_delta: float) -> void:
	readout.text = "%d u/s  %s\nspread  %.2f°\nlast stop  %d ms\n%d fps" % [
		roundi(player.get_speed()),
		"" if player.is_on_ground() else "air",
		player.get_spread(),
		roundi(player.get_last_stop_ms()),
		Engine.get_frames_per_second(),
	]
	ammo.text = "reloading" if player.get_reload_progress() >= 0.0 else "%d / 30" % player.get_ammo()
