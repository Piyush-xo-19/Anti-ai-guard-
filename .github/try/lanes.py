# The mistakes of wrong.py, in copies of the committed code. The project folder is never touched.
import ast, pathlib, subprocess, sys
here, lanes, command = pathlib.Path(sys.argv[1]), int(sys.argv[2]), sys.argv[4:]
lane = int(sys.argv[3])
root = here / f"lane{lane}"
tree = ast.parse((here / __import__("os").environ.get("LIST", "wrong.py")).read_text(encoding="utf-8"))
mistakes = next(ast.literal_eval(n.value) for n in tree.body if isinstance(n, ast.Assign) and n.targets[0].id == "MISTAKES")
mistakes = [(n, *m) for n, m in enumerate(mistakes, 1) if m[3]]
for number, path, right, wrong, test in mistakes[lane::lanes]:
    file = root / path
    whole = file.read_bytes()
    text = whole.decode("utf-8")
    assert text.count(right) == 1, (number, text.count(right), right)
    file.write_bytes(text.replace(right, wrong).encode("utf-8"))
    run = subprocess.run(command + (["--lib"] if test == "lib" else ["--test", test]), cwd=root, capture_output=True, text=True, encoding="utf-8", errors="replace")
    file.write_bytes(whole)
    output = run.stdout + run.stderr
    failed = [line for line in output.splitlines() if line.startswith("test ") and line.endswith("FAILED")]
    state = "caught by " + failed[0].split()[1] if failed else ("DOES NOT COMPILE" if "could not compile" in output else "MISSED")
    print(number, state, "|", wrong[:90], flush=True)
