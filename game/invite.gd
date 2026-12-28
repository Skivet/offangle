class_name Invite
## Everything needed to join a server in one line to send to friends:
## `address#password`, or just the address if there is no password.


static func write(address: String, password: String) -> String:
	return address + "#" + password if password else address


## Finds the invite in what someone copied. Empty if there is none.
static func read(text: String) -> Dictionary:
	# Chat programs like to add quotes, brackets and web links.
	var line := text.strip_edges()
	while line.length() > 2 and line[-1] == {"<": ">", "`": "`", "*": "*", '"': '"', "'": "'"}.get(line[0], ""):
		line = line.substr(1, line.length() - 2)
	line = line.trim_prefix("http://").trim_prefix("https://")
	var cut := line.find("#")
	var address := (line if cut < 0 else line.left(cut)).trim_suffix("/")
	var password := "" if cut < 0 else line.substr(cut + 1)
	# A name such as play.example.org or a number such as 192.0.2.1, and
	# maybe a port.
	var valid := RegEx.create_from_string("^[A-Za-z0-9-]+(\\.[A-Za-z0-9-]+)+(:[0-9]{1,5})?$")
	if address.length() > 100 or password.length() > 64 or valid.search(address) == null:
		return {}
	return {"address": address, "password": password}
