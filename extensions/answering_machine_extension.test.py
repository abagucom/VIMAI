import http.client
import threading
import unittest
from datetime import datetime

from answering_machine_extension import DEFAULT_PATH, create_server


LOCALHOST = "127.0.0.1"
TEST_BODY = b"hello\nworld"


class AnsweringMachineExtensionTest(unittest.TestCase):
    def setUp(self) -> None:
        self.server = create_server(LOCALHOST, 0, DEFAULT_PATH)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    def tearDown(self) -> None:
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=2)

    def test_post_returns_timestamp_and_original_body(self) -> None:
        connection = http.client.HTTPConnection(LOCALHOST, self.server.server_port, timeout=2)
        connection.request(
            "POST",
            DEFAULT_PATH,
            body=TEST_BODY,
            headers={"Content-Length": str(len(TEST_BODY))},
        )
        response = connection.getresponse()
        payload = response.read()
        connection.close()

        self.assertEqual(response.status, 200)
        first_line, echoed_body = payload.split(b"\n", 1)
        datetime.fromisoformat(first_line.decode("utf-8"))
        self.assertEqual(echoed_body, TEST_BODY)

    def test_get_is_rejected(self) -> None:
        connection = http.client.HTTPConnection(LOCALHOST, self.server.server_port, timeout=2)
        connection.request("GET", DEFAULT_PATH)
        response = connection.getresponse()
        response.read()
        connection.close()

        self.assertEqual(response.status, 405)


if __name__ == "__main__":
    unittest.main()