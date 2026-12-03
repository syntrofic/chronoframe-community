"""Signed requests to the S3-compatible store the gallery writes to (stdlib only).

Configure with S3_TEST_URL, S3_TEST_ACCESS_KEY_ID, S3_TEST_SECRET_ACCESS_KEY,
S3_TEST_BUCKET, S3_TEST_REGION and S3_TEST_PREFIX.
"""

from datetime import datetime, timezone
import hashlib
import hmac
import os
import re
from urllib.error import HTTPError
from urllib.parse import quote, urlencode, urlsplit
from urllib.request import Request, urlopen

ENDPOINT = os.environ.get("S3_TEST_URL", "http://127.0.0.1:9000").rstrip("/")
BUCKET = os.environ.get("S3_TEST_BUCKET", "gallery")
REGION = os.environ.get("S3_TEST_REGION", "us-east-1")
PREFIX = os.environ.get("S3_TEST_PREFIX", "chronoframe-smoke/")


def credentials():
    return os.environ["S3_TEST_ACCESS_KEY_ID"], os.environ["S3_TEST_SECRET_ACCESS_KEY"]


def gallery_env(prefix=PREFIX):
    """Settings that point the gallery API at the test bucket."""
    access, secret = credentials()
    return {"CHRONOFRAME_S3_ENDPOINT": ENDPOINT, "CHRONOFRAME_S3_REGION": REGION,
            "CHRONOFRAME_S3_BUCKET": BUCKET, "CHRONOFRAME_S3_PREFIX": prefix,
            "CHRONOFRAME_S3_ACCESS_KEY_ID": access, "CHRONOFRAME_S3_SECRET_ACCESS_KEY": secret}


def request(method, key="", query=None, body=b"", signed=True):
    """Returns (status, headers, body)."""
    path = f"/{BUCKET}/{quote(key, safe='/-_.~')}" if key else f"/{BUCKET}"
    query_string = urlencode(sorted((query or {}).items()), quote_via=quote)
    headers = {}
    if signed:
        access, secret = credentials()
        stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        host = urlsplit(ENDPOINT).netloc
        payload = hashlib.sha256(body).hexdigest()
        names = "host;x-amz-content-sha256;x-amz-date"
        canonical = "\n".join([method, path, query_string, f"host:{host}",
                               f"x-amz-content-sha256:{payload}", f"x-amz-date:{stamp}", "", names, payload])
        scope = f"{stamp[:8]}/{REGION}/s3/aws4_request"
        to_sign = "\n".join(["AWS4-HMAC-SHA256", stamp, scope, hashlib.sha256(canonical.encode()).hexdigest()])
        signing = ("AWS4" + secret).encode()
        for part in (stamp[:8], REGION, "s3", "aws4_request"):
            signing = hmac.new(signing, part.encode(), hashlib.sha256).digest()
        signature = hmac.new(signing, to_sign.encode(), hashlib.sha256).hexdigest()
        headers = {"x-amz-date": stamp, "x-amz-content-sha256": payload,
                   "Authorization": f"AWS4-HMAC-SHA256 Credential={access}/{scope}, "
                                    f"SignedHeaders={names}, Signature={signature}"}
    url = ENDPOINT + path + (f"?{query_string}" if query_string else "")
    try:
        response = urlopen(Request(url, data=body if method == "PUT" else None, headers=headers,
                                   method=method), timeout=30)
    except HTTPError as error:
        response = error
    with response:
        return response.status, response.headers, response.read()


def keys(prefix):
    status, _, body = request("GET", query={"list-type": "2", "prefix": prefix})
    assert status == 200, status
    return re.findall(r"<Key>([^<]+)</Key>", body.decode())


def image_key(object_id, prefix=PREFIX):
    return f"{prefix}{object_id}.webp"
