use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use async_stream::stream;
use axum::body::Body;
use hmac::Hmac;
use hmac::Mac;
use quick_xml::events::Event;
use quick_xml::Reader;
use reqwest::header::HeaderMap;
use reqwest::header::CONTENT_LENGTH;
use reqwest::header::ETAG;
use reqwest::Method;
use reqwest::StatusCode;
use reqwest::Url;
use sha2::Digest;
use sha2::Sha256;
use tokio::runtime::Handle;
use url::Host;

use crate::file::storage::StorageError;
use crate::file::storage::StoredFile;
use crate::secure_http::client::SecureHttpClient;

const ALGORITHM: &str = "AWS4-HMAC-SHA256";
const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";
const SERVICE: &str = "s3";
const MULTIPART_PART_SIZE: usize = 8 * 1024 * 1024;
const MAX_MULTIPART_PARTS: u32 = 10_000;

#[derive(Clone)]
pub struct S3Credentials {
    pub access_key_id: String,
    pub secret_access_key: String,
}

impl fmt::Debug for S3Credentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("S3Credentials")
            .field("access_key_id", &"<redacted>")
            .field("secret_access_key", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct S3DriverOptions {
    pub bucket: String,
    pub region: String,
    pub endpoint: Option<String>,
    pub presign_base: Option<String>,
    pub presign_enabled: bool,
    pub credentials: Option<S3Credentials>,
}

#[derive(Clone)]
pub struct S3Driver {
    pub bucket: String,
    pub region: String,
    pub endpoint: Option<String>,
    pub presign_base: Option<String>,
    pub presign_enabled: bool,
    pub credentials: Option<S3Credentials>,
    client: Arc<SecureHttpClient>,
    supports_conditional_copy: Arc<AtomicBool>,
}

impl fmt::Debug for S3Driver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("S3Driver")
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .field("endpoint", &self.endpoint)
            .field("presign_base", &self.presign_base)
            .field("presign_enabled", &self.presign_enabled)
            .field("credentials", &self.credentials)
            .finish_non_exhaustive()
    }
}

impl S3Driver {
    pub fn new(options: S3DriverOptions) -> Result<Self, String> {
        let client = SecureHttpClient::shared()
            .map_err(|_| String::from("S3 HTTP client could not be built"))?;

        Self::with_http_client(options, client)
    }

    pub fn with_http_client(
        options: S3DriverOptions,
        client: Arc<SecureHttpClient>,
    ) -> Result<Self, String> {
        if options.bucket.trim().is_empty() || options.region.trim().is_empty() {
            return Err(String::from("S3 bucket and region must be configured"));
        }

        for endpoint in [&options.endpoint, &options.presign_base]
            .into_iter()
            .flatten()
        {
            let url = Url::parse(endpoint).map_err(|_| String::from("S3 endpoint is invalid"))?;

            if !matches!(url.scheme(), "http" | "https")
                || !url.username().is_empty()
                || url.password().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
            {
                return Err(String::from("S3 endpoint is invalid"));
            }
        }

        Ok(Self {
            bucket: options.bucket,
            region: options.region,
            endpoint: options.endpoint,
            presign_base: options.presign_base,
            presign_enabled: options.presign_enabled,
            credentials: options.credentials,
            client,
            supports_conditional_copy: Arc::new(AtomicBool::new(true)),
        })
    }

    fn credentials(&self) -> Result<&S3Credentials, String> {
        self.credentials.as_ref().ok_or_else(|| {
            String::from("S3 credentials are not configured; set the access key and secret")
        })
    }

    fn base_url(&self, presign: bool) -> Result<String, String> {
        let endpoint = if presign {
            self.presign_base.as_ref().or(self.endpoint.as_ref())
        } else {
            self.endpoint.as_ref()
        };
        let raw = match endpoint {
            Some(endpoint) => endpoint.clone(),
            None => format!("https://s3.{}.amazonaws.com", self.region),
        };
        let url = Url::parse(&raw).map_err(|_| String::from("S3 endpoint is invalid"))?;

        Ok(url.to_string().trim_end_matches('/').to_string())
    }

