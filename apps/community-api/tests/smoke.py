"""Exercise upload, review, and quota against image-service and an S3-compatible store (s3lite)."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import os
from pathlib import Path
import random
import secrets
import socket
import sqlite3
import struct
import subprocess
from tempfile import TemporaryDirectory
import time
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request, urlopen
from uuid import uuid4
import zlib

import s3


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def png(width, height, exif=False):
    rng = random.Random(42)
    data = b"".join(b"\0" + rng.randbytes(width * 3) for _ in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    metadata = b""
    if exif:
        fields = [(0x010E, b"Original caption\0"), (0x010F, b"Example Camera\0"), (0x0110, b"Camera One\0")]
        offset = 8 + 2 + 12 * len(fields) + 4
        directory = bytearray()
        values = bytearray()
        for tag, value in fields:
            directory.extend(struct.pack("<HHII", tag, 2, len(value), offset + len(values)))
            values.extend(value)
        tiff = b"II" + struct.pack("<HIH", 42, 8, len(fields)) + directory + bytes(4) + values
        metadata = chunk(b"eXIf", tiff)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + metadata + chunk(b"IDAT", zlib.compress(data)) + chunk(b"IEND", b"")


class Client:
    def __init__(self, base, token=None):
        self.base = base
        self.token = token

    def call(self, method, path, expected, payload=None, data=None, headers=None):
        headers = dict(headers or {})
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        if payload is not None:
            headers["Content-Type"] = "application/json"
            data = json.dumps(payload).encode()
        try:
            result = urlopen(Request(self.base + path, data=data, headers=headers, method=method), timeout=60)
        except HTTPError as error:
            result = error
        with result:
            body = result.read()
            if body and "application/json" in result.headers.get("Content-Type", ""):
                body = json.loads(body)
            allowed = expected if isinstance(expected, tuple) else (expected,)
            assert result.status in allowed, (method, path, result.status, str(body)[:300])
            return result.status, body

    def upload(self, data, name, expected=202, key=None):
        return self.call("POST", "/community-api/uploads?" + urlencode({"name": name}), expected,
                         data=data, headers={"Idempotency-Key": key or str(uuid4())})

    def status(self, photo_id):
        return self.call("GET", f"/community-api/uploads/{photo_id}", 200)[1]

    def quota(self, used):
        assert self.call("GET", "/community-api/quota", 200)[1] == {"used": used, "limit": 2666}

    def gallery_ids(self):
        return {item["id"] for item in self.call("GET", "/community-api/photos", 200)[1]["items"]}


def wait_for(predicate):
    for _ in range(300):
        result = predicate()
        if result:
            return result
        time.sleep(0.1)
    raise AssertionError("Timed out waiting for asynchronous work")


@contextmanager
def application(db, service, creds, review_token, moderation=None):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    binary = os.environ.get("CHRONOFRAME_TEST_BIN", "target/debug/chronoframe-community-api")
    env = dict(os.environ, CHRONOFRAME_LISTEN=f"127.0.0.1:{port}", CHRONOFRAME_DATABASE=str(db),
               CHRONOFRAME_ALLOW_DEV_SESSIONS="true", IMAGE_SERVICE_URL=service,
               IMAGE_SERVICE_NAME=creds["name"], IMAGE_SERVICE_PASSWORD=creds["password"],
               **s3.gallery_env())
    if review_token is None:
        env.pop("CHRONOFRAME_REVIEW_TOKEN", None)
    else:
        env["CHRONOFRAME_REVIEW_TOKEN"] = review_token
    if moderation is None:
        env.pop("MODERATION_API_TOKEN", None)
    else:
        env["MODERATION_SERVICE_URL"], env["MODERATION_API_TOKEN"] = moderation
    proc = subprocess.Popen([binary], env=env)
    base = f"http://127.0.0.1:{port}"
    try:
        def ready():
            assert proc.poll() is None, "Application stopped"
            try:
                return Client(base).call("GET", "/community-api/health", 204)
            except URLError:
                return None

        wait_for(ready)
        tokens = [
            subprocess.check_output([binary, "issue-dev-session", name], env=env, text=True).strip()
            for name in ("alice", "bob")
        ]
        yield Client(base), Client(base, tokens[0]), Client(base, tokens[1]), Client(base, review_token)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()


def run():
    service = os.environ.get("IMAGE_TEST_URL", "http://127.0.0.1:18181")
    creds = {"name": "chronoframe-smoke-" + str(uuid4()), "password": secrets.token_urlsafe(32)}
    Client(service).call("POST", "/v1/credentials", 201, payload=creds)
    with TemporaryDirectory() as tmp:
        db = Path(tmp) / "gallery.sqlite"
        with application(db, service, creds, secrets.token_urlsafe(32)) as (guest, alice, bob, reviewer):
            guest.call("GET", "/community-api/quota", 401)
            guest.call("GET", "/community-api/auth/login", 503)
            guest.call("POST", "/internal/review/claims", 401)
            reviewer.call("POST", "/internal/review/claims", 204)
            alice_session = alice.call("GET", "/api/auth/session", 200)[1]
            assert alice_session["username"] == "alice" and not alice_session["initialized"]
            assert bob.call("GET", "/api/auth/session", 200)[1]["username"] == "bob"
            guest.call("GET", f"/api/legacy/{alice_session['id']}", 404)
            alice.call("GET", "/alice/api/tours", 403)
            for client, username, title in ((alice, "alice", "Alice 公益影像"), (bob, "bob", "Bob Gallery")):
                result = client.call("POST", "/api/onboarding", 202, payload={
                    "username": username,
                    "displayName": title,
                    "author": username,
                    "slogan": "记录公共记忆",
                    "homeView": "photos",
                    "theme": "system",
                })[1]
                assert result["initialized"] and result["username"] == username
                client.call("POST", "/api/onboarding", 409, payload={
                    "username": username,
                    "displayName": title,
                })
            assert alice.call("GET", "/api/auth/session", 200)[1]["initialized"]
            profile_prefix = "/internal/review/profiles/claims"
            profile_claims = []
            for _ in range(2):
                claim = reviewer.call("POST", profile_prefix, 200)[1]
                profile_claims.append(claim)
                assert claim["type"] == "profile" and claim["content"]["slogan"] == "记录公共记忆"
                reviewer.call("POST", f"{profile_prefix}/{claim['id']}/{claim['lease']}/result", 204,
                              payload={"decision": "approved"})
            reviewer.call("POST", profile_prefix, 204)
            assert guest.call("GET", "/alice/api/gallery/profile", 200)[1]["profile"]["displayName"] == "Alice 公益影像"
            alice.call("PUT", "/alice/api/profile", 202, payload={
                "displayName": "Alice 公益影像",
                "author": "alice",
                "slogan": "记录公共记忆",
                "homeView": "albums",
                "theme": "dark",
            })
            reviewer.call("POST", profile_prefix, 204)
            public_profile = guest.call("GET", "/alice/api/gallery/profile", 200)[1]["profile"]
            assert public_profile["homeView"] == "albums" and public_profile["theme"] == "dark"
            assert guest.call("GET", f"/api/legacy/{alice_session['id']}", 200)[1]["username"] == "alice"

            # Avatars go through the same path: original to S3, source job, WebP kept in S3.
            boundary = "avatar-" + secrets.token_hex(8)
            form = (f"--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\n"
                    f"Content-Type: image/png\r\n\r\n").encode() + png(600, 400) + f"\r\n--{boundary}--\r\n".encode()
            avatar = alice.call("POST", "/alice/api/profile/avatar", 200, data=form,
                                headers={"Content-Type": f"multipart/form-data; boundary={boundary}"})[1]
            assert avatar["width"] <= 512 and avatar["height"] <= 512 and avatar["bytes"] <= 200_000
            with sqlite3.connect(db) as conn:
                avatar_object = conn.execute("SELECT object_id FROM profile_avatars").fetchone()[0]
            assert s3.request("GET", s3.image_key(avatar_object))[0] == 200
            served = guest.call("GET", "/alice/api/gallery/avatar", 200)[1]
            assert served[8:12] == b"WEBP" and len(served) == avatar["bytes"]
            alice.call("DELETE", "/alice/api/profile/avatar", 204)
            assert s3.request("GET", s3.image_key(avatar_object))[0] == 404
            assert not s3.keys(s3.PREFIX + "sources/")
            guest.call("GET", "/alice/api/quota", 401)
            guest.call("GET", "/alice/api/tours", 401)
            bob.call("GET", "/alice/api/tours", 404)
            assert alice.call("GET", "/alice/api/tours", 200)[1]["home"] == "pending"
            assert alice.call("PUT", "/alice/api/tours", 200, payload={"action":"set","id":"home","status":"skipped"})[1]["home"] == "skipped"
            assert bob.call("GET", "/bob/api/tours", 200)[1]["home"] == "pending"
            assert alice.call("PUT", "/alice/api/tours", 200, payload={"action":"reset"})[1]["home"] == "pending"
            assert alice.call("GET", "/Alice/api/quota", 200)[1] == {"used": 0, "limit": 2666}
            bob.call("GET", "/alice/api/library", 404)
            bob.call("POST", "/alice/api/albums", 404, payload={"title": "wrong account"})
            guest.call("GET", "/missing/api/gallery", 404)

            large = png(1700, 1000, exif=True)
            small = png(32, 32)
            assert len(large) > 2_800_000
            key = str(uuid4())
            with ThreadPoolExecutor(2) as pool:
                large_job = pool.submit(alice.upload, large, "花园.png", 202, key)
                small_job = pool.submit(alice.upload, small, "海岸.png")
                first = large_job.result()[1]["id"]
                second = small_job.result()[1]["id"]
            assert alice.upload(large, "花园.png", key=key)[1]["id"] == first
            alice.upload(small, "花园.png", 409, key)
            alice.quota(2)
            bob.quota(0)
            for photo_id in (first, second):
                wait_for(lambda: alice.status(photo_id)["state"] == "pending_review")
                alice.call("GET", f"/community-api/photos/{photo_id}/content", 404)
                bob.call("GET", f"/community-api/uploads/{photo_id}", 404)
            assert not alice.gallery_ids()

            with ThreadPoolExecutor(3) as pool:
                replies = list(pool.map(
                    lambda _: reviewer.call("POST", "/internal/review/claims", (200, 204)), range(3)))
            claims = {body["id"]: body for status, body in replies if status == 200}
            assert len(claims) == 2 and set(claims) == {first, second}
            assert sum(status == 204 for status, _ in replies) == 1
            with sqlite3.connect(db) as conn:
                object_id = conn.execute("SELECT object_id FROM uploads WHERE id=?", (first,)).fetchone()[0]
            status, headers, body = s3.request("GET", s3.image_key(object_id))
            assert status == 200 and headers["Content-Type"] == "image/webp" and body[8:12] == b"WEBP"
            assert s3.request("GET", s3.image_key(object_id), signed=False)[0] == 403
            assert not s3.keys(s3.PREFIX + "sources/"), "processed originals must be removed"

            edit_prefix = "/internal/review/edits/claims"
            with ThreadPoolExecutor(3) as pool:
                results = list(pool.map(
                    lambda _: reviewer.call("POST", edit_prefix, (200, 204)), range(3)))
            text_claims = {body["target_id"]: body for status, body in results if status == 200}
            assert set(text_claims) == {first, second}
            assert text_claims[first]["content"]["description"] == "Original caption"
            original = text_claims[first]["source"]
            assert original["camera"] == "Example Camera Camera One"
            assert (original["width"], original["height"], original["bytes"]) == (1700, 1000, len(large))
            preview = next(x for x in alice.call("GET", "/api/library", 200)[1]["items"] if x["id"] == first)
            assert preview["text"]["published"] is None and not preview["ready"]

            def text_result(claim, decision, expected=204):
                path = f"{edit_prefix}/{claim['id']}/{claim['lease']}/result"
                reviewer.call("POST", path, expected, payload={"decision": decision})

            prefix = "/internal/review/claims"
            active = f"{prefix}/{first}/{claims[first]['lease']}"
            data = reviewer.call("GET", active + "/content", 200)[1]
            assert data[:4] == b"RIFF" and data[8:12] == b"WEBP"
            assert len(data) == claims[first]["bytes"] <= 2_800_000
            reviewer.call("POST", active + "/result", 204, payload={"decision": "approved"})
            reviewer.call("POST", active + "/result", 204, payload={"decision": "approved"})
            reviewer.call("POST", active + "/result", 409, payload={"decision": "rejected"})

            stale = f"{prefix}/{second}/{claims[second]['lease']}"
            with sqlite3.connect(db) as conn:
                conn.execute("UPDATE uploads SET review_until=0 WHERE id=?", (second,))
            reassigned = reviewer.call("POST", prefix, 200)[1]
            assert reassigned["id"] == second and reassigned["lease"] != claims[second]["lease"]
            reviewer.call("POST", stale + "/result", 409, payload={"decision": "approved"})
            reviewer.call("POST", f"{prefix}/{second}/{reassigned['lease']}/result", 204,
                          payload={"decision": "rejected", "reason": "test decision"})
            alice.call("GET", f"/api/photos/{first}/content", 404)
            text_result(text_claims[first], "approved")
            text_result(text_claims[second], "approved")
            assert alice.gallery_ids() == {first}
            owner = alice.call("GET", "/api/auth/session", 200)[1]["id"]
            alice.call("PUT", f"/api/photos/{first}", 202, payload={"title": "Draft one", "description": "Draft caption"})
            stale_edit = reviewer.call("POST", edit_prefix, 200)[1]
            alice.call("PUT", f"/api/photos/{first}", 202, payload={"title": "Final name", "description": "Final caption", "tags": ["Travel"], "rating": 4})
            text_result(stale_edit, "approved", 409)
            before = next(x for x in alice.call("GET", "/api/library", 200)[1]["items"] if x["id"] == first)
            assert before["text"]["published"]["title"] == "花园.png"
            assert before["text"]["review_state"] == "pending" and before["ready"]
            text_result(reviewer.call("POST", edit_prefix, 200)[1], "approved")

            public_draft = {"slug": "my-trip", "title": "我的旅行", "description": "旅行说明", "public": True, "photo_ids": [first, second]}
            album1 = alice.call("POST", "/api/albums", 202, payload=public_draft)[1]["id"]
            album2 = alice.call("POST", "/api/albums", 202, payload={"title": "我的收藏"})[1]["id"]
            assert {album["id"] for album in alice.call("GET", "/api/albums", 200)[1]["items"]} == {album1, album2}
            assert bob.call("GET", "/api/albums", 200)[1]["items"] == []
            add_path = f"/alice/api/albums/{album2}/photos"
            bob.call("POST", add_path, 404, payload={"photoIds": [first]})
            bob.call("POST", f"/bob/api/albums/{album2}/photos", 404, payload={"photoIds": [first]})
            with ThreadPoolExecutor(2) as pool:
                additions = list(pool.map(
                    lambda _: alice.call("POST", add_path, 200, payload={"photoIds": [first]})[1],
                    range(2),
                ))
            assert sum(entry["added"] for entry in additions) == 1
            assert sum(entry["alreadyPresent"] for entry in additions) == 1
            assert alice.call("POST", add_path, 200, payload={"photoIds": [str(uuid4())]})[1]["missing"] == 1
            current = next(item for item in alice.call("GET", "/alice/api/albums", 200)[1]["items"] if item["id"] == album2)
            assert current["text"]["draft"]["photo_ids"] == [first] and not current["shared"]
            bob.call("PUT", f"/api/albums/{album1}", 404, payload={"title": "Other user"})
            bob.call("POST", "/api/albums", 422, payload=public_draft)
            public_url = f"/api/u/{owner}/albums/{album1}"
            guest.call("GET", public_url, 404)
            assert guest.call("GET", "/alice/api/gallery", 200)[1]["photos"] == []
            guest.call("GET", f"/alice/api/gallery/photos/{first}", 404)
            guest.call("GET", "/alice/api/gallery/albums/resolve/my-trip", 404)
            alice.call("POST", "/api/albums", 409, payload=public_draft)
            owner_pending = alice.call("GET", public_url, 200)[1]
            assert owner_pending["album"]["text"]["published"] is None
            assert len(owner_pending["photos"]) == 2
            for _ in range(2):
                text_result(reviewer.call("POST", edit_prefix, 200)[1], "approved")
            resolved = guest.call("GET", "/alice/api/gallery/albums/resolve/my-trip", 200)[1]
            assert resolved["albumId"] == album1 and resolved["isCanonical"]
            assert guest.call("GET", f"/alice/api/gallery/albums/resolve/{album1}", 200)[1]["slug"] == "my-trip"
            visible = guest.call("GET", public_url, 200)[1]
            assert visible["album"]["text"]["published"]["title"] == "我的旅行"
            assert "draft" not in visible["album"]["text"]
            assert [item["id"] for item in visible["photos"]] == [first]
            assert visible["photos"][0]["text"]["published"]["title"] == "Final name"
            assert visible["photos"][0]["text"]["published"]["tags"] == ["Travel"]
            assert visible["photos"][0]["text"]["published"]["rating"] == 4
            assert visible["photos"][0]["source"]["camera"] == original["camera"]
            assert guest.call("GET", f"/alice/api/gallery/albums/{album1}", 200)[1] == visible
            public_gallery = bob.call("GET", "/alice/api/gallery", 200)[1]
            assert not public_gallery["own"] and [p["id"] for p in public_gallery["photos"]] == [first]
            assert public_gallery["albums"][0]["text"]["published"]["photo_ids"] == [first]
            assert guest.call("GET", f"/alice/api/gallery/photos/{first}", 200)[1] == data
            def thumbnail_ready():
                return next(p["thumbnail_ready"] for p in alice.call("GET", "/alice/api/library", 200)[1]["items"] if p["id"] == first)
            wait_for(thumbnail_ready)
            def thumbnail_hash():
                photo = next(p for p in alice.call("GET", "/alice/api/library", 200)[1]["items"] if p["id"] == first)
                return photo.get("thumbnail_hash")
            hash_before = bytes.fromhex(wait_for(thumbnail_hash))
            assert len(hash_before) >= 5
            # A previously generated thumbnail can acquire the hash without a new conversion.
            with sqlite3.connect(db) as conn:
                conn.execute("DELETE FROM thumbnail_hashes WHERE photo_id=?", (first,))
            assert bytes.fromhex(wait_for(thumbnail_hash)) == hash_before
            thumb_url = f"/alice/api/gallery/photos/{first}?variant=thumbnail"
            thumb = guest.call("GET", thumb_url, 200)[1]
            assert thumb[:4] == b"RIFF" and thumb[8:12] == b"WEBP" and b"VP8 " in thumb[:64]
            assert 0 < len(thumb) <= 200_000 and thumb != data
            bob.call("GET", f"/alice/api/photos/{first}/content?variant=thumbnail", 404)
            guest.call("GET", f"/alice/api/gallery/photos/{second}?variant=thumbnail", 404)
            guest.call("GET", f"/alice/api/gallery/photos/{second}", 404)
            assert alice.call("GET", f"/alice/api/photos/{first}/content", 200)[1] == data
            bob.call("GET", f"/alice/api/photos/{first}/content", 404)
            assert guest.call("GET", public_url + f"/photos/{first}", 200)[1] == data
            guest.call("GET", public_url + f"/photos/{second}", 404)
            guest.call("GET", f"/api/u/{owner}/albums/{album2}", 404)
            alice.call("PUT", f"/api/albums/{album1}", 202,
                       payload={**public_draft, "title": "变更", "description": "未审核的说明"})
            assert guest.call("GET", public_url, 200)[1]["album"]["text"]["published"]["title"] == "我的旅行"
            text_result(reviewer.call("POST", edit_prefix, 200)[1], "rejected")
            assert guest.call("GET", public_url, 200)[1]["album"]["text"]["published"]["title"] == "我的旅行"
            alice.call("PUT", f"/api/albums/{album1}", 202, payload={**public_draft, "public": False})
            guest.call("GET", public_url, 404)
            guest.call("GET", f"/alice/api/gallery/photos/{first}", 404)
            guest.call("GET", thumb_url, 404)
            guest.call("GET", "/alice/api/gallery/albums/resolve/my-trip", 404)
            assert not guest.call("GET", "/alice/api/gallery", 200)[1]["photos"]
            assert not bob.gallery_ids()
            assert alice.call("GET", f"/community-api/photos/{first}/content", 200)[1] == data
            alice.call("GET", f"/community-api/photos/{second}/content", 404)
            bob.call("GET", f"/community-api/photos/{first}/content", 404)

            for photo_id in (first, second):
                alice.call("DELETE", f"/community-api/uploads/{photo_id}", 202)
            wait_for(lambda: alice.call("GET", "/community-api/quota", 200)[1]["used"] == 0)
            alice.call("DELETE", f"/community-api/uploads/{first}", 204)
            assert s3.request("GET", s3.image_key(object_id))[0] == 404
            with sqlite3.connect(db) as conn:
                owner = conn.execute("SELECT id FROM accounts WHERE subject='alice'").fetchone()[0]
                conn.executemany(
                    "INSERT INTO uploads(id,owner,request_key,name,checksum,state) VALUES(?,?,?,?,?,'rejected')",
                    [(str(uuid4()), owner, str(uuid4()), "fixture", "fixture") for _ in range(2665)])
            alice.quota(2665)
            with ThreadPoolExecutor(2) as pool:
                results = list(pool.map(lambda i: alice.upload(small, f"race-{i}.png", (202, 409)), range(2)))
            assert sorted(code for code, _ in results) == [202, 409]
            assert next(body for code, body in results if code == 409)["error"] == "photo_quota_exceeded"
            alice.quota(2666)
            alice.call("POST", "/community-api/auth/logout", 204)
            alice.call("GET", "/community-api/quota", 401)
        with application(Path(tmp) / "unconfigured.sqlite", service, creds, None) as (guest, owner, _, _):
            waiting = owner.upload(png(32, 32), "pending.png")[1]["id"]
            wait_for(lambda: owner.status(waiting)["state"] == "pending_review")
            guest.call("POST", "/internal/review/claims", 503)
            owner.call("GET", f"/community-api/photos/{waiting}/content", 404)
            assert not owner.gallery_ids()
    print("Community smoke test passed: pre-conversion EXIF, independent reviews, versioned multi-user albums and quota")


if __name__ == "__main__":
    run()
