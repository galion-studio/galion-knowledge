#!/usr/bin/env python3
"""Serve the built Galion Knowledge site on 127.0.0.1.

Uses the Python standard library and nothing else. Binds loopback only.
Default directory is `_site` next to this file, so a GitHub Release archive
works after unpacking. `--dir` and `--port` override the defaults.
"""

import argparse
import functools
import http.server
import os
import socketserver

HERE = os.path.dirname(os.path.abspath(__file__))
HOST = "127.0.0.1"
DEFAULT_PORT = 3015


class ReuseTCPServer(socketserver.TCPServer):
    allow_reuse_address = True


def default_site_dir() -> str:
    beside = os.path.join(HERE, "_site")
    if os.path.isdir(beside):
        return beside
    cwd_site = os.path.join(os.getcwd(), "_site")
    if os.path.isdir(cwd_site):
        return cwd_site
    cwd_v2 = os.path.join(os.getcwd(), "v2", "_site")
    if os.path.isdir(cwd_v2):
        return cwd_v2
    return beside


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Serve Galion Knowledge on 127.0.0.1 (Python stdlib only)."
    )
    parser.add_argument(
        "--port",
        type=int,
        default=DEFAULT_PORT,
        help=f"loopback port (default {DEFAULT_PORT})",
    )
    parser.add_argument(
        "--dir",
        default=None,
        help="directory to serve (default: _site next to serve.py)",
    )
    args = parser.parse_args()
    if not (1 <= args.port <= 65535):
        parser.error("--port must be between 1 and 65535")
    return args


def main() -> None:
    args = parse_args()
    root = os.path.abspath(args.dir) if args.dir else default_site_dir()
    if not os.path.isdir(root):
        raise SystemExit(
            f"{root} is missing. Unpack a GitHub Release archive and run "
            "python3 serve.py in that folder, or from the repository: "
            "cd v2 && npm run build"
        )
    handler = functools.partial(
        http.server.SimpleHTTPRequestHandler, directory=root
    )
    server = ReuseTCPServer((HOST, args.port), handler)
    print(f"Serving {root} at http://{HOST}:{args.port}")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print()
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