    fn object_url(&self, object_key: &str, presign: bool) -> Result<Url, String> {
        let base = self.base_url(presign)?;
        let bucket = aws_encode(&self.bucket);
        let url = format!("{base}/{bucket}/{}", aws_encode_path(object_key));

        Url::parse(&url).map_err(|_| String::from("S3 object URL is invalid"))
    }

    fn canonical_uri(url: &Url) -> String {
        let path = url.path();

        if path.is_empty() {
            String::from("/")
        } else {
            path.to_string()
        }
    }

    fn canonical_query(url: &Url) -> String {
        let mut parameters = BTreeMap::new();

        for (name, value) in url.query_pairs() {
            parameters.insert(name.into_owned(), value.into_owned());
        }

        parameters
            .into_iter()
            .map(|(name, value)| format!("{}={}", aws_encode(&name), aws_encode(&value)))
            .collect::<Vec<_>>()
            .join("&")
    }

    fn signed_request<'a>(
        &'a self,
        method: Method,
        object_key: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
        payload: &[u8],
    ) -> Result<crate::secure_http::client::GuardedRequest<'a>, String> {
        let credentials = self.credentials()?;
        let mut url = self.object_url(object_key, false)?;

        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query.iter().copied());
        }

        let date_time = amz_date();
        let date = &date_time[..8];
        let credential_scope = format!("{date}/{}/{SERVICE}/aws4_request", self.region);
        let payload_hash = hex_sha256(payload);
        let mut signed_headers = BTreeMap::from([
            ("host".to_string(), url_authority(&url)),
            ("x-amz-content-sha256".to_string(), payload_hash.clone()),
            ("x-amz-date".to_string(), date_time.clone()),
        ]);

        if method == Method::PUT || method == Method::POST {
            signed_headers.insert("content-length".to_string(), payload.len().to_string());
        }

        for (name, value) in headers {
            let name = name.to_ascii_lowercase();
            let value = value.trim();

            if value.chars().any(|character| character.is_control()) {
                return Err(String::from("An S3 request header is invalid"));
            }

            signed_headers.insert(name, value.to_string());
        }

        let canonical_headers = signed_headers
            .iter()
            .map(|(name, value)| format!("{name}:{value}\n"))
            .collect::<String>();
        let signed_header_names = signed_headers
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(";");
        let canonical_request = format!(
            "{method}\n{}\n{}\n{canonical_headers}\n{signed_header_names}\n{payload_hash}",
            Self::canonical_uri(&url),
            Self::canonical_query(&url)
        );
        let string_to_sign = format!(
            "{ALGORITHM}\n{date_time}\n{credential_scope}\n{}",
            hex_sha256(canonical_request.as_bytes())
        );
        let signature = hex(&hmac(
            &signing_key(&credentials.secret_access_key, date, &self.region),
            string_to_sign.as_bytes(),
        ));
        let authorization = format!(
            "{ALGORITHM} Credential={}/{credential_scope}, SignedHeaders={signed_header_names}, Signature={signature}",
            credentials.access_key_id
        );
        let mut request_headers = HeaderMap::new();

        request_headers.insert(
            reqwest::header::AUTHORIZATION,
            reqwest::header::HeaderValue::from_str(&authorization)
                .map_err(|_| String::from("S3 authorization header is invalid"))?,
        );

        for (name, value) in signed_headers {
            request_headers.insert(
                reqwest::header::HeaderName::from_bytes(name.as_bytes())
                    .map_err(|_| String::from("An S3 request header is invalid"))?,
                reqwest::header::HeaderValue::from_str(&value)
                    .map_err(|_| String::from("An S3 request header is invalid"))?,
            );
        }

        Ok(self
            .client
            .request(method, url.as_ref())
            .headers(request_headers)
            .body(payload.to_vec()))
    }

    async fn send(
        &self,
        method: Method,
        object_key: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
        payload: &[u8],
    ) -> Result<reqwest::Response, StorageError> {
        let request = self
            .signed_request(method, object_key, query, headers, payload)
            .map_err(StorageError::Backend)?;

        request
            .send()
            .await
            .map_err(|_| StorageError::Backend(String::from("S3 request failed")))
    }

    pub async fn metadata(&self, object_key: &str) -> Result<Option<StoredFile>, StorageError> {
        let response = self.send(Method::HEAD, object_key, &[], &[], b"").await?;

        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }

        let response = checked_response(response)?;
        let size = response
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| {
                StorageError::Backend(String::from("S3 metadata omitted the object size"))
            })?;
        let checksum = response
            .headers()
            .get(ETAG)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);

        Ok(Some(StoredFile { size, checksum }))
    }

    pub async fn read_prefix(
        &self,
        object_key: &str,
        byte_count: u64,
    ) -> Result<Vec<u8>, StorageError> {
        if byte_count == 0 {
            return Ok(Vec::new());
        }

        let range = format!("bytes=0-{}", byte_count - 1);
        let response = self
            .send(Method::GET, object_key, &[], &[("range", &range)], b"")
            .await?;

        if response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
            return Ok(Vec::new());
        }

        let response = checked_response(response)?;
        let mut response = response;
        let mut prefix = Vec::with_capacity(
            usize::try_from(byte_count)
                .unwrap_or(usize::MAX)
                .min(1024 * 1024),
        );

        while let Some(chunk) = response.chunk().await.map_err(|_| {
            StorageError::Backend(String::from("S3 object prefix could not be read"))
        })? {
            let remaining = byte_count.saturating_sub(prefix.len() as u64) as usize;

            if remaining == 0 {
                break;
            }

            prefix.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
        }

        Ok(prefix)
    }

    pub async fn open_read(
        &self,
        object_key: &str,
        start: u64,
        length: u64,
    ) -> Result<Body, StorageError> {
        if length == 0 {
            return Ok(Body::empty());
        }

        let end = start
            .checked_add(length)
            .and_then(|value| value.checked_sub(1))
            .ok_or_else(|| StorageError::Backend(String::from("S3 byte range overflow")))?;
        let range = format!("bytes={start}-{end}");
        let response = self
            .send(Method::GET, object_key, &[], &[("range", &range)], b"")
            .await?;
        let response = checked_response(response)?;
        let mut response = response;
        let body = stream! {
            let mut remaining = length;

            while remaining != 0 {
                let chunk = match response.chunk().await {
                    Ok(Some(chunk)) => chunk,
                    Ok(None) => {
                        yield Err(StorageError::Backend(String::from(
                            "S3 object ended before its declared length",
                        )));

                        break;
                    }
                    Err(_) => {
                        yield Err(StorageError::Backend(String::from(
                            "S3 object could not be read",
                        )));

                        break;
                    }
                };
                let accepted = chunk.len().min(remaining as usize);
                let bytes = chunk.slice(..accepted);

                remaining -= accepted as u64;
                yield Ok(bytes);
            }
        };

        Ok(Body::from_stream(body))
    }

    pub async fn start_write(
        &self,
        object_key: &str,
        content_type: &str,
    ) -> Result<S3Writer, StorageError> {
        reqwest::header::HeaderValue::from_str(content_type)
            .map_err(|_| StorageError::Backend(String::from("S3 content type is invalid")))?;
        let response = self
            .send(
                Method::POST,
                object_key,
                &[("uploads", "")],
                &[("content-type", content_type)],
                b"",
            )
            .await?;
        let response = checked_response(response)?;
        let body = response.bytes().await.map_err(|_| {
            StorageError::Backend(String::from("S3 multipart upload could not start"))
        })?;
        let upload_id = parse_upload_id(&body)?;

        Ok(S3Writer {
            driver: self.clone(),
            object_key: object_key.to_string(),
            content_type: content_type.to_string(),
            upload_id,
            buffer: Vec::with_capacity(MULTIPART_PART_SIZE),
            part_number: 1,
            etags: Vec::new(),
            completed: false,
        })
    }

    pub async fn rename(
        &self,
        from: &str,
        to: &str,
        if_match_checksum: Option<&str>,
    ) -> Result<(), StorageError> {
        let metadata = self
            .metadata(from)
            .await?
            .ok_or(StorageError::FileNotFound)?;

        if if_match_checksum.is_some() && metadata.checksum.as_deref() != if_match_checksum {
            return Err(StorageError::PreconditionFailed(String::from(
                "S3 object changed since it was inspected",
            )));
        }

        self.copy_object(from, to, if_match_checksum).await?;
        self.delete(from).await
    }

    async fn copy_object(
        &self,
        from: &str,
        to: &str,
        if_match_checksum: Option<&str>,
    ) -> Result<(), StorageError> {
        let copy_source = aws_encode_path(&format!("{}/{}", self.bucket, from));

        if if_match_checksum.is_some() && self.supports_conditional_copy.load(Ordering::Acquire) {
            let response = self
                .send(
                    Method::PUT,
                    to,
                    &[],
                    &[
                        ("x-amz-copy-source", &copy_source),
                        (
                            "x-amz-copy-source-if-match",
                            if_match_checksum.unwrap_or_default(),
                        ),
                    ],
                    b"",
                )
                .await?;

            if response.status() == StatusCode::NOT_IMPLEMENTED {
                self.supports_conditional_copy
                    .store(false, Ordering::Release);
            } else {
                checked_response(response)?;

                return Ok(());
            }
        }

        let response = self
            .send(
                Method::PUT,
                to,
                &[],
                &[("x-amz-copy-source", &copy_source)],
                b"",
            )
            .await?;
        checked_response(response).map(|_| ())
    }

    pub async fn delete(&self, object_key: &str) -> Result<(), StorageError> {
        let response = self.send(Method::DELETE, object_key, &[], &[], b"").await?;

        if response.status() == StatusCode::NOT_FOUND {
            return Ok(());
        }

        checked_response(response).map(|_| ())
    }

    pub fn presigned_upload_url(
        &self,
        object_key: &str,
        content_type: &str,
        content_length: u64,
        expires_in_secs: u64,
    ) -> Result<Option<String>, String> {
        if !self.presign_enabled {
            return Ok(None);
        }

        self.presigned_url(
            Method::PUT,
            object_key,
            expires_in_secs,
            &[
                ("content-length", content_length.to_string()),
                ("content-type", content_type.to_string()),
            ],
            "content-length;content-type;host",
            &[],
        )
        .map(Some)
    }

    pub fn presigned_download_url(
        &self,
        object_key: &str,
        expires_in_secs: u64,
        content_type: &str,
        content_disposition: &str,
        cache_control: Option<&str>,
    ) -> Result<Option<String>, String> {
        if !self.presign_enabled {
            return Ok(None);
        }

        let mut response_parameters = vec![
            (
                "response-content-disposition".to_string(),
                content_disposition.to_string(),
            ),
            (
                "response-content-type".to_string(),
                content_type.to_string(),
            ),
        ];

        if let Some(cache_control) = cache_control {
            response_parameters.push((
                "response-cache-control".to_string(),
                cache_control.to_string(),
            ));
        }

        self.presigned_url(
            Method::GET,
            object_key,
            expires_in_secs,
            &[],
            "host",
            &response_parameters,
        )
        .map(Some)
    }

    fn presigned_url(
        &self,
        method: Method,
        object_key: &str,
        expires_in_secs: u64,
        headers: &[(&str, String)],
        signed_header_names: &str,
        response_parameters: &[(String, String)],
    ) -> Result<String, String> {
        if !(1..=604_800).contains(&expires_in_secs) {
            return Err(String::from(
                "S3 URL expiration must be between 1 and 604800 seconds",
            ));
        }

        let credentials = self.credentials()?;
        let url = self.object_url(object_key, true)?;
        let date_time = amz_date();
        let date = &date_time[..8];
        let credential_scope = format!("{date}/{}/{SERVICE}/aws4_request", self.region);
        let mut header_values = BTreeMap::from([("host".to_string(), url_authority(&url))]);

        for (name, value) in headers {
            if value.trim().chars().any(|character| character.is_control()) {
                return Err(String::from("An S3 request header is invalid"));
            }

            header_values.insert((*name).to_string(), value.trim().to_string());
        }

        let canonical_headers = signed_header_names
            .split(';')
            .map(|name| {
                let value = header_values
                    .get(name)
                    .ok_or_else(|| String::from("An S3 signed header is missing"))?;

                Ok(format!("{name}:{value}\n"))
            })
            .collect::<Result<String, String>>()?;
        let mut query = BTreeMap::from([
            ("X-Amz-Algorithm".to_string(), ALGORITHM.to_string()),
            (
                "X-Amz-Credential".to_string(),
                format!("{}/{credential_scope}", credentials.access_key_id),
            ),
            ("X-Amz-Date".to_string(), date_time.clone()),
            ("X-Amz-Expires".to_string(), expires_in_secs.to_string()),
            (
                "X-Amz-SignedHeaders".to_string(),
                signed_header_names.to_string(),
            ),
        ]);

        for (name, value) in response_parameters {
            query.insert(name.clone(), value.clone());
        }

        let canonical_query = query
            .iter()
            .map(|(name, value)| format!("{}={}", aws_encode(name), aws_encode(value)))
            .collect::<Vec<_>>()
            .join("&");
        let canonical_request = format!(
            "{method}\n{}\n{canonical_query}\n{canonical_headers}\n{signed_header_names}\n{UNSIGNED_PAYLOAD}",
            Self::canonical_uri(&url)
        );
        let string_to_sign = format!(
            "{ALGORITHM}\n{date_time}\n{credential_scope}\n{}",
            hex_sha256(canonical_request.as_bytes())
        );
        let signature = hex(&hmac(
            &signing_key(&credentials.secret_access_key, date, &self.region),
            string_to_sign.as_bytes(),
        ));

        Ok(format!(
            "{url}?{canonical_query}&X-Amz-Signature={signature}"
        ))
    }

    async fn abort_upload(&self, object_key: &str, upload_id: &str) {
        let _ = self
            .send(
                Method::DELETE,
                object_key,
                &[("uploadId", upload_id)],
                &[],
                b"",
            )
            .await;
    }
}

