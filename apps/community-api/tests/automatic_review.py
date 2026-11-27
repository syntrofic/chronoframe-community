"""Verify the WebP moderation handoff, restart recovery, and both verdicts."""

from contextlib import contextmanager
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import secrets
import sqlite3
import struct
from tempfile import TemporaryDirectory
from threading import Lock, Thread
from uuid import uuid4
import zlib

from smoke import Client, application, chunk, wait_for


def solid_png(width, height):
    image = b"\0" + bytes([180, 219, 240]) * width
    data = zlib.compress(image * height)
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", data) + chunk(b"IEND", b"")


@contextmanager
def mock_moderator():
    token = secrets.token_urlsafe(32)
    lock = Lock()
    state = {
        "jobs": {}, "image_posts": 0, "text_posts": [], "hashes": [], "ready": False,
        "reject_images": False,
    }

    class Handler(BaseHTTPRequestHandler):
        def reply(self, status, body=b"", retry=False):
            self.send_response(status)
            self.send_header("Content-Length", str(len(body)))
            if retry:
                self.send_header("Retry-After", "1")
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self):
            assert self.path == "/v1/jobs"
            assert self.headers["Authorization"] == "Bearer " + token
            data = self.rfile.read(int(self.headers["Content-Length"]))
            with lock:
                if self.headers["Content-Type"] == "image/webp":
                    assert data[:4] == b"RIFF" and data[8:12] == b"WEBP"
                    assert len(data) <= 2_800_000
                    state["image_posts"] += 1
                    if state["image_posts"] == 1:
                        self.reply(503, retry=True)
                        return
                    state["hashes"].append(sha256(data).hexdigest())
                    approve = not state["reject_images"]
                else:
                    assert self.headers["Content-Type"] == "application/json"
                    fields = json.loads(json.loads(data)["text"])
                    assert "photo_ids" not in fields
                    state["text_posts"].append(fields["title"])
                    approve = fields["title"] != "mock text rejection"
                job = str(uuid4())
                state["jobs"][job] = approve
            self.reply(202, json.dumps({"id": job, "status_url": f"/v1/jobs/{job}"}).encode(), retry=True)

        def do_GET(self):
            assert self.headers["Authorization"] == "Bearer " + token
            with lock:
                verdict = state["jobs"][self.path.rsplit("/", 1)[-1]]
                ready = state["ready"]
            if ready:
                self.reply(200, ("合格" if verdict else "不合格").encode())
            else:
                self.reply(202, b'{"status":"running"}', retry=True)

        def log_message(self, *_):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield (f"http://127.0.0.1:{server.server_port}", token), state, lock
        finally:
            server.shutdown()
            thread.join()


def run():
    service = os.environ.get("IMAGE_TEST_URL", "http://127.0.0.1:18182")
    creds = {"name": "gallery-automatic-" + str(uuid4()), "password": secrets.token_urlsafe(32)}
    Client(service).call("POST", "/v1/credentials", 201, payload=creds)
    image_token = Client(service).call("POST", "/v1/tokens", 200, payload=creds)[1]["access_token"]
    images = Client(service, image_token)
    with TemporaryDirectory() as tmp:
        db = Path(tmp) / "gallery.sqlite"
        if live := os.environ.get("MODERATION_TEST_URL"):
            profile = (live, os.environ["MODERATION_TEST_TOKEN"])
            with application(db, service, creds, None, profile) as (_, owner, _, _):
                photo = owner.upload(solid_png(96, 64), "Spring landscape")[1]["id"]
                owner.call("POST", "/api/albums", 202, payload={"title": "春日摄影", "description": "收录天空与风景。"})
                wait_for(lambda: photo in owner.gallery_ids())
                wait_for(lambda: owner.call("GET", "/api/albums", 200)[1]["items"][0]["text"]["review_state"] == "approved")
                assert owner.call("GET", f"/api/photos/{photo}/content", 200)[1][8:12] == b"WEBP"
            print("Live moderation accepted the converted WebP and the gallery text")
            return

        with mock_moderator() as (profile, moderator, lock):
            with application(db, service, creds, None, profile) as (_, owner, _, _):
                photo = owner.upload(solid_png(4200, 3200), "Spring landscape")[1]["id"]
                owner.call("POST", "/api/albums", 202, payload={"title": "mock text rejection", "photo_ids": [photo]})

                def jobs_persisted():
                    with sqlite3.connect(db) as conn:
                        return conn.execute("SELECT count(*) FROM moderation_jobs WHERE remote_id IS NOT NULL").fetchone()[0] == 3

                wait_for(jobs_persisted)
                before = owner.status(photo)
                assert before["state"] == "pending_review"
                assert (before["width"] + 31) // 32 * ((before["height"] + 31) // 32) <= 10_000
                assert before["width"] < 4200
                owner.call("GET", f"/api/photos/{photo}/content", 404)
                with sqlite3.connect(db) as conn:
                    object_id = conn.execute("SELECT object_id FROM uploads WHERE id=?", (photo,)).fetchone()[0]
                webp = images.call("GET", f"/v1/objects/{object_id}/content", 200)[1]
                with lock:
                    assert moderator["hashes"] == [sha256(webp).hexdigest()]
                    assert moderator["image_posts"] == 2

            with lock:
                moderator["ready"] = True
            with application(db, service, creds, None, profile) as (_, owner, _, _):
                wait_for(lambda: photo in owner.gallery_ids())
                wait_for(lambda: owner.call("GET", "/api/albums", 200)[1]["items"][0]["text"]["review_state"] == "rejected")
                with lock:
                    assert moderator["image_posts"] == 2
                    assert sorted(moderator["text_posts"]) == ["Spring landscape", "mock text rejection"]
                    moderator["reject_images"] = True
                photo2 = owner.upload(solid_png(48, 48), "Rejected image")[1]["id"]
                wait_for(lambda: owner.status(photo2)["state"] == "rejected")
                owner.call("GET", f"/api/photos/{photo2}/content", 404)

    print("Automatic review verified: exact stored WebP, retry, remote job recovery, and approval/rejection")


if __name__ == "__main__":
    run()
