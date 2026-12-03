//! Minimal S3 client for the gallery's own objects (originals in flight, WebP results).
//!
//! Requests use path-style addressing and SigV4 header signing with a hashed payload,
//! which s3lite and other S3-compatible stores accept.
use anyhow::{Context, Result, bail, ensure};
use axum::body::Bytes;
use hmac::{Hmac, Mac};
use reqwest::{Client, Method, Response, StatusCode, Url};
use sha2::{Digest, Sha256};
use std::{env, time::Duration};

pub struct Objects {
    client: Client,
    endpoint: Url,
    host: String,
    region: String,
    access_key: String,
    secret_key: String,
    pub bucket: String,
    prefix: String,
}

fn setting(name: &str) -> Result<Option<String>> {
    let file = format!("{name}_FILE");
    let value = match env::var_os(&file) {
        Some(path) => Some(
            std::fs::read_to_string(&path)
                .with_context(|| format!("Could not read {file}"))?
                .trim()
                .to_owned(),
        ),
        None => env::var(name).ok(),
    };
    Ok(value.filter(|value| !value.is_empty()))
}

fn required(name: &str) -> Result<String> {
    setting(name)?.with_context(|| format!("Set {name}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hmac(key: &[u8], data: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// Formats a time as `YYYYMMDDTHHMMSSZ` in UTC.
fn amz_date(time: std::time::SystemTime) -> String {
    let seconds = time
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs()) as i64;
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

fn valid_key_part(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-_./".contains(&byte))
        && !value
            .split('/')
            .any(|segment| segment == "." || segment == "..")
}

impl Objects {
    /// Reads `CHRONOFRAME_S3_*` settings. Secrets may come from `*_FILE` paths.
    pub fn load() -> Result<Self> {
        let endpoint = Url::parse(&required("CHRONOFRAME_S3_ENDPOINT")?)?;
        ensure!(
            matches!(endpoint.scheme(), "http" | "https")
                && endpoint.host().is_some()
                && endpoint.path() == "/"
                && endpoint.username().is_empty()
                && endpoint.password().is_none()
                && endpoint.query().is_none(),
            "CHRONOFRAME_S3_ENDPOINT must be an HTTP(S) origin"
        );
        let host = match endpoint.port() {
            Some(port) => format!("{}:{port}", endpoint.host_str().unwrap_or_default()),
            None => endpoint.host_str().unwrap_or_default().to_owned(),
        };
        let bucket = required("CHRONOFRAME_S3_BUCKET")?;
        ensure!(
            (3..=63).contains(&bucket.len())
                && bucket
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-.".contains(&b)),
            "CHRONOFRAME_S3_BUCKET must be a valid bucket name"
        );
        let prefix = setting("CHRONOFRAME_S3_PREFIX")?.unwrap_or_default();
        ensure!(
            valid_key_part(&prefix)
                && !prefix.starts_with('/')
                && (prefix.is_empty() || prefix.ends_with('/')),
            "CHRONOFRAME_S3_PREFIX must be empty or a relative path ending in /"
        );
        Ok(Self {
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(120))
                .build()?,
            endpoint,
            host,
            region: setting("CHRONOFRAME_S3_REGION")?.unwrap_or_else(|| "us-east-1".into()),
            access_key: required("CHRONOFRAME_S3_ACCESS_KEY_ID")?,
            secret_key: required("CHRONOFRAME_S3_SECRET_ACCESS_KEY")?,
            bucket,
            prefix,
        })
    }

    /// Where an in-flight original waits for the image service.
    pub fn source_key(&self, id: &str) -> String {
        format!("{}sources/{id}", self.prefix)
    }

    /// Where a stored WebP lives. Exported legacy objects use the same layout.
    pub fn image_key(&self, object_id: &str) -> String {
        format!("{}{object_id}.webp", self.prefix)
    }

    async fn send(
        &self,
        method: Method,
        key: &str,
        body: Bytes,
        content_type: Option<&str>,
    ) -> Result<Response> {
        ensure!(valid_key_part(key) && !key.is_empty(), "Invalid object key");
        let path = format!("/{}/{key}", self.bucket);
        let stamp = amz_date(std::time::SystemTime::now());
        let day = &stamp[..8];
        let payload = hex(&Sha256::digest(&body));
        let mut headers = vec![
            ("host", self.host.clone()),
            ("x-amz-content-sha256", payload.clone()),
            ("x-amz-date", stamp.clone()),
        ];
        if let Some(value) = content_type {
            headers.insert(0, ("content-type", value.to_owned()));
        }
        let signed = headers
            .iter()
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(";");
        let canonical_headers: String = headers
            .iter()
            .map(|(name, value)| format!("{name}:{value}\n"))
            .collect();
        let canonical = format!(
            "{}\n{path}\n\n{canonical_headers}\n{signed}\n{payload}",
            method.as_str()
        );
        let scope = format!("{day}/{}/s3/aws4_request", self.region);
        let to_sign = format!(
            "AWS4-HMAC-SHA256\n{stamp}\n{scope}\n{}",
            hex(&Sha256::digest(canonical.as_bytes()))
        );
        let mut key_bytes = format!("AWS4{}", self.secret_key).into_bytes();
        for part in [day, self.region.as_str(), "s3", "aws4_request"] {
            key_bytes = hmac(&key_bytes, part);
        }
        let signature = hex(&hmac(&key_bytes, &to_sign));
        let mut request = self
            .client
            .request(method, self.endpoint.join(&path[1..])?)
            .header(
                "authorization",
                format!(
                    "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed}, Signature={signature}",
                    self.access_key
                ),
            );
        for (name, value) in headers.into_iter().filter(|(name, _)| *name != "host") {
            request = request.header(name, value);
        }
        Ok(request.body(body).send().await?)
    }

    pub async fn put(&self, key: &str, body: Bytes, content_type: &str) -> Result<()> {
        let response = self
            .send(Method::PUT, key, body, Some(content_type))
            .await?;
        if !response.status().is_success() {
            bail!("Object store rejected PUT with HTTP {}", response.status());
        }
        Ok(())
    }

    /// Returns `None` when the object does not exist.
    pub async fn get(&self, key: &str) -> Result<Option<Response>> {
        let response = self.send(Method::GET, key, Bytes::new(), None).await?;
        match response.status() {
            StatusCode::NOT_FOUND => Ok(None),
            status if status.is_success() => Ok(Some(response)),
            status => bail!("Object store rejected GET with HTTP {status}"),
        }
    }

    /// Deleting a missing object succeeds.
    pub async fn delete(&self, key: &str) -> Result<()> {
        let response = self.send(Method::DELETE, key, Bytes::new(), None).await?;
        let status = response.status();
        if !(status.is_success() || status == StatusCode::NOT_FOUND) {
            bail!("Object store rejected DELETE with HTTP {status}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{amz_date, valid_key_part};
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn formats_signing_dates_in_utc() {
        assert_eq!(amz_date(UNIX_EPOCH), "19700101T000000Z");
        assert_eq!(
            amz_date(UNIX_EPOCH + Duration::from_secs(1_440_938_160)),
            "20150830T123600Z"
        );
        assert_eq!(
            amz_date(UNIX_EPOCH + Duration::from_secs(1_709_164_799)),
            "20240228T235959Z"
        );
        assert_eq!(
            amz_date(UNIX_EPOCH + Duration::from_secs(1_709_164_800)),
            "20240229T000000Z"
        );
    }

    #[test]
    fn keys_stay_inside_the_bucket() {
        assert!(valid_key_part("3f2c/sources/abc-1.webp"));
        assert!(!valid_key_part("a/../b"));
        assert!(!valid_key_part("a b"));
        assert!(!valid_key_part("a?b"));
    }
}