pub struct S3Writer {
    driver: S3Driver,
    object_key: String,
    content_type: String,
    upload_id: String,
    buffer: Vec<u8>,
    part_number: u32,
    etags: Vec<String>,
    completed: bool,
}

impl S3Writer {
    pub async fn write(&mut self, mut chunk: &[u8]) -> Result<(), StorageError> {
        while !chunk.is_empty() {
            let accepted = chunk.len().min(MULTIPART_PART_SIZE - self.buffer.len());

            self.buffer.extend_from_slice(&chunk[..accepted]);
            chunk = &chunk[accepted..];

            if self.buffer.len() == MULTIPART_PART_SIZE {
                self.flush_part().await?;
            }
        }

        Ok(())
    }

    async fn flush_part(&mut self) -> Result<(), StorageError> {
        if self.buffer.is_empty() {
            return Ok(());
        }

        if self.part_number > MAX_MULTIPART_PARTS {
            return Err(StorageError::Backend(String::from(
                "S3 multipart upload exceeded the maximum part count",
            )));
        }

        let mut payload = Vec::with_capacity(MULTIPART_PART_SIZE);

        std::mem::swap(&mut self.buffer, &mut payload);
        let part_number = self.part_number.to_string();
        let response = self
            .driver
            .send(
                Method::PUT,
                &self.object_key,
                &[("partNumber", &part_number), ("uploadId", &self.upload_id)],
                &[("content-type", &self.content_type)],
                &payload,
            )
            .await?;
        let response = checked_response(response)?;
        let etag = response
            .headers()
            .get(ETAG)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| {
                StorageError::Backend(String::from("S3 multipart part omitted its ETag"))
            })?
            .to_string();

