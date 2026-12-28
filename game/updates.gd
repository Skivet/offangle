extends HTTPRequest
## Finds out whether there is a newer version to download. Players and server
## need the same one.

signal found

const REPOSITORY := "Skivet/offangle"

## The newer version, or empty.
var newer := ""


func _ready() -> void:
	timeout = 10.0
	body_size_limit = 1 << 20
	request_completed.connect(_take)
	# Not while developing or testing.
	if OS.has_feature("template") and not "--no-save" in OS.get_cmdline_user_args():
		check()


## Without a connection nothing happens.
func check() -> void:
	if get_http_client_status() == HTTPClient.STATUS_DISCONNECTED:
		request("https://api.github.com/repos/%s/releases?per_page=10" % REPOSITORY, ["User-Agent: Offangle"])


func open_page() -> void:
	OS.shell_open("https://github.com/%s/releases/tag/v%s" % [REPOSITORY, newer])


func _take(_result: int, code: int, _headers: PackedStringArray, body: PackedByteArray) -> void:
	if code == 200:
		compare(JSON.parse_string(body.get_string_from_utf8()))


func compare(releases: Variant) -> void:
	var best := _parts(ProjectSettings.get_setting("application/config/version"))
	var before := newer
	if releases is Array:
		for release: Variant in releases:
			var parts := _parts(str(release.get("tag_name", "")).trim_prefix("v")) if release is Dictionary else []
			if parts > best:
				best = parts
				newer = ".".join(parts)
	if newer != before:
		found.emit()


## "0.1.10" as [0, 1, 10], which sorts after [0, 1, 9]. Empty if it is no version.
func _parts(version: String) -> Array:
	var parts := []
	for part in version.split("."):
		if not part.is_valid_int() or part.to_int() < 0:
			return []
		parts.append(part.to_int())
	return parts
