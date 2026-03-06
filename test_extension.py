import sys
import json
import time

def read_messages():
    for line in sys.stdin:
        if not line.strip():
            continue
        try:
            msg = json.loads(line)
            yield msg
        except Exception:
            pass

def send_message(msg):
    sys.stdout.write(json.dumps(msg) + "\n")
    sys.stdout.flush()

for msg in read_messages():
    if msg.get("method") == "on_key_press":
        params = msg.get("params", {})
        code = params.get("code", "")
        if "Char('x')" in code and "Alt" in params.get("modifiers", "") and "Shift" in params.get("modifiers", ""):
            send_message({
                "jsonrpc": "2.0",
                "method": "vimai.show_status_message",
                "params": {"message": "Hello from Python Extension!"}
            })
