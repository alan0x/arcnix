use std::ops::Range;

use anyhow::{Result, ensure};
use futures_util::future::try_join_all;
use reqwest::header::{ACCEPT_ENCODING, CONTENT_RANGE, RANGE};
use reqwest::{Client, Response, StatusCode, Url};

use crate::config::preferences::UpdateSettings;

fn valid_range(response: &Response, range: &Range<u64>, size: u64) -> bool {
    let expected = format!("bytes {}-{}/{size}", range.start, range.end - 1);
    response.status() == StatusCode::PARTIAL_CONTENT
        && response
            .headers()
            .get(CONTENT_RANGE)
            .is_some_and(|v| v == expected.as_str())
        && response
            .content_length()
            .is_none_or(|n| n == range.end - range.start)
}

async fn request(client: &Client, url: &Url, range: &Range<u64>) -> reqwest::Result<Response> {
    client
        .get(url.clone())
        .header(ACCEPT_ENCODING, "identity")
        .header(RANGE, format!("bytes={}-{}", range.start, range.end - 1))
        .send()
        .await
}

// The first GET doubles as a probe. Reuse a full 200 response when a proxy
// ignores Range, and only fan out after seeing an exact Content-Range.
async fn parallel(
    client: &Client,
    url: &Url,
    size: u64,
    count: u64,
) -> Result<Vec<(Range<u64>, Response)>> {
    let first = 0..size / count;
    let response = request(client, url, &first).await?;
    if response.status() == StatusCode::OK {
        return Ok(vec![(0..size, response)]);
    }
    ensure!(
        valid_range(&response, &first, size),
        "Invalid first update range"
    );

    // The client's redirect policy has already vetted the final asset URL.
    let asset_url = response.url();
    let mut parts = try_join_all((1..count).map(|i| async move {
        let range = size * i / count..size * (i + 1) / count;
        let part = request(client, asset_url, &range).await?;
        ensure!(valid_range(&part, &range, size), "Invalid update range");
        Ok::<_, anyhow::Error>((range, part))
    }))
    .await?;
    parts.push((first, response));
    Ok(parts)
}

pub(super) async fn open(
    client: &Client,
    url: Url,
    size: u64,
    concurrency: u8,
) -> Result<Vec<(Range<u64>, Response)>> {
    let count = u64::from(concurrency.clamp(1, UpdateSettings::MAX_DOWNLOAD_CONCURRENCY)).min(size);
    if count > 1
        && let Ok(parts) = parallel(client, &url, size, count).await
    {
        return Ok(parts);
    }
    // Discard all partial responses before retrying without Range.
    let response = client
        .get(url)
        .header(ACCEPT_ENCODING, "identity")
        .send()
        .await?
        .error_for_status()?;
    ensure!(
        response.status() == StatusCode::OK,
        "Expected a complete update response"
    );
    Ok(vec![(0..size, response)])
}
