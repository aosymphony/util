#!/usr/bin/env python3
"""A stand-in HTTP server for the fetch-requests scenario (the harness, not
the subject): every request is answered with a JSON echo of it — method,
path, the headers and the body — and its status is the `status` query
parameter (200 unless named). HEAD gets the headers only.

    python3 echo-http.py PORT
"""
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit


class Echo(BaseHTTPRequestHandler):
    def end_headers(self):
        # HTTP/1.0 without it: the caller may use the connection again before it sees the close
        self.send_header("Connection", "close")
        super().end_headers()

    def answer(self, with_body=True):
        n = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(n).decode("utf-8", "replace") if n else ""
        status = int(parse_qs(urlsplit(self.path).query).get("status", ["200"])[0])
        out = json.dumps({
            "method": self.command,
            "path": self.path,
            "headers": {k.lower(): v for k, v in self.headers.items()},
            "body": body,
        }).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("X-Stand-In", "echo")
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        if with_body:
            self.wfile.write(out)

    def do_GET(self):
        self.answer()

    do_POST = do_PUT = do_DELETE = do_PATCH = do_GET

    def do_HEAD(self):
        self.answer(with_body=False)

    def log_message(self, *a):
        pass


ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Echo).serve_forever()