        self.part_number += 1;
        self.etags.push(etag);
        self.buffer = payload;
        self.buffer.clear();

        Ok(())
    }

    pub async fn finish(mut self) -> Result<(), StorageError> {
        if let Err(error) = self.flush_part().await {
            self.abort().await;

            return Err(error);
        }

        if self.etags.is_empty() {
            self.abort().await;

            return Err(StorageError::Backend(String::from(
                "S3 multipart upload contained no parts",
            )));
        }

        let completion = self
            .etags
            .iter()
            .enumerate()
            .map(|(index, etag)| {
                format!(
                    "<Part><PartNumber>{}</PartNumber><ETag>{}</ETag></Part>",
                    index + 1,
                    xml_escape(etag)
                )
            })
            .collect::<String>();
        let payload = format!("<CompleteMultipartUpload>{completion}</CompleteMultipartUpload>");

        if let Err(error) = self
            .driver
            .send(
                Method::POST,
                &self.object_key,
                &[("uploadId", &self.upload_id)],
                &[("content-type", "application/xml")],
                payload.as_bytes(),
            )
            .await
            .and_then(checked_response)
        {
            self.abort().await;

            return Err(error);
        }

        self.completed = true;

        Ok(())
    }

    pub async fn abort(mut self) {
        self.completed = true;
        self.buffer.clear();
        self.etags.clear();
        self.driver
            .abort_upload(&self.object_key, &self.upload_id)
            .await;
    }
}

