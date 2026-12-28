extends ScaledLayer
## Live sliders for movement, gun feel and bots (F1).

@onready var player: Player = $"../Player"

var panel := PanelContainer.new()
var auto_bhop := CheckBox.new()
var refresh_sliders: Array[Callable] = []


func _ready() -> void:
	panel.add_theme_stylebox_override("panel", box(Color(0.05, 0.06, 0.08, 0.85)))
	panel.position = Vector2(20, 20)
	panel.hide()
	root.add_child(panel)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 0)
	panel.add_child(rows)
	for field in player.get_tuning_fields():
		rows.add_child(_slider_row(field[0], field[1], field[2]))

	auto_bhop.text = "auto bhop (hold jump)"
	auto_bhop.focus_mode = Control.FOCUS_NONE
	auto_bhop.toggled.connect(player.set_auto_bhop)
	rows.add_child(auto_bhop)
	rows.add_child(_button("Reset to defaults", func() -> void:
		player.reset_tuning()
		auto_bhop.set_pressed_no_signal(false)
		refresh()))
	rows.add_child(_button("Copy values to clipboard", func() -> void:
		var lines := PackedStringArray(["auto_bhop = %s" % auto_bhop.button_pressed])
		for field in player.get_tuning_fields():
			lines.append("%s = %.3f" % [field[0], player.get_tuning(field[0])])
		DisplayServer.clipboard_set("\n".join(lines))))


func refresh() -> void:
	for update in refresh_sliders:
		update.call()


func close() -> void:
	panel.hide()


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("tuning") and not player.paused and player.get_connection().state == "offline":
		panel.visible = not panel.visible
		refresh()
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE if panel.visible else Input.MOUSE_MODE_CAPTURED
	elif panel.visible and event is InputEventMouseButton and event.pressed:
		# A click outside the panel goes back to playing.
		close()
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED


func _button(text: String, action: Callable) -> Button:
	var button := Button.new()
	button.text = text
	button.focus_mode = Control.FOCUS_NONE
	button.pressed.connect(action)
	return button


func _slider_row(field: String, low: float, high: float) -> Control:
	var row := HBoxContainer.new()
	var title := Label.new()
	title.text = field.replace("_", " ")
	title.custom_minimum_size.x = 170
	var slider := HSlider.new()
	slider.min_value = low
	slider.max_value = high
	slider.step = (high - low) / 500.0
	slider.custom_minimum_size.x = 240
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	slider.focus_mode = Control.FOCUS_NONE
	var value := Label.new()
	value.custom_minimum_size.x = 64

	var update := func() -> void:
		slider.set_value_no_signal(player.get_tuning(field))
		value.text = "%.2f" % player.get_tuning(field)
	slider.value_changed.connect(func(new_value: float) -> void:
		player.set_tuning(field, new_value)
		value.text = "%.2f" % new_value)
	update.call()
	refresh_sliders.append(update)
	for control: Control in [title, slider, value]:
		row.add_child(control)
	return row
