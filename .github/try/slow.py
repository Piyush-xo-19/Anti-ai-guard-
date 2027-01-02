# One deliberate mistake: a start is not told.
path = "src/runtime/proc_events.rs"
text = open(path, encoding="utf-8").read()
right = "self.send(ProcessEventKind::Started, Some(tool), pid, created);"
assert text.count(right) == 1
open(path, "w", encoding="utf-8", newline="\n").write(text.replace(right, "let _ = (ProcessEventKind::Started, tool, pid, created);"))