impl Drop for S3Writer {
    fn drop(&mut self) {
        if self.completed || Handle::try_current().is_err() {
            return;
        }

        let driver = self.driver.clone();
        let object_key = self.object_key.clone();
        let upload_id = self.upload_id.clone();

        Handle::try_current().map_or_else(
            |_| {},
            |handle| {
                handle.spawn(async move {
                    driver.abort_upload(&object_key, &upload_id).await;
                });
            },
        );
    }
}

fn checked_response(response: reqwest::Response) -> Result<reqwest::Response, StorageError> {
    let status = response.status();

    if status.is_success() {
        return Ok(response);
    }

    match status {
        StatusCode::NOT_FOUND => Err(StorageError::FileNotFound),
        StatusCode::PRECONDITION_FAILED => Err(StorageError::PreconditionFailed(String::from(
            "S3 object changed since it was inspected",
        ))),
        _ => Err(StorageError::Backend(format!(
            "S3 request failed with status {}",
            status.as_u16()
        ))),
    }
}

fn parse_upload_id(body: &[u8]) -> Result<String, StorageError> {
    let text = std::str::from_utf8(body)
        .map_err(|_| StorageError::Backend(String::from("S3 multipart response was not UTF-8")))?;
    let mut reader = Reader::from_str(text);
    let mut collecting = false;
    let mut value = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) if element.name().as_ref() == b"UploadId" => {
                collecting = true;
            }
            Ok(Event::Text(text)) if collecting => {
                let content = text.xml10_content().map_err(|_| {
                    StorageError::Backend(String::from("S3 multipart response was invalid"))
                })?;
                value.push_str(content.as_ref());
            }
            Ok(Event::GeneralRef(reference)) if collecting => {
                let content = resolve_xml_reference(&reference)?;
                value.push_str(&content);
            }
            Ok(Event::End(element)) if collecting && element.name().as_ref() == b"UploadId" => {
                if !value.is_empty() {
                    return Ok(value);
                }
                collecting = false;
            }
            Ok(Event::Eof) => {
                return Err(StorageError::Backend(String::from(
                    "S3 multipart response omitted the upload id",
                )));
            }
            Ok(_) => {}
            Err(_) => {
                return Err(StorageError::Backend(String::from(
                    "S3 multipart response was invalid",
                )));
            }
        }
    }
}

