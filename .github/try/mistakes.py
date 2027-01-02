MISTAKES = [
    ('src/processes/linux.rs', '    let other = threads.find_map(|thread| fs::read_link(thread.path().join("exe")).ok());\n', '    let other = threads.find_map(|_| None);\n', 'linux'),
    ('src/processes/linux.rs', "name.strip_suffix('\\n').unwrap_or(&name).into()", 'name.trim_end().into()', 'lib'),
    ('src/runtime/proc_events.rs', '                    self.unread.remove(&pid);\n', '', 'lib'),
    ('docs/privacy.md', '| `/proc/N/task`, `/proc/N/task/N/exe` |', '| Other threads |', 'linux'),
    ('src/runtime/proc_events.rs', '                let name = String::from_utf8_lossy(&message.name);\n', '                self.unread.remove(&pid);\n                let name = String::from_utf8_lossy(&message.name);\n', 'lib'),
]
