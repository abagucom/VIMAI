import argparse
import json
import signal
import sys
import threading
import socket
from datetime import datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


DEFAULT_HOST = "127.0.0.1"
DEFAULT_PORT = 8787
DEFAULT_PATH = "/answering-machine"
JSONRPC_VERSION = "2.0"
STATUS_METHOD = "vimai.show_status_message"
CONTENT_TYPE = "text/plain; charset=utf-8"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default=DEFAULT_HOST)
    parser.add_argument("--port", type=int, default=DEFAULT_PORT)
    parser.add_argument("--path", default=DEFAULT_PATH)
    return parser.parse_args()


def normalized_path(value: str) -> str:
    stripped = value.strip()
    if not stripped:
        return DEFAULT_PATH
    if stripped.startswith("/"):
        return stripped
    return f"/{stripped}"


def current_timestamp() -> str:
    return datetime.now().astimezone().isoformat()


def build_response_body(timestamp: str, request_body: bytes) -> bytes:
    return timestamp.encode("utf-8") + b"\n" + request_body


def send_notification(method: str, params: dict[str, object]) -> None:
    message = {"jsonrpc": JSONRPC_VERSION, "method": method, "params": params}
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


def notify_status(message: str) -> None:
    send_notification(STATUS_METHOD, {"message": message})


def drain_stdin() -> None:
    for line in sys.stdin:
        if not line.strip():
            continue
        try:
            json.loads(line)
        except json.JSONDecodeError:
            continue


def create_handler(endpoint_path: str):
    class AnsweringMachineHandler(BaseHTTPRequestHandler):
        def do_POST(self) -> None:
            if self.path != endpoint_path:
                self.send_error(404, "Not Found")
                return

            content_length = int(self.headers.get("Content-Length", "0"))
            request_body = self.rfile.read(content_length)
            response_body = build_response_body(current_timestamp(), request_body)

            self.send_response(200)
            self.send_header("Content-Type", CONTENT_TYPE)
            self.send_header("Content-Length", str(len(response_body)))
            self.end_headers()
            self.wfile.write(response_body)

        def do_GET(self) -> None:
            self.send_error(405, "Method Not Allowed")

        def log_message(self, format: str, *args: object) -> None:
            sys.stderr.write((format % args) + "\n")
            sys.stderr.flush()

    return AnsweringMachineHandler


def create_server(host: str, port: int, path: str) -> ThreadingHTTPServer:
    return ThreadingHTTPServer((host, port), create_handler(normalized_path(path)))


def main() -> int:
    args = parse_args()
    endpoint_path = normalized_path(args.path)
    # Check whether something is already listening on the target host:port.
    try:
        with socket.create_connection((args.host, args.port), timeout=0.1):
            notify_status(
                f"answering-machine already listening on http://{args.host}:{args.port}{endpoint_path}"
            )
            return 0
    except (ConnectionRefusedError, socket.timeout, OSError):
        # No process is listening, continue to start our server.
        pass

    threading.Thread(target=drain_stdin, daemon=True).start()
    try:
        server = create_server(args.host, args.port, endpoint_path)
    except OSError as e:
        notify_status(f"failed to bind {args.host}:{args.port} - {e}")
        return 1

    def shutdown_server(*_args: object) -> None:
        server.shutdown()

    signal.signal(signal.SIGTERM, shutdown_server)
    signal.signal(signal.SIGINT, shutdown_server)

    notify_status(
        f"answering-machine listening on http://{args.host}:{server.server_port}{endpoint_path}"
    )
    server.serve_forever()
    server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())