fn resolve_xml_reference(
    reference: &quick_xml::events::BytesRef<'_>,
) -> Result<String, StorageError> {
    if let Some(character) = reference
        .resolve_char_ref()
        .map_err(|_| StorageError::Backend(String::from("S3 multipart response was invalid")))?
    {
        return Ok(character.to_string());
    }

    let name = reference
        .decode()
        .map_err(|_| StorageError::Backend(String::from("S3 multipart response was invalid")))?;

    quick_xml::escape::resolve_predefined_entity(&name)
        .map(str::to_string)
        .ok_or_else(|| StorageError::Backend(String::from("S3 multipart response was invalid")))
}

fn url_authority(url: &Url) -> String {
    let host = match url.host() {
        Some(Host::Ipv6(address)) => format!("[{address}]"),
        Some(Host::Ipv4(address)) => address.to_string(),
        Some(Host::Domain(domain)) => domain.to_string(),
        None => return String::new(),
    };

    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host,
    }
}

fn amz_date() -> String {
    chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

fn signing_key(secret: &str, date: &str, region: &str) -> [u8; 32] {
    let k_date = hmac(format!("AWS4{secret}").as_bytes(), date.as_bytes());
    let k_region = hmac(&k_date, region.as_bytes());
    let k_service = hmac(&k_region, SERVICE.as_bytes());

    hmac(&k_service, b"aws4_request")
}

fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("hmac accepts any key length");
    mac.update(message);
    let digest = mac.finalize().into_bytes();
    let mut out = [0_u8; 32];

    out.copy_from_slice(&digest);
    out
}

