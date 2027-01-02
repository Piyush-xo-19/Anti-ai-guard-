import ctypes, errno, os, select, socket, struct, subprocess, sys, time
libc = ctypes.CDLL(None, use_errno=True)
NAMES = {0: "NONE", 1: "FORK", 2: "EXEC", 4: "UID", 0x40: "GID", 0x80: "SID", 0x100: "PTRACE", 0x200: "COMM", 0x40000000: "CORE", 0x80000000: "EXIT"}
LISTEN, FILTER = 1, 2 | 0x200 | 0x80000000
who = sys.argv[1]
def say(*words): print("SAY", who, *words, flush=True)
def request(s, payload):
    cn = struct.pack("=IIIIHH", 1, 1, 7, 11, len(payload), 0) + payload
    s.send(struct.pack("=IHHII", 16 + len(cn), 3, 0, 0, 0) + cn)
def open_(payload, size=None):
    s = socket.socket(socket.AF_NETLINK, socket.SOCK_DGRAM, 11)
    if size: s.setsockopt(socket.SOL_SOCKET, 33, size)
    s.bind((0, 1))
    request(s, payload)
    return s
def read(s, wait):
    out, until = [], time.monotonic() + wait
    while (left := until - time.monotonic()) > 0 and select.select([s], [], [], left)[0]:
        data = s.recv(4096)
        what, cpu, ts = struct.unpack_from("=IIQ", data, 36)
        out.append((NAMES.get(what, hex(what)), struct.unpack_from("=ii", data, 52), struct.unpack_from("=I", data, 28)[0], ts, data))
    return out
def rename(): libc.prctl(15, b"probe", 0, 0, 0)
def short(events): return " ".join(f"{k}{p[0] - me},{p[1] - me}" for k, p, *_ in events[:9]) + f" ({len(events)})"
me = os.getpid()
for label, payload in [("all", struct.pack("=I", LISTEN)), ("filter", struct.pack("=II", LISTEN, FILTER))]:
    try:
        s = open_(payload)
        first = read(s, 0.5)
        say(label, "answer:", [(k, "ack", a, "err", p[0]) for k, p, a, *_ in first if k == "NONE"], "others", len(first))
        rename()
        now = time.clock_gettime_ns(time.CLOCK_MONOTONIC)
        mine = [e for e in read(s, 0.5) if e[1][0] == me]
        say(label, "own rename:", [(k, p[1] == me, e[40:45], len(e)) for k, p, a, t, e in mine], "clock apart ms", [(now - e[3]) // 1000000 for e in mine])
        subprocess.run(["/bin/true"])
        say(label, "true:", short(read(s, 0.5)))
        s.close()
    except OSError as error:
        say(label, "error", error)
if who == "root":
    for size in (None, 1 << 20, 8 << 20):
        s = open_(struct.pack("=II", LISTEN, FILTER), size)
        t = time.monotonic()
        subprocess.run("for i in $(seq 3000); do /bin/true; done", shell=True)
        took, got, lost = time.monotonic() - t, 0, 0
        while select.select([s], [], [], 0.3)[0]:
            try: s.recv(4096); got += 1
            except OSError as error: lost += error.errno == errno.ENOBUFS
        say("flood of 3000, buffer", size, "messages kept", got, "ENOBUFS", lost, "seconds", round(took, 1))
        s.close()