fn hex_sha256(message: &[u8]) -> String {
    let mut hasher = Sha256::new();

    hasher.update(message);

    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn aws_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());

    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char);
            }
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }

    encoded
}

pub fn aws_encode_path(path: &str) -> String {
    path.split('/')
        .map(aws_encode)
        .collect::<Vec<_>>()
        .join("/")
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::parse_upload_id;
    use super::S3Credentials;
    use super::S3Driver;
    use super::S3DriverOptions;

    fn driver(endpoint: Option<&str>, presign_base: Option<&str>) -> S3Driver {
        S3Driver::new(S3DriverOptions {
            bucket: String::from("nudge-file-test"),
            region: String::from("us-east-1"),
            endpoint: endpoint.map(String::from),
            presign_base: presign_base.map(String::from),
            presign_enabled: true,
            credentials: Some(S3Credentials {
                access_key_id: String::from("test-access"),
                secret_access_key: String::from("test-secret"),
            }),
        })
        .expect("S3 driver")
    }

    #[test]
    fn multipart_upload_id_parsing_decodes_entities_and_rejects_invalid_xml() {
        assert_eq!(
            parse_upload_id(br#"<InitiateMultipartUploadResult><UploadId>abc&amp;def</UploadId></InitiateMultipartUploadResult>"#)
                .expect("upload id"),
            "abc&def"
        );
        assert!(parse_upload_id(br#"<Result></Result>"#).is_err());
        assert!(parse_upload_id(br#"<Result><UploadId>abc</Result>"#).is_err());
    }

    #[test]
    fn default_s3_urls_use_the_upstream_path_style() {
        let driver = driver(None, None);

        assert_eq!(
            driver
                .object_url("workspace/app/files-field/file.pdf", true)
                .expect("presigned object url")
                .as_str(),
            "https://s3.us-east-1.amazonaws.com/nudge-file-test/workspace/app/files-field/file.pdf"
        );
    }

    #[test]
    fn custom_endpoint_path_is_preserved_once_for_storage_and_presigning() {
        let driver = driver(
            Some("http://127.0.0.1:9000/storage/"),
            Some("http://browser-s3.test/storage/"),
        );

        assert_eq!(
            driver
                .object_url("workspace/app/files-field/file name.pdf", false)
                .expect("storage object url")
                .as_str(),
            "http://127.0.0.1:9000/storage/nudge-file-test/workspace/app/files-field/file%20name.pdf"
        );
        assert_eq!(
            driver
                .object_url("workspace/app/files-field/file.pdf", true)
                .expect("presigned object url")
                .as_str(),
            "http://browser-s3.test/storage/nudge-file-test/workspace/app/files-field/file.pdf"
        );
    }

    #[test]
    fn presigned_put_signs_the_declared_content_and_bucket_path() {
        let driver = driver(None, None);
        let upload_url = driver
            .presigned_upload_url(
                "workspace/app/files-field/file.pdf",
                "application/octet-stream",
                17,
                900,
            )
            .expect("presigned upload URL")
            .expect("enabled presigning");
        let parsed = reqwest::Url::parse(&upload_url).expect("signed URL");
        let query = parsed
            .query_pairs()
            .collect::<std::collections::BTreeMap<_, _>>();

        assert_eq!(
            parsed.path(),
            "/nudge-file-test/workspace/app/files-field/file.pdf"
        );
        assert_eq!(
            query.get("X-Amz-SignedHeaders").map(|value| value.as_ref()),
            Some("content-length;content-type;host")
        );
        assert_eq!(
            query.get("X-Amz-Expires").map(|value| value.as_ref()),
            Some("900")
        );
    }

    #[test]
    fn enabled_presigning_reports_missing_credentials_instead_of_returning_no_url() {
        let driver = S3Driver::new(S3DriverOptions {
            bucket: String::from("nudge-file-test"),
            region: String::from("us-east-1"),
            endpoint: Some(String::from("http://127.0.0.1:9000")),
            presign_base: None,
            presign_enabled: true,
            credentials: None,
        })
        .expect("S3 driver configuration");

        assert!(driver
            .presigned_upload_url(
                "workspace/app/files-field/file.pdf",
                "application/octet-stream",
                17,
                900,
            )
            .is_err());
    }
}
